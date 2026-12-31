use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    entity::attr::AttrId,
    event::payload::BattleEvent,
    fight::versions::FightVersion,
    manager::{
        buff::{BuffCommand, BuffConsume, BuffMarkerResult, BuffSelector, DepletedBuff},
        hp::{HpCommand, HpHeal, HpHealKind},
    },
    skill::rule::output::{BattleCommand, RuleOp},
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [0 | 1, raw_attr, permille]
        if matches!(AttrId::from_raw(*raw_attr), Some(AttrId::LostHp | AttrId::Hp))
            && *permille > 0)
}

pub(crate) fn runtime_rule_ops(
    context: &mut super::registry::RuntimeContext<'_>,
) -> Option<Vec<RuleOp>> {
    let event = context.event?;
    let BattleEvent::Hit(hit) = event else {
        return None;
    };
    let subscriber = context.subscriber;
    let managers = context.managers;
    let [mode, raw_attr, permille] = subscriber.args.as_slice() else {
        return None;
    };
    if !supports(&subscriber.args)
        || hit.target_uid != subscriber.owner_uid
        || !subscriber.owner_alive
        || managers.hp.current(subscriber.owner_uid) <= 0
    {
        return Some(Vec::new());
    }
    let attr = AttrId::from_raw(*raw_attr)?;
    let source_uid = if subscriber.source_uid != 0 {
        subscriber.source_uid
    } else {
        subscriber.owner_uid
    };
    let basis_uid = if *mode == 0 {
        source_uid
    } else {
        subscriber.owner_uid
    };
    let base = managers
        .origin_attribute(basis_uid, attr)
        .max(0)
        .saturating_mul(*permille)
        / 1000;
    let amount = crate::engine::damage::handler::modified_heal(
        base,
        source_uid,
        subscriber.owner_uid,
        managers,
        &[],
    );
    if amount <= 0 {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    let opcode = subscriber.key.definition.opcode;
    let is_v7 = managers.fight_version() == FightVersion::V7;
    let config_effect = if is_v7 { 0 } else { opcode };
    let mut ops = Vec::with_capacity(3);
    if is_v7 {
        ops.push(RuleOp::BuffFeatureMarker(BuffMarkerResult::new(
            subscriber.owner_uid,
            EffectType::Cure as i32,
            subscriber.buff_id,
            opcode,
        )));
    }
    ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
        HpHeal {
            origin,
            source_uid,
            target_uid: subscriber.owner_uid,
            amount,
            config_effect,
            kind: HpHealKind::Normal,
        },
    ))));
    if managers.catalog().buff_has_effect_count(subscriber.buff_id) {
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::ConsumeEffectCount(BuffConsume {
                origin,
                target_uid: subscriber.owner_uid,
                selector: BuffSelector::Uid(subscriber.buff_uid),
                amount: 1,
                depleted: DepletedBuff::Keep,
            }),
        )));
    }
    Some(ops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        event::{kind::EventKind, payload::HitEvent, subscription::SubscriptionKey},
        manager::{BattleManagers, hp::HurtDamageFromType},
        runtime::determinism::RoundDeterminism,
        skill::{
            buff_act::registry::{
                RuntimeContext, RuntimeEventMultiplicity, RuntimeFrameSource, find,
            },
            effect::SkillEffectCatalog,
            rule::{CommandOrigin, DefinitionKey, RuleDomain},
            subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    fn init_config() {
        crate::test_support::init_config();
    }

    fn subscriber(
        owner_uid: i64,
        source_uid: i64,
        buff_id: i32,
        buff_uid: i64,
        args: Vec<i32>,
    ) -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid,
            source_uid,
            buff_uid,
            buff_id,
            team_type: 1,
            owner_alive: true,
            amount: 1,
            key: SubscriptionKey::new(
                EventKind::BeAttacked,
                DefinitionKey::new(718, "CureBeAttacked"),
            ),
            act_type: "CureBeAttacked".to_owned(),
            effect_time: 2091,
            effect_condition: 3,
            args,
            raw: "718#1#99#200".to_owned(),
        }
    }

    fn hit_event(source_uid: i64, target_uid: i64, amount: i32) -> BattleEvent {
        BattleEvent::Hit(HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(10006, "Damage"),
            },
            source_uid,
            target_uid,
            skill_id: 530000311,
            amount,
            resolved_damage: amount,
            shield_absorbed: if amount == 0 { 100 } else { 0 },
            is_crit: false,
            career_restraint: false,
            damage_from: HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        })
    }

    #[test]
    fn registry_and_argument_validation_keep_exact_718_contract() {
        let definition = find(718, "CureBeAttacked").expect("718 CureBeAttacked registered");
        assert_eq!(
            definition.runtime.frame.frame_source,
            RuntimeFrameSource::Applier
        );
        assert_eq!(
            definition.runtime.subscription.event_multiplicity,
            RuntimeEventMultiplicity::OncePerActionTarget
        );
        assert!(find(718, "Cure").is_none());

        assert!(supports(&[1, 99, 200]));
        assert!(supports(&[1, 99, 300]));
        assert!(supports(&[0, 101, 10]));

        for invalid in [
            &[][..],
            &[1, 99][..],
            &[2, 99, 200][..],
            &[1, 102, 200][..],
            &[1, 99, 0][..],
            &[1, 99, -100][..],
            &[1, 99, 200, 1][..],
        ] {
            assert!(!supports(invalid));
        }
    }

    #[test]
    fn heals_on_zero_damage_hit_and_defers_effect_count_consumption() {
        init_config();
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        current_hp: Some(9571),
                        attr: Some(HeroAttribute {
                            hp: Some(9887),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        current_hp: Some(9422),
                        attr: Some(HeroAttribute {
                            hp: Some(9844),
                            ..Default::default()
                        }),
                        buffs: vec![BuffInfo {
                            uid: Some(1118),
                            buff_id: Some(721001),
                            from_uid: Some(10),
                            count: Some(1),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();

        // Shield-absorbed 0-damage hit on Matilda (uid 11): LostHp = 422 -> base = 422 * 200 / 1000 = 84
        let hit = hit_event(-1, 11, 0);
        let sub = subscriber(11, 10, 721001, 1118, vec![1, 99, 200]);
        let mut ctx = RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub,
            event: Some(&hit),
            paid_assist_grants: &[],
        };
        let ops = runtime_rule_ops(&mut ctx).expect("valid 718 hit");
        assert_eq!(ops.len(), 3);
        assert!(matches!(
            ops[0],
            RuleOp::BuffFeatureMarker(marker)
                if marker.target_uid == 11
                    && marker.effect_type == EffectType::Cure as i32
                    && marker.effect_num == 721001
                    && marker.buff_act_id == 718
        ));
        assert!(matches!(
            ops[1],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))
                if heal.source_uid == 10
                    && heal.target_uid == 11
                    && heal.amount == 84
                    && heal.config_effect == 0
                    && heal.kind == HpHealKind::Normal
        ));
        assert!(matches!(
            ops[2],
            RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeEffectCount(consume)))
                if consume.target_uid == 11
                    && consume.selector == BuffSelector::Uid(1118)
                    && consume.amount == 1
                    && consume.depleted == DepletedBuff::Keep
        ));

        // Non-effectCount carrier with mode=0 (6255579, 718#0#101#10) and source_uid != owner_uid:
        // reads applier's MaxHp (9887 * 10 / 1000 = 98, distinct from holder's 9844) without ConsumeEffectCount
        let sub_max_hp = subscriber(11, 10, 6255579, 1200, vec![0, 101, 10]);
        let mut ctx_max = RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub_max_hp,
            event: Some(&hit),
            paid_assist_grants: &[],
        };
        let max_ops = runtime_rule_ops(&mut ctx_max).expect("valid 718 max-hp hit");
        assert_eq!(max_ops.len(), 2);
        assert!(matches!(
            max_ops[1],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))
                if heal.source_uid == 10 && heal.target_uid == 11 && heal.amount == 98
        ));

        // Verify mode=0 vs mode=1 basis distinction when applier (10: MaxHp 9887) != holder (11: MaxHp 9844) at 100%
        let sub_mode0 = subscriber(11, 10, 6255579, 1201, vec![0, 101, 1000]);
        let sub_mode1 = subscriber(11, 10, 6255579, 1202, vec![1, 101, 1000]);
        let ops_mode0 = runtime_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub_mode0,
            event: Some(&hit),
            paid_assist_grants: &[],
        })
        .unwrap();
        let ops_mode1 = runtime_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub_mode1,
            event: Some(&hit),
            paid_assist_grants: &[],
        })
        .unwrap();
        assert!(matches!(
            ops_mode0[1],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal))) if heal.amount == 9887
        ));
        assert!(matches!(
            ops_mode1[1],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal))) if heal.amount == 9844
        ));

        // Dead holder (owner_alive == false) -> no ops
        let mut dead_sub = sub.clone();
        dead_sub.owner_alive = false;
        let dead_ops = runtime_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &dead_sub,
            event: Some(&hit),
            paid_assist_grants: &[],
        })
        .unwrap();
        assert!(dead_ops.is_empty());

        // Holder at full HP (LostHp == 0 -> amount == 0) -> no marker, no heal, no ConsumeEffectCount
        let full_hp_fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(9844),
                    attr: Some(HeroAttribute {
                        hp: Some(9844),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(1118),
                        buff_id: Some(721001),
                        from_uid: Some(11),
                        count: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let full_hp_managers = BattleManagers::seeded(&full_hp_fight);
        let full_hp_pool = TargetPool::from_fight(&full_hp_fight);
        let full_hp_ops = runtime_rule_ops(&mut RuntimeContext {
            managers: &full_hp_managers,
            pool: &full_hp_pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub,
            event: Some(&hit),
            paid_assist_grants: &[],
        })
        .unwrap();
        assert!(full_hp_ops.is_empty());

        // Hit on another entity -> no ops
        let other_hit = hit_event(-1, 10, 100);
        let mut ctx_other = RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub,
            event: Some(&other_hit),
            paid_assist_grants: &[],
        };
        assert!(runtime_rule_ops(&mut ctx_other).unwrap().is_empty());
    }
}
