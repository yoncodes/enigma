use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{
        DamageFormulaInput, attribute_scaled_damage, calculate_genesis, handler as damage,
        modifiers::{GenesisSource, genesis_multiplier},
    },
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffAccumulateActValue, BuffCommand},
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            self,
            damage_over_time::{poison_can_crit, poison_damage_multiplier},
            registry::{BuffActKind, RuntimeContext},
        },
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [base_permille, bonus_permille] if *base_permille > 0 && *bonus_permille >= 0)
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let subscriber = context.subscriber;
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::PowerfulPoison)
        || !supports(&subscriber.args)
    {
        return None;
    }
    if !matches!(context.event?, BattleEvent::Kind(EventKind::RoundEnd)) {
        return Some(Vec::new());
    }
    if !subscriber.owner_alive || context.managers.hp.current(subscriber.owner_uid) <= 0 {
        return Some(Vec::new());
    }
    let origin = buff_act::command_origin(subscriber)?;
    let rounds_lasted = context
        .managers
        .buff
        .act_value(subscriber.buff_uid, subscriber.key.definition.opcode)
        .saturating_add(1);
    let Some(damage_op) = settlement_damage_op(
        context.managers,
        context.pool,
        context.catalog,
        context.determinism,
        subscriber,
        rounds_lasted,
    ) else {
        return Some(Vec::new());
    };
    let increment_op = RuleOp::Command(BattleCommand::Buff(BuffCommand::AccumulateActValue(
        BuffAccumulateActValue {
            origin,
            target_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            act_id: subscriber.key.definition.opcode,
            delta: 1,
        },
    )));
    Some(vec![increment_op, damage_op])
}

#[cfg(test)]
pub(crate) fn repeat_damage_op(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
) -> Option<RuleOp> {
    repeat_damage_op_with_crit(
        managers,
        pool,
        catalog,
        determinism,
        subscriber,
        |determinism, source_uid, chance| {
            determinism.roll_hidden_crit(
                subscriber.buff_id,
                source_uid,
                subscriber.owner_uid,
                chance,
            )
        },
    )
}

pub(crate) fn scheduled_repeat_damage_op(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    producer_id: i32,
) -> Option<RuleOp> {
    repeat_damage_op_with_crit(
        managers,
        pool,
        catalog,
        determinism,
        subscriber,
        |determinism, source_uid, chance| {
            determinism.roll_scheduled_dot_crit(
                producer_id,
                source_uid,
                subscriber.owner_uid,
                chance,
            )
        },
    )
}

fn repeat_damage_op_with_crit(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    roll_crit: impl FnOnce(&mut RoundDeterminism, i64, i32) -> bool,
) -> Option<RuleOp> {
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::PowerfulPoison)
        || !supports(&subscriber.args)
        || !subscriber.owner_alive
        || managers.hp.current(subscriber.owner_uid) <= 0
    {
        return None;
    }
    let rounds_lasted = managers
        .buff
        .act_value(subscriber.buff_uid, subscriber.key.definition.opcode);
    settlement_damage_op_with_crit(
        managers,
        pool,
        catalog,
        determinism,
        subscriber,
        rounds_lasted,
        roll_crit,
    )
}

fn settlement_damage_op(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    rounds_lasted: i32,
) -> Option<RuleOp> {
    settlement_damage_op_with_crit(
        managers,
        pool,
        catalog,
        determinism,
        subscriber,
        rounds_lasted,
        |determinism, source_uid, chance| {
            determinism.roll_hidden_crit(
                subscriber.buff_id,
                source_uid,
                subscriber.owner_uid,
                chance,
            )
        },
    )
}

