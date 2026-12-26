use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    damage::{
        DamageFormulaInput, calculate_genesis,
        handler::{crit_chance, crit_damage_multiplier},
        modifiers::{GenesisSource, genesis_multiplier},
    },
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{
            BuffCommand, BuffConsume, BuffGrant, BuffRemove, BuffRemoveSelector, BuffSelector,
            DepletedBuff,
        },
        card::{CardAddSkill3, CardCommand},
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        behavior::magic_circle,
        buff_act::{
            BuffActRuleOp,
            registry::{BuffActKind, RuntimeContext},
        },
        rule::output::{BattleCommand, EffectMarker, RuleOp},
        target::TargetContext,
    },
};

const COLD_SATURDAY_HURT_EFFECT_TYPE: i32 = 336;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct HurtSpec {
    base_rate: i32,
    per_stack_rate: i32,
    consume_stacks: i32,
    return_buff_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProSpec {
    bonus_per_stack_rate: i32,
    hiss_skill_id: i32,
}

fn parse_hurt(args: &[i32]) -> Option<HurtSpec> {
    let [base_rate, per_stack_rate, consume_stacks, return_buff_id] = *args else {
        return None;
    };
    (base_rate > 0 && per_stack_rate > 0 && consume_stacks > 0 && return_buff_id > 0).then_some(
        HurtSpec {
            base_rate,
            per_stack_rate,
            consume_stacks,
            return_buff_id,
        },
    )
}

fn parse_pro(args: &[i32]) -> Option<ProSpec> {
    let [bonus_per_stack_rate, hiss_skill_id] = *args else {
        return None;
    };
    (bonus_per_stack_rate > 0 && hiss_skill_id > 0).then_some(ProSpec {
        bonus_per_stack_rate,
        hiss_skill_id,
    })
}

pub fn supports_hurt(args: &[i32]) -> bool {
    parse_hurt(args).is_some()
}

pub fn supports_pro(args: &[i32]) -> bool {
    parse_pro(args).is_some()
}

pub fn referenced_return_buff(args: &[i32]) -> Option<i32> {
    parse_hurt(args).map(|spec| spec.return_buff_id)
}

pub fn referenced_pro_skill(args: &[i32]) -> Option<i32> {
    parse_pro(args).map(|spec| spec.hiss_skill_id)
}

fn active_pro(managers: &BattleManagers, holder_uid: i64) -> Option<ProSpec> {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == holder_uid && super::is_kind(feature, BuffActKind::ColdSaturdayPro)
        })
        .find_map(|feature| parse_pro(feature.values.get(1..)?))
}

pub fn scoped_rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !super::subscriber_is_kind(subscriber, BuffActKind::ColdSaturdayHurt) {
        return None;
    }
    let spec = parse_hurt(&subscriber.args)?;
    let event = context.event?;
    if matches!(event, BattleEvent::Kind(EventKind::RoundEnd)) {
        round_end_ops(context, spec)
    } else if let BattleEvent::EntityDied(death) = event {
        death_transfer_ops(context, death.target_uid)
    } else {
        None
    }
}

