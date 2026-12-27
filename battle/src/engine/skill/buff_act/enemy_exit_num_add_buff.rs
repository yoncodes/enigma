use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
    },
    skill::{
        buff_act::registry::ParsedBuffAct,
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [buff_id] if *buff_id > 0)
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    if !supports(&feature.args) {
        return RuleReferences::default();
    }
    RuleReferences {
        buffs: vec![feature.args[0]],
        ..RuleReferences::default()
    }
}

pub fn rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let [buff_id] = subscriber.args.as_slice() else {
        return None;
    };
    if !supports(&subscriber.args) {
        return None;
    }
    if event.kind() != EventKind::RoundStart {
        return Some(Vec::new());
    }
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let team_of = |uid| {
        managers
            .entity
            .team_type(uid)
            .or_else(|| pool.team_type(uid))
    };
    let Some(owner_team) = team_of(subscriber.owner_uid) else {
        return Some(Vec::new());
    };
    let opposing_exits = managers
        .hp
        .previous_round_deaths()
        .iter()
        .filter(|&&uid| matches!(team_of(uid), Some(team) if team != owner_team))
        .count();
    let layers = i32::try_from(opposing_exits).ok()?;
    if layers <= 0 {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    let current_pool = pool.runtime_view(managers);
    let ops = current_pool
        .enemies(subscriber.owner_uid, true)
        .iter()
        .filter(|enemy| managers.hp.current(enemy.uid) > 0)
        .map(|enemy| {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: subscriber.owner_uid,
                target_uid: enemy.uid,
                buff_id: *buff_id,
                amount: Some(layers),
                occurrences: 1,
                child_uid_reservations: 0,
            })))
        })
        .collect();
    Some(ops)
}

#[cfg(test)]
mod tests {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent, subscription::SubscriptionKey},
        manager::{
            BattleManagers,
            buff::{BuffCommand, BuffGrant},
            hp::{HpCommand, HpHeal, HpHealKind, HpKill},
        },
        skill::{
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
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(-2),
                        model_id: Some(802510101),
                        team_type: Some(2),
                        current_hp: Some(100),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-3),
                        model_id: Some(802510102),
                        team_type: Some(2),
                        current_hp: Some(100),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-4),
                        model_id: Some(802510103),
                        team_type: Some(2),
                        current_hp: Some(100),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-5),
                        model_id: Some(802510103),
                        team_type: Some(2),
                        current_hp: Some(100),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn subscriber() -> BuffActSubscriber {
        BuffActSubscriber {
            key: SubscriptionKey::new(
                EventKind::RoundStart,
                DefinitionKey::new(1107, "EnemyExitNumAddBuff"),
            ),
            owner_uid: 10,
            owner_alive: true,
            source_uid: 10,
            team_type: 1,
            buff_uid: 1020,
            buff_id: 31420007,
            amount: 1,
            act_type: "EnemyExitNumAddBuff".to_owned(),
            args: vec![31420002],
            effect_time: 102,
            effect_condition: 0,
            raw: "1107#31420002".to_owned(),
        }
    }

    #[test]
    fn round_start_grants_opposing_previous_round_death_count_stacks_to_living_enemies() {
        crate::test_support::init_config();
        let fight = test_fight();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let kill_origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(0, "TestKill"),
        };

        for target_uid in [-2, -3, -4] {
            managers
                .execute_hp(HpCommand::Kill(HpKill {
                    origin: kill_origin,
                    source_uid: 10,
                    target_uid,
                    config_effect: 1,
                }))
                .unwrap();
        }
        // Prior to round transition, previous_round_deaths is still empty.
        assert!(
            rule_ops(
                &managers,
                &pool,
                &subscriber(),
                &BattleEvent::Kind(EventKind::RoundStart),
            )
            .unwrap()
            .is_empty()
        );

        managers.begin_reaction_round();

        let ops = rule_ops(
            &managers,
            &pool,
            &subscriber(),
            &BattleEvent::Kind(EventKind::RoundStart),
        )
        .unwrap();
        assert_eq!(ops.len(), 1);
        assert!(matches!(
            &ops[0],
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: -5,
                buff_id: 31420002,
                amount: Some(3),
                occurrences: 1,
                ..
            })))
        ));

        // Next round with no deaths emits nothing.
        managers.begin_reaction_round();
        assert!(
            rule_ops(
                &managers,
                &pool,
                &subscriber(),
                &BattleEvent::Kind(EventKind::RoundStart),
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn revived_enemy_does_not_count_as_round_exit() {
        crate::test_support::init_config();
        let fight = test_fight();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(0, "Test"),
        };

        managers
            .execute_hp(HpCommand::Kill(HpKill {
                origin,
                source_uid: 10,
                target_uid: -2,
                config_effect: 1,
            }))
            .unwrap();
        managers
            .execute_hp(HpCommand::Heal(HpHeal {
                origin,
                source_uid: -2,
                target_uid: -2,
                amount: 50,
                config_effect: 0,
                kind: HpHealKind::Revive,
            }))
            .unwrap();
        // Activation-frame revives heal from 0 HP using HpHealKind::Normal.
        managers
            .execute_hp(HpCommand::Kill(HpKill {
                origin,
                source_uid: 10,
                target_uid: -3,
                config_effect: 1,
            }))
            .unwrap();
        managers
            .execute_hp(HpCommand::Heal(HpHeal {
                origin,
                source_uid: -3,
                target_uid: -3,
                amount: 50,
                config_effect: 0,
                kind: HpHealKind::Normal,
            }))
            .unwrap();
        managers.begin_reaction_round();

        assert!(
            rule_ops(
                &managers,
                &pool,
                &subscriber(),
                &BattleEvent::Kind(EventKind::RoundStart),
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn allied_and_dynamically_registered_ally_deaths_do_not_count_as_opposing_exits() {
        crate::test_support::init_config();
        let fight = test_fight();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(0, "Test"),
        };

        // Dynamically register an allied summon not present in the original TargetPool.
        let summon = FightEntityInfo {
            uid: Some(99),
            model_id: Some(3142),
            team_type: Some(1),
            current_hp: Some(100),
            ..Default::default()
        };
        managers.entity.register(catalog, &summon);
        managers.hp.register(&summon);

        managers
            .execute_hp(HpCommand::Kill(HpKill {
                origin,
                source_uid: -2,
                target_uid: 99,
                config_effect: 1,
            }))
            .unwrap();
        managers.begin_reaction_round();

        assert!(
            rule_ops(
                &managers,
                &pool,
                &subscriber(),
                &BattleEvent::Kind(EventKind::RoundStart),
            )
            .unwrap()
            .is_empty()
        );
    }
}
