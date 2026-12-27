use crate::engine::{
    damage::scale_permille,
    entity::attr::AttrId,
    event::payload::BattleEvent,
    manager::hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    skill::{
        behavior::{BehaviorOpContext, command_origin, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

mod death_link;

pub(crate) struct Handler;
pub(crate) struct GuardHandler;
pub(crate) struct OverflowHandler;

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [0 | 1, raw_attr, permille] if AttrId::from_raw(*raw_attr).is_some() && *permille >= 0
    )
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let loss = Loss::read(&context, behavior)?;
        emit(
            &context,
            behavior,
            loss.limited(),
            context.target.active_skill_id,
        )
    }
}

impl BehaviorHandler for GuardHandler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if let Some(amount) = death_link::amount(&context, behavior) {
            return emit(&context, behavior, amount, context.target.active_skill_id);
        }
        let attribute_owner = match behavior.args.as_slice() {
            [0, attr, _]
                if matches!(
                    AttrId::from_raw(*attr),
                    Some(AttrId::Attack | AttrId::RealityDef)
                ) =>
            {
                context.source_uid
            }
            _ => context.target_uid,
        };
        let loss = Loss::read_from(&context, behavior, attribute_owner)?;
        emit(
            &context,
            behavior,
            loss.on_break(&context),
            breaking_skill(&context),
        )
    }
}

impl BehaviorHandler for OverflowHandler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let loss = Loss::read(&context, behavior)?;
        emit(
            &context,
            behavior,
            loss.on_break(&context),
            breaking_skill(&context),
        )
    }
}

struct Loss {
    requested: i32,
    current: i32,
    floor: i32,
    max_hp_basis: bool,
}

impl Loss {
    fn read(context: &BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Self> {
        Self::read_from(context, behavior, context.target_uid)
    }

    fn read_from(
        context: &BehaviorOpContext<'_>,
        behavior: &ParsedBehavior,
        attribute_owner: i64,
    ) -> Option<Self> {
        let [mode, raw_attr, permille] = behavior.args.as_slice() else {
            return None;
        };
        let attr = AttrId::from_raw(*raw_attr)?;
        let target = context.target_uid;
        let managers = context.managers;
        let hp = managers.hp.get(target);
        let basis_hp = if attribute_owner == target {
            hp
        } else {
            managers.hp.get(attribute_owner)
        };
        let basis = if *mode == 1 {
            hp.current
        } else {
            match attr {
                AttrId::CurrentHp => basis_hp.current,
                AttrId::Hp => basis_hp.max,
                AttrId::LostHp => (basis_hp.max - basis_hp.current).max(0),
                AttrId::Attack | AttrId::RealityDef => {
                    managers.origin_attribute(attribute_owner, attr)
                }
                attr => managers.attribute.get(attribute_owner, attr),
            }
        };
        Some(Self {
            requested: scale_permille(basis, *permille),
            current: hp.current,
            floor: scale_permille(hp.max, managers.buff.lost_life_floor_permille(target)),
            max_hp_basis: *mode == 0 && attr == AttrId::Hp,
        })
    }

    fn on_break(&self, context: &BehaviorOpContext<'_>) -> i32 {
        let own_break = matches!(
            context.event,
            Some(BattleEvent::ToughnessBroken { target_uid, .. }) if *target_uid == context.target_uid
        );
        if own_break && self.max_hp_basis && self.floor == 0 && self.current > 0 {
            self.requested
        } else {
            self.limited()
        }
    }

    fn limited(&self) -> i32 {
        self.requested.min((self.current - self.floor).max(0))
    }
}

fn breaking_skill(context: &BehaviorOpContext<'_>) -> i32 {
    match context.event {
        Some(BattleEvent::ToughnessBroken { skill_id, .. }) => *skill_id,
        _ => context.target.active_skill_id,
    }
}

fn emit(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    amount: i32,
    skill_id: i32,
) -> Option<Vec<RuleOp>> {
    if amount <= 0 {
        return Some(Vec::new());
    }
    Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
        HpLoss {
            origin: command_origin(behavior)?,
            source_uid: context.source_uid,
            target_uid: context.target_uid,
            amount,
            config_effect: behavior.config_effect,
            hurt: (context.active_skill_id != 0).then_some(HurtInfoData {
                from_uid: context.source_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: context.active_skill_id,
                skill_id,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            }),
        },
    )))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillModifiers,
            behavior::classify::BehaviorSpec,
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    #[test]
    fn lost_life_60345_uses_breaking_skill_and_respects_lock_hp_floor() {
        crate::test_support::init_config();
        let fight = Fight {
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-5),
                    team_type: Some(2),
                    current_hp: Some(1_194_721),
                    attr: Some(HeroAttribute {
                        hp: Some(1_296_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        buff_id: Some(117371050),
                        uid: Some(1160),
                        from_uid: Some(-5),
                        count: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded_with_catalog(
            crate::catalog::BattleCatalog::new(config::configs::get()),
            &fight,
            crate::engine::fight::versions::FightVersion::V7,
        )
        .unwrap();
        let pool = TargetPool::from_fight(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();
        let behavior = ParsedBehavior {
            config_effect: 60345,
            ..ParsedBehavior::from_spec(
                BehaviorSpec::new(60345, "LostLife"),
                vec![0, 101, 450],
                vec!["0".into(), "101".into(), "450".into()],
            )
        };
        assert!(crate::engine::skill::behavior::is_supported(&behavior));

        let event = BattleEvent::ToughnessBroken {
            source_uid: -1,
            target_uid: -5,
            skill_id: 31140111,
            target_defeated: false,
        };
        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: -5,
                source_team: 2,
                target_uid: -5,
                active_skill_id: 117371057,
                transfer_count: 1,
                event: Some(&event),
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();

        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))] = ops.as_slice() else {
            panic!("expected single HpCommand::Lose, got {ops:?}");
        };
        assert_eq!(loss.amount, 583_200);
        assert_eq!(loss.config_effect, 60345);
        let hurt = loss.hurt.expect("expected hurt attribution");
        assert_eq!(hurt.effect_id, 117371057);
        assert_eq!(hurt.skill_id, 31140111);

        let changes = managers.execute_hp(HpCommand::Lose(*loss)).unwrap();
        let hp = changes.hp.expect("expected hp change");
        assert_eq!(managers.hp.current(-5), 648_000);
        assert_eq!(hp.delta, -546_721);
        assert_eq!(hp.hurt.unwrap().reduce_hp, -546_721);
    }
}
