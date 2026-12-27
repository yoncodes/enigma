use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{
        DamageFormulaInput, calculate_genesis,
        modifiers::{GenesisSource, genesis_multiplier},
    },
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        buff::{BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector},
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        buff_act::{
            BuffActRuleOp,
            registry::{BuffActKind, RuntimeContext},
        },
        rule::output::{BattleCommand, RuleOp},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spec {
    rate_permille: i32,
    ally_buff_id: i32,
}

fn parse(args: &[i32]) -> Option<Spec> {
    let [rate_permille, ally_buff_id] = *args else {
        return None;
    };
    (rate_permille > 0 && ally_buff_id >= 0).then_some(Spec {
        rate_permille,
        ally_buff_id,
    })
}

pub fn supports(args: &[i32]) -> bool {
    parse(args).is_some()
}

pub fn referenced_ally_buff(args: &[i32]) -> Option<i32> {
    parse(args)
        .map(|spec| spec.ally_buff_id)
        .filter(|buff_id| *buff_id > 0)
}

pub fn scoped_rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !super::subscriber_is_kind(subscriber, BuffActKind::Seed)
        || !matches!(context.event?, BattleEvent::Kind(EventKind::RoundEnd))
    {
        return None;
    }
    let spec = parse(&subscriber.args)?;
    let managers = context.managers;
    let source_uid = subscriber.source_uid;
    let target_uid = subscriber.owner_uid;
    let layers = managers
        .buff
        .instance_layers(target_uid, subscriber.buff_uid);
    if !subscriber.owner_alive || managers.hp.current(target_uid) <= 0 || layers <= 0 {
        return Some(Vec::new());
    }
    let living_allies: Vec<i64> = context
        .pool
        .field_allies(source_uid)
        .into_iter()
        .map(|entity| entity.uid)
        .filter(|uid| managers.hp.current(*uid) > 0)
        .collect();
    if living_allies.is_empty() {
        return Some(Vec::new());
    }

    let total_attack: i64 = living_allies
        .iter()
        .map(|uid| i64::from(managers.origin_attribute(*uid, AttrId::Attack)))
        .sum();
    let average_attack =
        (total_attack / living_allies.len() as i64).clamp(0, i64::from(i32::MAX)) as i32;
    let total_rate = spec.rate_permille.saturating_mul(layers);
    let formula = DamageFormulaInput::genesis(
        average_attack,
        total_rate,
        genesis_multiplier(managers, source_uid, target_uid, GenesisSource::Periodic),
    );
    let amount = calculate_genesis(formula).amount;
    let origin = super::command_origin(subscriber)?;

    let mut ops = Vec::with_capacity(living_allies.len() + 2);
    if amount > 0 {
        ops.push(BuffActRuleOp::subscriber_from_applier(RuleOp::Command(
            BattleCommand::Hp(HpCommand::Damage(HpDamage {
                origin,
                source_uid,
                target_uid,
                amount,
                config_effect: 0,
                effect_kind: DamageEffectKind::Genesis,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    from_uid: source_uid,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 0,
                    damage_from: HurtDamageFromType::Buff,
                    buff_act_id: subscriber.key.definition.opcode,
                    buff_uid: subscriber.buff_uid,
                    hurt_effect_type: EffectType::Origindamage as i32,
                    display_amount: None,
                },
                leech: None,
            })),
        )));
    }

    if spec.ally_buff_id > 0 {
        for ally_uid in living_allies {
            ops.push(BuffActRuleOp::subscriber_from_applier(RuleOp::Command(
                BattleCommand::Buff(BuffCommand::GrantUsingChildUid(BuffGrant {
                    origin,
                    source_uid: target_uid,
                    target_uid: ally_uid,
                    buff_id: spec.ally_buff_id,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                })),
            )));
        }
    }

    Some(ops)
}