fn round_end_ops(context: &mut RuntimeContext<'_>, spec: HurtSpec) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let managers = context.managers;
    let source_uid = subscriber.source_uid;
    let target_uid = subscriber.owner_uid;
    let layers = subscriber.amount;
    if !subscriber.owner_alive || layers <= 0 {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    let pro = active_pro(managers, target_uid);
    let per_stack = spec
        .per_stack_rate
        .saturating_add(pro.map_or(0, |pro| pro.bonus_per_stack_rate));
    let total_rate = spec
        .base_rate
        .saturating_add(per_stack.saturating_mul(layers));

    let attack = managers.origin_attribute(source_uid, AttrId::Attack);
    let mut formula = DamageFormulaInput::genesis(
        attack,
        total_rate,
        genesis_multiplier(managers, source_uid, target_uid, GenesisSource::Periodic),
    );
    let mut field_attributes = Vec::new();
    magic_circle::emit_attributes(
        &mut field_attributes,
        source_uid,
        0,
        crate::engine::skill::behavior::rate::RateRuntime {
            effects: context.catalog,
            managers,
            pool: context.pool,
            context: TargetContext {
                runtime_target_uid: target_uid,
                ..Default::default()
            },
        },
        context.determinism,
        Some(AttrId::UltimateMight),
    );
    formula.might = field_attributes.into_iter().map(|(_, value)| value).fold(
        1_000i32.saturating_add(managers.origin_attribute(source_uid, AttrId::UltimateMight)),
        i32::saturating_add,
    );
    formula.is_crit = context.determinism.roll_periodic_origin_crit(
        subscriber.buff_id,
        source_uid,
        target_uid,
        crit_chance(source_uid, target_uid, context.pool, managers, &[]),
    );
    if formula.is_crit {
        formula.crit_multiplier =
            crit_damage_multiplier(source_uid, target_uid, context.pool, managers);
    }
    let amount = calculate_genesis(formula).amount;

    let mut ops = vec![BuffActRuleOp::subscriber(RuleOp::BuffFeatureMarker(
        crate::engine::manager::buff::BuffMarkerResult::new(
            target_uid,
            EffectType::None as i32,
            subscriber.buff_id,
            subscriber.key.definition.opcode,
        ),
    ))];
    if amount > 0 {
        let hurt_effect = if formula.is_crit {
            EffectType::Origincrit
        } else {
            EffectType::Origindamage
        };
        ops.push(BuffActRuleOp::subscriber(RuleOp::Command(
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
                    is_crit: formula.is_crit,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 0,
                    damage_from: HurtDamageFromType::Buff,
                    buff_act_id: subscriber.key.definition.opcode,
                    buff_uid: subscriber.buff_uid,
                    hurt_effect_type: hurt_effect as i32,
                    display_amount: None,
                },
                leech: None,
            })),
        )));
    }

    if let Some(pro) = pro {
        ops.push(BuffActRuleOp::subscriber(RuleOp::EffectMarker(
            EffectMarker::new(target_uid, COLD_SATURDAY_HURT_EFFECT_TYPE, layers, 0)
                .with_buff_act_id(subscriber.key.definition.opcode)
                .with_reserve_str(source_uid.to_string()),
        )));
        if let (Some(hero_id), Some(source_team)) = (
            managers.entity.model_id(source_uid),
            context.pool.team_type(source_uid),
        ) {
            for _ in 0..layers {
                ops.push(BuffActRuleOp::subscriber(RuleOp::Command(
                    BattleCommand::Card(CardCommand::AddSkill3(CardAddSkill3 {
                        origin,
                        target_uid: source_uid,
                        skill_id: pro.hiss_skill_id,
                        hero_id,
                        team_type: source_team,
                    })),
                )));
                ops.push(BuffActRuleOp::subscriber(RuleOp::Command(
                    BattleCommand::Card(CardCommand::ComposeAdjacent { origin }),
                )));
            }
        }
        ops.push(BuffActRuleOp::causing_parent(RuleOp::Command(
            BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(BuffRemove {
                origin,
                target_uid,
                selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
            })),
        )));
    } else {
        let converted = spec.consume_stacks.min(layers);
        ops.push(BuffActRuleOp::subscriber(RuleOp::Command(
            BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                origin,
                target_uid,
                selector: BuffSelector::Uid(subscriber.buff_uid),
                amount: converted,
                depleted: DepletedBuff::Remove,
            })),
        )));
        if managers.hp.current(source_uid) > 0 {
            ops.push(BuffActRuleOp::subscriber(RuleOp::Command(
                BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid,
                    target_uid: source_uid,
                    buff_id: spec.return_buff_id,
                    amount: Some(converted),
                    occurrences: 1,
                    child_uid_reservations: 0,
                })),
            )));
        }
    }

    Some(ops)
}