fn settlement_damage_op_with_crit(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    rounds_lasted: i32,
    roll_crit: impl FnOnce(&mut RoundDeterminism, i64, i32) -> bool,
) -> Option<RuleOp> {
    let [base_permille, bonus_permille] = subscriber.args.as_slice() else {
        return None;
    };
    let origin = buff_act::command_origin(subscriber)?;
    let source_uid = subscriber.source_uid;
    let genesis = genesis_multiplier(
        managers,
        source_uid,
        subscriber.owner_uid,
        GenesisSource::Periodic,
    );
    let base_amount: i32 = managers
        .buff
        .dot_contributions_for_owner(
            subscriber.owner_uid,
            subscriber.key.definition.opcode,
            subscriber.buff_uid,
        )
        .map(|contributions| {
            contributions
                .into_iter()
                .map(|(damage_per_stack, stacks)| {
                    let unit = calculate_genesis(DamageFormulaInput::genesis(
                        damage_per_stack,
                        1_000,
                        genesis,
                    ))
                    .amount;
                    unit.saturating_mul(stacks)
                })
                .fold(0_i32, i32::saturating_add)
        })
        .unwrap_or_else(|| {
            let base = managers.attribute.base(source_uid, AttrId::Attack);
            let rate = 1_000
                + managers.attribute.get(source_uid, AttrId::Attack)
                + managers.buff.attribute_delta(source_uid, AttrId::Attack);
            let source_attack = base * rate.max(0) / 1_000;
            let damage_per_stack = attribute_scaled_damage(source_attack, *base_permille, 1);
            let unit = calculate_genesis(DamageFormulaInput::genesis(
                damage_per_stack,
                1_000,
                genesis,
            ))
            .amount;
            unit.saturating_mul(subscriber.amount.max(1))
        });
    if base_amount <= 0 {
        return None;
    }
    let resolve_rate = 1_000_i32.saturating_add(rounds_lasted.saturating_mul(*bonus_permille));
    let is_crit = poison_can_crit(managers, pool, source_uid)
        && roll_crit(
            determinism,
            source_uid,
            damage::crit_chance(source_uid, subscriber.owner_uid, pool, managers, &[]),
        );
    let crit_multiplier = if is_crit {
        damage::crit_damage_multiplier(source_uid, subscriber.owner_uid, pool, managers)
    } else {
        1_000
    };
    let mut formula = DamageFormulaInput::genesis(base_amount, resolve_rate, 1_000);
    formula.poison_multiplier = Some(poison_damage_multiplier(
        managers,
        pool,
        catalog,
        determinism,
        source_uid,
        subscriber.owner_uid,
    ));
    formula.crit_multiplier = crit_multiplier;
    formula.is_crit = is_crit;
    let trace = calculate_genesis(formula);
    let amount = trace.amount;
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
        eprintln!(
            "genesis buff_act={} buff={} buff_uid={} source={source_uid} target={} rounds_lasted={rounds_lasted} trace={trace:?}",
            subscriber.key.definition.opcode,
            subscriber.buff_id,
            subscriber.buff_uid,
            subscriber.owner_uid,
        );
    }
    (amount > 0).then_some(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
        HpDamage {
            origin,
            source_uid,
            target_uid: subscriber.owner_uid,
            amount,
            config_effect: 0,
            effect_kind: DamageEffectKind::Genesis,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            leech: None,
            hurt: HurtInfoData {
                from_uid: source_uid,
                is_crit,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: subscriber.key.definition.opcode,
                buff_uid: subscriber.buff_uid,
                hurt_effect_type: if is_crit {
                    EffectType::Origincrit as i32
                } else {
                    EffectType::Origindamage as i32
                },
                display_amount: None,
            },
        },
    ))))
}

