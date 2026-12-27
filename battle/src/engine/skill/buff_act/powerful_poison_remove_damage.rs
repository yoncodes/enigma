use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{
        DamageFormulaInput, attribute_scaled_damage, calculate_genesis, handler as damage,
        modifiers::{GenesisSource, genesis_multiplier},
    },
    entity::attr::AttrId,
    event::payload::{BattleEvent, BuffExpiry},
    manager::{
        BattleManagers,
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            self,
            damage_over_time::{poison_can_crit, poison_damage_multiplier},
            registry::{BuffActKind, POWERFUL_POISON_KEY, RuntimeContext},
        },
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [rate_permille] if *rate_permille > 0)
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let subscriber = context.subscriber;
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::PowerfulPoisonRemoveDamage)
        || !supports(&subscriber.args)
    {
        return None;
    }
    let Some(BattleEvent::BuffsSettled(changes)) = context.event else {
        return Some(Vec::new());
    };
    if !subscriber.owner_alive || context.managers.hp.current(subscriber.owner_uid) <= 0 {
        return Some(Vec::new());
    }
    let [rate_permille] = subscriber.args.as_slice() else {
        return None;
    };
    let mut ops = Vec::new();
    for change in changes {
        if change.target_uid != subscriber.owner_uid
            || !matches!(change.expiry, BuffExpiry::Duration(_))
            || change.act_id != POWERFUL_POISON_KEY.opcode
        {
            continue;
        }
        let rounds_lasted = change.act_value;
        if let Some(op) = expiration_damage_op(
            context.managers,
            context.pool,
            context.catalog,
            context.determinism,
            subscriber,
            *rate_permille,
            rounds_lasted,
        ) {
            ops.push(op);
        }
    }
    Some(ops)
}