pub fn after_settlement_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !super::subscriber_is_kind(subscriber, BuffActKind::Seed)
        || !matches!(context.event?, BattleEvent::Kind(EventKind::RoundEnd))
    {
        return None;
    }
    let _spec = parse(&subscriber.args)?;
    let managers = context.managers;
    let source_uid = subscriber.source_uid;
    let target_uid = subscriber.owner_uid;
    let layers = managers
        .buff
        .instance_layers(target_uid, subscriber.buff_uid);
    if !subscriber.owner_alive || managers.hp.current(target_uid) <= 0 || layers <= 0 {
        return Some(Vec::new());
    }
    let has_living_ally = context
        .pool
        .field_allies(source_uid)
        .into_iter()
        .any(|entity| managers.hp.current(entity.uid) > 0);
    if !has_living_ally {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    Some(vec![BuffActRuleOp::separate_subscriber_from_applier(
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
            BuffRemove {
                origin,
                target_uid,
                selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
            },
        ))),
    )])
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use super::*;
    use crate::engine::{
        event::subscription::SubscriptionKey,
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{
            effect::SkillEffectCatalog, rule::DefinitionKey, subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };

    fn subscriber(args: Vec<i32>, layers: i32) -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid: -2,
            source_uid: 1,
            buff_uid: 1101,
            buff_id: 30030210,
            team_type: 2,
            owner_alive: true,
            amount: layers,
            key: SubscriptionKey::new(EventKind::RoundEnd, DefinitionKey::new(1035, "Seed")),
            act_type: "Seed".to_owned(),
            effect_time: 302,
            effect_condition: 0,
            args,
            raw: "1035#4000#30030211".to_owned(),
        }
    }

    fn fight() -> Fight {
        Fight {
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(1),
                        team_type: Some(1),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(1_000),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(2),
                        team_type: Some(1),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(2_000),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(3),
                        team_type: Some(1),
                        current_hp: Some(0),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(9_000),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(50_000),
                    attr: Some(HeroAttribute {
                        hp: Some(50_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(1101),
                        buff_id: Some(30030210),
                        from_uid: Some(1),
                        layer: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn validator_accepts_positive_rate_and_non_negative_ally_buff() {
        assert!(supports(&[4000, 0]));
        assert!(supports(&[4000, 30030211]));
        assert!(!supports(&[0, 30030211]));
        assert!(!supports(&[4000, -1]));
        assert!(!supports(&[4000]));
        assert_eq!(referenced_ally_buff(&[4000, 0]), None);
        assert_eq!(referenced_ally_buff(&[4000, 30030211]), Some(30030211));
    }

    #[test]
    fn explodes_for_average_living_ally_attack_grants_ally_buff_and_removes_self() {
        let fight = fight();
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let sub = subscriber(vec![4000, 30030211], 3);
        let event = BattleEvent::Kind(EventKind::RoundEnd);

        let ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();

        // Living allies: uid 1 (1000 ATK) & uid 2 (2000 ATK) -> avg 1500 ATK; dead uid 3 ignored.
        // 1500 * 4000 * 3 / 1000 = 18000 Genesis DMG.
        assert_eq!(ops.len(), 3);
        assert!(matches!(
            &ops[0].op,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(dmg)))
                if dmg.amount == 18_000
                    && dmg.source_uid == 1
                    && dmg.target_uid == -2
                    && dmg.hurt.buff_act_id == 1035
                    && !dmg.hurt.is_crit
        ));
        assert!(matches!(
            &ops[1].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantUsingChildUid(grant)))
                if grant.source_uid == -2 && grant.target_uid == 1 && grant.buff_id == 30030211
        ));
        assert!(matches!(
            &ops[2].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantUsingChildUid(grant)))
                if grant.source_uid == -2 && grant.target_uid == 2 && grant.buff_id == 30030211
        ));

        let cleanup_ops = after_settlement_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();
        assert_eq!(cleanup_ops.len(), 1);
        assert!(matches!(
            &cleanup_ops[0].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(rem)))
                if rem.target_uid == -2 && rem.selector == BuffRemoveSelector::Uid(1101)
        ));
        assert!(!cleanup_ops[0].group_with_siblings);

        // With ally_buff_id == 0, only damage is emitted in Immediate; removal stays in AfterSettlement.
        let no_buff = subscriber(vec![4000, 0], 1);
        let ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &no_buff,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();
        assert_eq!(ops.len(), 1);
    }

    #[test]
    fn reads_live_buff_layers_and_skips_dead_or_removed_targets() {
        let mut fight = fight();
        // Live buff has 9 layers (e.g. after a mid-RoundEnd transfer), while the pre-RoundEnd
        // subscriber snapshot still reports 3.
        fight.defender.as_mut().unwrap().entitys[0].buffs[0].layer = Some(9);
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let stale_sub = subscriber(vec![4000, 30030211], 3);
        let event = BattleEvent::Kind(EventKind::RoundEnd);

        let ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &stale_sub,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();

        // 1500 avg ATK * 4000 * 9 / 1000 = 54000 Genesis DMG (using live 9 layers, not stale 3).
        assert!(matches!(
            &ops[0].op,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(dmg)))
                if dmg.amount == 54_000 && dmg.target_uid == -2 && dmg.hurt.buff_act_id == 1035
        ));

        // Dead target emits no detonation ops even if subscriber.owner_alive was true before RoundEnd.
        let mut dead_fight = fight.clone();
        dead_fight.defender.as_mut().unwrap().entitys[0].current_hp = Some(0);
        let dead_managers = BattleManagers::seeded(&dead_fight);
        let dead_pool = TargetPool::from_fight(&dead_fight);
        let dead_ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &dead_managers,
            pool: &dead_pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &stale_sub,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();
        assert!(dead_ops.is_empty());
    }
}