#[cfg(test)]
mod tests {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent, subscription::SubscriptionKey},
        manager::{
            BattleManagers,
            buff::{BuffCommand, BuffGrant},
            hp::HpCommand,
        },
        runtime::determinism::RoundDeterminism,
        skill::{
            buff_act::registry::RuntimeContext,
            effect::SkillEffectCatalog,
            rule::{CommandOrigin, DefinitionKey, RuleDomain, output::BattleCommand},
            subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };

    use super::*;

    fn test_fight() -> Fight {
        Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3142),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(2_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-5),
                    model_id: Some(802510103),
                    team_type: Some(2),
                    current_hp: Some(50_000),
                    attr: Some(HeroAttribute {
                        hp: Some(50_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn powerful_poison_subscriber(buff_uid: i64, owner_alive: bool) -> BuffActSubscriber {
        BuffActSubscriber {
            key: SubscriptionKey::new(
                EventKind::RoundEnd,
                DefinitionKey::new(1105, "PowerfulPoison"),
            ),
            owner_uid: -5,
            owner_alive,
            source_uid: 10,
            team_type: 2,
            buff_uid,
            buff_id: 31425003,
            amount: 1,
            act_type: "PowerfulPoison".to_owned(),
            args: vec![1_000, 450],
            effect_time: 302,
            effect_condition: 0,
            raw: "1105#1000#450".to_owned(),
        }
    }

    #[test]
    fn grant_snapshots_converted_count_and_scales_consistently_regardless_of_repeat_order() {
        crate::test_support::init_config();
        let fight = test_fight();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let effect_catalog = SkillEffectCatalog::default();

        let granted = managers
            .execute_buff(BuffCommand::GrantConvertedDot {
                grant: BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60284, "PoisonConvertToPowerfulPoisonBuff"),
                    },
                    source_uid: 10,
                    target_uid: -5,
                    buff_id: 31425003,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
                dot_stacks: 3,
            })
            .unwrap();
        let added = granted.change.added.unwrap();
        let buff_uid = added.buff.uid.unwrap();
        assert_eq!(added.buff.layer, Some(0));
        assert_eq!(
            managers.buff.dot_damage_for_owner(-5, 1105, buff_uid),
            Some(6_000)
        );

        let subscriber = powerful_poison_subscriber(buff_uid, true);
        let mut determinism = RoundDeterminism::default();
        let mut paid_assist_grants = Vec::new();
        let event = BattleEvent::Kind(EventKind::RoundEnd);

        // Round 1 end: 1110 BEFORE 1105 uses rounds_lasted = 0 (1000 permille -> 6000).
        let repeat_r1_before = repeat_damage_op(
            &managers,
            &pool,
            &effect_catalog,
            &mut determinism,
            &subscriber,
        )
        .unwrap();
        assert!(matches!(
            repeat_r1_before,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) if damage.amount == 6_000
        ));

        // Round 1 end: 1105 increments act_value (0 -> 1) and resolves with rounds_lasted = 1 (1450 permille -> 8700).
        let ops_r1 = {
            let mut context = RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &effect_catalog,
                determinism: &mut determinism,
                subscriber: &subscriber,
                event: Some(&event),
                paid_assist_grants: &mut paid_assist_grants,
            };
            rule_ops(&mut context).unwrap()
        };
        assert_eq!(ops_r1.len(), 2);
        let RuleOp::Command(BattleCommand::Buff(increment_r1)) = &ops_r1[0] else {
            panic!(
                "expected BuffCommand::AccumulateActValue, got {:?}",
                ops_r1[0]
            );
        };
        managers.execute_buff(increment_r1.clone()).unwrap();
        assert_eq!(managers.buff.act_value(buff_uid, 1105), 1);
        assert!(matches!(
            &ops_r1[1],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))
                if damage.amount == 8_700
                    && damage.hurt.buff_act_id == 1105
                    && damage.hurt.buff_uid == buff_uid
        ));
        // Round 1 end: 1110 AFTER 1105 uses committed rounds_lasted = 1 (1450 permille -> 8700).
        let repeat_r1_after = repeat_damage_op(
            &managers,
            &pool,
            &effect_catalog,
            &mut determinism,
            &subscriber,
        )
        .unwrap();
        assert!(matches!(
            repeat_r1_after,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) if damage.amount == 8_700
        ));

        // Advancing to Round 2 does not pre-increment elapsed rounds before 1105 settles.
        managers.begin_reaction_round();
        assert_eq!(managers.buff.act_value(buff_uid, 1105), 1);

        // Round 2 end: 1110 running BEFORE 1105 still uses rounds_lasted = 1 (1450 permille -> 8700).
        let repeat_r2_before = repeat_damage_op(
            &managers,
            &pool,
            &effect_catalog,
            &mut determinism,
            &subscriber,
        )
        .unwrap();
        assert!(matches!(
            repeat_r2_before,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) if damage.amount == 8_700
        ));
        let ops_r2 = {
            let mut context = RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &effect_catalog,
                determinism: &mut determinism,
                subscriber: &subscriber,
                event: Some(&event),
                paid_assist_grants: &mut paid_assist_grants,
            };
            rule_ops(&mut context).unwrap()
        };
        assert_eq!(ops_r2.len(), 2);
        let RuleOp::Command(BattleCommand::Buff(increment_r2)) = &ops_r2[0] else {
            panic!(
                "expected BuffCommand::AccumulateActValue, got {:?}",
                ops_r2[0]
            );
        };
        managers.execute_buff(increment_r2.clone()).unwrap();
        assert_eq!(managers.buff.act_value(buff_uid, 1105), 2);
        assert!(matches!(
            &ops_r2[1],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) if damage.amount == 11_400
        ));
    }

    #[test]
    fn dead_carrier_emits_no_powerful_poison_damage() {
        crate::test_support::init_config();
        let fight = test_fight();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let effect_catalog = SkillEffectCatalog::default();
        let subscriber = powerful_poison_subscriber(999, false);
        let mut determinism = RoundDeterminism::default();
        let mut paid_assist_grants = Vec::new();
        let event = BattleEvent::Kind(EventKind::RoundEnd);

        let ops = {
            let mut context = RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &effect_catalog,
                determinism: &mut determinism,
                subscriber: &subscriber,
                event: Some(&event),
                paid_assist_grants: &mut paid_assist_grants,
            };
            rule_ops(&mut context).unwrap()
        };
        assert!(ops.is_empty());
        assert!(
            repeat_damage_op(
                &managers,
                &pool,
                &effect_catalog,
                &mut determinism,
                &subscriber,
            )
            .is_none()
        );
    }

    #[test]
    fn hidden_crit_override_applies_poison_critical_multiplier_when_poison_can_crit() {
        crate::test_support::init_config();
        let fight = test_fight();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let effect_catalog = SkillEffectCatalog::default();

        // Grant PoisonCrit (Tuesday's 30980141) to attacker 10 so Poison can crit.
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 30980141,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
        let granted = managers
            .execute_buff(BuffCommand::GrantConvertedDot {
                grant: BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60284, "PoisonConvertToPowerfulPoisonBuff"),
                    },
                    source_uid: 10,
                    target_uid: -5,
                    buff_id: 31425003,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
                dot_stacks: 1,
            })
            .unwrap();
        let buff_uid = granted.change.added.unwrap().buff.uid.unwrap();
        let subscriber = powerful_poison_subscriber(buff_uid, true);

        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(31425003, 10, [true, false]);
        let mut paid_assist_grants = Vec::new();
        let event = BattleEvent::Kind(EventKind::RoundEnd);

        let crit_ops = {
            let mut context = RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &effect_catalog,
                determinism: &mut determinism,
                subscriber: &subscriber,
                event: Some(&event),
                paid_assist_grants: &mut paid_assist_grants,
            };
            rule_ops(&mut context).unwrap()
        };
        let non_crit_ops = {
            let mut context = RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &effect_catalog,
                determinism: &mut determinism,
                subscriber: &subscriber,
                event: Some(&event),
                paid_assist_grants: &mut paid_assist_grants,
            };
            rule_ops(&mut context).unwrap()
        };

        let RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(crit_dmg))) = &crit_ops[1] else {
            panic!("expected crit damage");
        };
        let RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(non_crit_dmg))) = &non_crit_ops[1]
        else {
            panic!("expected non-crit damage");
        };
        assert!(crit_dmg.hurt.is_crit);
        assert_eq!(
            crit_dmg.hurt.hurt_effect_type,
            EffectType::Origincrit as i32
        );
        assert!(!non_crit_dmg.hurt.is_crit);
        assert_eq!(
            non_crit_dmg.hurt.hurt_effect_type,
            EffectType::Origindamage as i32
        );
        assert!(crit_dmg.amount > non_crit_dmg.amount);
    }

    #[test]
    fn periodic_genesis_bonus_truncates_per_converted_stack_before_stack_sum_and_resolve_rate() {
        crate::test_support::init_config();
        let mut fight = test_fight();
        fight.attacker.as_mut().unwrap().entitys[0]
            .attr
            .as_mut()
            .unwrap()
            .attack = Some(2_222);
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let effect_catalog = SkillEffectCatalog::default();

        // Grant Genesis DMG Up (4120009: 520#100|522#100 -> periodic genesis_multiplier = 1200).
        // Per-stack base for 31420003 (1105#500#250) is 2222 * 500 / 1000 = 1111.
        // Per-stack Genesis truncates 1111 * 1200 / 1000 = 1333.2 -> 1333.
        // Over 5 stacks: 1333 * 5 = 6665 (vs 5555 * 1200 / 1000 = 6666 without per-stack truncation).
        // At rounds_lasted = 1 (1250 permille): 6665 * 1250 / 1000 = 8331 (vs 8332).
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 4120009,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
        let granted = managers
            .execute_buff(BuffCommand::GrantConvertedDot {
                grant: BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60284, "PoisonConvertToPowerfulPoisonBuff"),
                    },
                    source_uid: 10,
                    target_uid: -5,
                    buff_id: 31420003,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
                dot_stacks: 5,
            })
            .unwrap();
        let buff_uid = granted.change.added.unwrap().buff.uid.unwrap();
        assert_eq!(
            managers
                .buff
                .dot_contributions_for_owner(-5, 1105, buff_uid),
            Some(vec![(1_111, 5)])
        );

        let subscriber = BuffActSubscriber {
            buff_id: 31420003,
            args: vec![500, 250],
            raw: "1105#500#250".to_owned(),
            ..powerful_poison_subscriber(buff_uid, true)
        };
        let mut determinism = RoundDeterminism::default();
        let mut paid_assist_grants = Vec::new();
        let event = BattleEvent::Kind(EventKind::RoundEnd);

        let repeat_before = repeat_damage_op(
            &managers,
            &pool,
            &effect_catalog,
            &mut determinism,
            &subscriber,
        )
        .unwrap();
        assert!(matches!(
            repeat_before,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) if damage.amount == 6_665
        ));

        let ops_r1 = {
            let mut context = RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &effect_catalog,
                determinism: &mut determinism,
                subscriber: &subscriber,
                event: Some(&event),
                paid_assist_grants: &mut paid_assist_grants,
            };
            rule_ops(&mut context).unwrap()
        };
        assert!(matches!(
            &ops_r1[1],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) if damage.amount == 8_331
        ));
    }
}