fn expiration_damage_op(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    rate_permille: i32,
    rounds_lasted: i32,
) -> Option<RuleOp> {
    if rounds_lasted <= 0 {
        return None;
    }
    let origin = buff_act::command_origin(subscriber)?;
    let source_uid = subscriber.source_uid;
    let base = managers.attribute.base(source_uid, AttrId::Attack);
    let rate = 1_000
        + managers.attribute.get(source_uid, AttrId::Attack)
        + managers.buff.attribute_delta(source_uid, AttrId::Attack);
    let source_features = managers.buff.active_features(&managers.hp);
    let flat_attack = crate::engine::manager::flat_feature_attribute_delta(
        &managers.buff,
        &managers.attribute,
        &source_features,
        source_uid,
        AttrId::Attack,
    )
    .saturating_add(
        managers
            .buff
            .fixed_attribute_delta(source_uid, AttrId::Attack),
    );
    let source_attack = (base * rate.max(0) / 1_000).saturating_add(flat_attack);
    let base_amount = attribute_scaled_damage(source_attack, rate_permille, rounds_lasted);
    if base_amount <= 0 {
        return None;
    }
    let is_crit = poison_can_crit(managers, pool, source_uid)
        && determinism.roll_hidden_crit(
            subscriber.buff_id,
            source_uid,
            subscriber.owner_uid,
            damage::crit_chance(source_uid, subscriber.owner_uid, pool, managers, &[]),
        );
    let crit_multiplier = if is_crit {
        damage::crit_damage_multiplier(source_uid, subscriber.owner_uid, pool, managers)
    } else {
        1_000
    };
    let mut formula = DamageFormulaInput::genesis(
        base_amount,
        1_000,
        genesis_multiplier(
            managers,
            source_uid,
            subscriber.owner_uid,
            GenesisSource::Periodic,
        ),
    );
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
            "genesis buff_act={} buff={} buff_uid={} source={source_uid} target={} rounds_lasted={rounds_lasted} source_attack={source_attack} trace={trace:?}",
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
        event::{
            kind::EventKind,
            payload::{BattleEvent, BuffChangeEvent, BuffExpiry},
            subscription::SubscriptionKey,
        },
        manager::{BattleManagers, hp::HpCommand},
        runtime::determinism::RoundDeterminism,
        skill::{
            buff_act::registry::RuntimeContext,
            effect::SkillEffectCatalog,
            rule::{DefinitionKey, output::BattleCommand},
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
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(30800111),
                        uid: Some(1497),
                        from_uid: Some(10),
                        duration: Some(2),
                        count: Some(1),
                        act_common_params: Some("767#500".to_owned()),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-5),
                    model_id: Some(109400001),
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

    fn subscriber(rate_permille: i32, owner_alive: bool) -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid: -5,
            source_uid: 10,
            team_type: 2,
            buff_uid: 1300,
            buff_id: 31420009,
            key: SubscriptionKey::new(
                EventKind::RoundEndFinalSettlement,
                DefinitionKey::new(1108, "PowerfulPoisonRemoveDamage"),
            ),
            act_type: "PowerfulPoisonRemoveDamage".to_owned(),
            effect_time: 307,
            effect_condition: 0,
            args: vec![rate_permille],
            raw: format!("1108#{rate_permille}"),
            amount: 1,
            owner_alive,
        }
    }

    fn settled_powerful_poison(
        target_uid: i64,
        act_id: i32,
        act_value: i32,
        expiry: BuffExpiry,
    ) -> BuffChangeEvent {
        BuffChangeEvent {
            source_uid: 10,
            target_uid,
            buff_uid: 1314,
            buff_id: 31420003,
            before_amount: 2,
            after_amount: 0,
            added_totals: None,
            act_id,
            act_value,
            replaced_fixed_max_hp: None,
            replaced_buff_id: None,
            depleted_by: None,
            expiry,
        }
    }

    #[test]
    fn supports_ramona_single_arg_rates_and_rejects_invalid_or_two_arg_forms() {
        assert!(supports(&[3_500]));
        assert!(supports(&[5_500]));
        assert!(supports(&[7_500]));
        assert!(!supports(&[]));
        assert!(!supports(&[0]));
        assert!(!supports(&[-100]));
        assert!(!supports(&[114350001, 5_000]));
    }

    #[test]
    fn expired_powerful_poison_deals_genesis_poison_damage_scaling_with_rounds_and_fixed_atk() {
        crate::test_support::init_config();
        let fight = test_fight();
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();

        // Seeded +500 flat ATK (Kakania Solace 30800111 767#500) on Ramona -> effective ATK = 2_500.
        // act_value = 2 (committed after 2 round-end settlements) -> 2_500 * 350% * 2 = 17_500.
        let event = BattleEvent::BuffsSettled(vec![
            settled_powerful_poison(-5, 1105, 2, BuffExpiry::Duration(303)),
            // Ignored: wrong target, wrong act_id, non-duration removal.
            settled_powerful_poison(-4, 1105, 2, BuffExpiry::Duration(303)),
            settled_powerful_poison(-5, 803, 2, BuffExpiry::Duration(303)),
            settled_powerful_poison(-5, 1105, 2, BuffExpiry::None),
        ]);
        let sub = subscriber(3_500, true);
        let mut paid_assist_grants = Vec::new();
        let ops = rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &sub,
            event: Some(&event),
            paid_assist_grants: &mut paid_assist_grants,
        })
        .expect("supported 1108");

        assert_eq!(ops.len(), 1);
        let RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) = &ops[0] else {
            panic!("expected HpCommand::Damage, got {:?}", ops[0]);
        };
        assert_eq!(damage.source_uid, 10);
        assert_eq!(damage.target_uid, -5);
        assert_eq!(damage.amount, 17_500);
        assert_eq!(damage.effect_kind, DamageEffectKind::Genesis);
        assert_eq!(damage.hurt.buff_act_id, 1108);
        assert_eq!(damage.hurt.buff_uid, 1300);
        assert_eq!(damage.hurt.damage_from, HurtDamageFromType::Buff);
    }
}