fn death_transfer_ops(
    context: &mut RuntimeContext<'_>,
    dead_uid: i64,
) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let managers = context.managers;
    let layers = managers
        .buff
        .instance_layers(dead_uid, subscriber.buff_uid)
        .max(subscriber.amount);
    if dead_uid != subscriber.owner_uid || layers <= 0 {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    if let Some(pro) = active_pro(managers, dead_uid) {
        let source_uid = subscriber.source_uid;
        let mut ops = Vec::with_capacity(layers as usize * 2 + 2);
        ops.push(
            BuffActRuleOp::causing_parent(RuleOp::Command(BattleCommand::Buff(
                BuffCommand::RemoveAfterTrigger(BuffRemove {
                    origin,
                    target_uid: dead_uid,
                    selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
                }),
            )))
            .after_settlement(),
        );
        ops.push(
            BuffActRuleOp::causing_parent(RuleOp::EffectMarker(
                EffectMarker::new(dead_uid, COLD_SATURDAY_HURT_EFFECT_TYPE, layers, 0)
                    .with_buff_act_id(subscriber.key.definition.opcode)
                    .with_reserve_str(source_uid.to_string()),
            ))
            .after_settlement(),
        );
        if let (Some(hero_id), Some(source_team)) = (
            managers.entity.model_id(source_uid),
            context.pool.team_type(source_uid),
        ) {
            for _ in 0..layers {
                ops.push(
                    BuffActRuleOp::causing_parent(RuleOp::Command(BattleCommand::Card(
                        CardCommand::AddSkill3(CardAddSkill3 {
                            origin,
                            target_uid: source_uid,
                            skill_id: pro.hiss_skill_id,
                            hero_id,
                            team_type: source_team,
                        }),
                    )))
                    .after_settlement(),
                );
                ops.push(
                    BuffActRuleOp::causing_parent(RuleOp::Command(BattleCommand::Card(
                        CardCommand::ComposeAdjacent { origin },
                    )))
                    .after_settlement(),
                );
            }
        }
        return Some(ops);
    }
    let next_holder = context
        .pool
        .field_allies(dead_uid)
        .into_iter()
        .map(|entity| entity.uid)
        .filter(|uid| *uid != dead_uid && managers.hp.current(*uid) > 0)
        .max_by_key(|uid| managers.origin_attribute(*uid, AttrId::Attack));
    let Some(target_uid) = next_holder else {
        return Some(Vec::new());
    };
    Some(vec![
        BuffActRuleOp::separate_independent_command(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: subscriber.source_uid,
                target_uid,
                buff_id: subscriber.buff_id,
                amount: Some(layers),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )))
        .after_settlement(),
    ])
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use super::*;
    use crate::engine::{
        event::{payload::EntityDiedEvent, subscription::SubscriptionKey},
        runtime::determinism::RoundDeterminism,
        skill::{
            effect::SkillEffectCatalog, rule::DefinitionKey, subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };

    fn hurt_subscriber(layers: i32) -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid: -1,
            source_uid: 1,
            buff_uid: 1299,
            buff_id: 31160100,
            team_type: 2,
            owner_alive: true,
            amount: layers,
            key: SubscriptionKey::new(
                EventKind::RoundEnd,
                DefinitionKey::new(948, "ColdSaturdayHurt"),
            ),
            act_type: "ColdSaturdayHurt".to_owned(),
            effect_time: 302,
            effect_condition: 0,
            args: vec![500, 200, 1, 31160099],
            raw: "948#500#200#1#31160099".to_owned(),
        }
    }

    fn fight_with(pro_active: bool) -> Fight {
        let mut target_buffs = vec![BuffInfo {
            uid: Some(1299),
            buff_id: Some(31160100),
            from_uid: Some(1),
            layer: Some(4),
            ..Default::default()
        }];
        if pro_active {
            target_buffs.push(BuffInfo {
                uid: Some(1300),
                buff_id: Some(31160131),
                from_uid: Some(1),
                layer: Some(1),
                ..Default::default()
            });
        }
        Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(1),
                    model_id: Some(3116),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(-1),
                        model_id: Some(1001),
                        team_type: Some(2),
                        current_hp: Some(100_000),
                        attr: Some(HeroAttribute {
                            hp: Some(100_000),
                            attack: Some(500),
                            ..Default::default()
                        }),
                        buffs: target_buffs,
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-2),
                        model_id: Some(1002),
                        team_type: Some(2),
                        current_hp: Some(100_000),
                        attr: Some(HeroAttribute {
                            hp: Some(100_000),
                            attack: Some(800),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-3),
                        model_id: Some(1003),
                        team_type: Some(2),
                        current_hp: Some(100_000),
                        attr: Some(HeroAttribute {
                            hp: Some(100_000),
                            attack: Some(1_200),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn validators_accept_exact_shapes_and_reject_malformed_args() {
        assert!(supports_hurt(&[500, 200, 1, 31160099]));
        assert!(!supports_hurt(&[500, 200, 1]));
        assert!(!supports_hurt(&[0, 200, 1, 31160099]));
        assert_eq!(
            referenced_return_buff(&[500, 200, 1, 31160099]),
            Some(31160099)
        );

        assert!(supports_pro(&[500, 31160101]));
        assert!(!supports_pro(&[500]));
        assert!(!supports_pro(&[0, 31160101]));
        assert_eq!(referenced_pro_skill(&[500, 31160101]), Some(31160101));
    }

    #[test]
    fn round_end_without_pro_deals_genesis_damage_and_returns_one_stack() {
        crate::test_support::init_config();
        let fight = fight_with(false);
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let subscriber = hurt_subscriber(4);
        let event = BattleEvent::Kind(EventKind::RoundEnd);
        let ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();

        // 500 + 4 * 200 = 1300 permille of 1000 ATK = 1300 Genesis DMG
        assert_eq!(ops.len(), 4);
        assert!(matches!(
            &ops[0].op,
            RuleOp::BuffFeatureMarker(marker)
                if marker.target_uid == -1
                    && marker.effect_type == EffectType::None as i32
                    && marker.effect_num == 31160100
                    && marker.buff_act_id == 948
        ));
        assert!(matches!(
            &ops[1].op,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(dmg)))
                if dmg.amount == 1_300 && dmg.hurt.buff_act_id == 948
        ));
        assert!(matches!(
            &ops[2].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(consume)))
                if consume.target_uid == -1
                    && consume.selector == BuffSelector::Uid(1299)
                    && consume.amount == 1
        ));
        assert!(matches!(
            &ops[3].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.target_uid == 1 && grant.buff_id == 31160099 && grant.amount == Some(1)
        ));
    }

    #[test]
    fn round_end_with_pro_boosts_rate_emits_marker_adds_cards_and_removes_buff() {
        crate::test_support::init_config();
        let fight = fight_with(true);
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let subscriber = hurt_subscriber(2);
        let event = BattleEvent::Kind(EventKind::RoundEnd);
        let ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();

        // 500 + 2 * (200 + 500) = 1900 permille of 1000 ATK = 1900 Genesis DMG
        assert_eq!(ops.len(), 1 + 1 + 1 + 4 + 1);
        assert!(matches!(
            &ops[0].op,
            RuleOp::BuffFeatureMarker(marker)
                if marker.target_uid == -1
                    && marker.effect_type == EffectType::None as i32
                    && marker.effect_num == 31160100
                    && marker.buff_act_id == 948
        ));
        assert!(matches!(
            &ops[1].op,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(dmg)))
                if dmg.amount == 1_900 && dmg.hurt.buff_act_id == 948
        ));
        assert!(matches!(
            &ops[2].op,
            RuleOp::EffectMarker(marker)
                if marker.target_uid == -1
                    && marker.effect_type == COLD_SATURDAY_HURT_EFFECT_TYPE
                    && marker.effect_num == 2
                    && marker.buff_act_id == Some(948)
                    && marker.reserve_str.as_deref() == Some("1")
        ));
        assert!(matches!(
            &ops[3].op,
            RuleOp::Command(BattleCommand::Card(CardCommand::AddSkill3(add)))
                if add.target_uid == 1 && add.skill_id == 31160101 && add.hero_id == 3116
        ));
        assert!(matches!(
            &ops[4].op,
            RuleOp::Command(BattleCommand::Card(CardCommand::ComposeAdjacent { .. }))
        ));
        assert_eq!(
            ops[7].scope,
            crate::engine::skill::buff_act::BuffActFrameScope::ParentFrame
        );
        assert!(matches!(
            &ops[7].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(rem)))
                if rem.target_uid == -1 && rem.selector == BuffRemoveSelector::Uid(1299)
        ));
    }

    #[test]
    fn holder_death_transfers_remaining_stacks_to_highest_attack_ally() {
        crate::test_support::init_config();
        let fight = fight_with(false);
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let subscriber = hurt_subscriber(4);
        let event = BattleEvent::EntityDied(EntityDiedEvent {
            source_uid: 1,
            target_uid: -1,
        });
        let ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();

        assert_eq!(ops.len(), 1);
        assert!(matches!(
            &ops[0].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.source_uid == 1
                    && grant.target_uid == -3
                    && grant.buff_id == 31160100
                    && grant.amount == Some(4)
        ));
    }

    #[test]
    fn holder_death_with_pro_converts_stacks_to_hiss_cards() {
        crate::test_support::init_config();
        let fight = fight_with(true);
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let subscriber = hurt_subscriber(4);
        let event = BattleEvent::EntityDied(EntityDiedEvent {
            source_uid: 1,
            target_uid: -1,
        });
        let ops = scoped_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: Some(&event),
            paid_assist_grants: &[],
        })
        .unwrap();

        assert_eq!(ops.len(), 10);
        assert!(ops.iter().all(|op| {
            op.timing == Some(crate::engine::event::subscription::ReactionTiming::AfterSettlement)
        }));
        assert!(matches!(
            &ops[0].op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(rem)))
                if rem.target_uid == -1 && rem.selector == BuffRemoveSelector::Uid(1299)
        ));
        assert!(matches!(
            &ops[1].op,
            RuleOp::EffectMarker(marker)
                if marker.target_uid == -1
                    && marker.effect_type == COLD_SATURDAY_HURT_EFFECT_TYPE
                    && marker.effect_num == 4
                    && marker.buff_act_id == Some(948)
                    && marker.reserve_str.as_deref() == Some("1")
        ));
        assert!(matches!(
            &ops[2].op,
            RuleOp::Command(BattleCommand::Card(CardCommand::AddSkill3(add)))
                if add.target_uid == 1 && add.skill_id == 31160101 && add.hero_id == 3116
        ));
        assert!(matches!(
            &ops[3].op,
            RuleOp::Command(BattleCommand::Card(CardCommand::ComposeAdjacent { .. }))
        ));
    }
}
