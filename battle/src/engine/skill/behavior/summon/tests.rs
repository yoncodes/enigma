use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;

#[test]
fn add_summoned_requires_a_complete_positive_definition() {
    assert!(supports_add_summoned(&ParsedBehavior::new(
        40009,
        "AddSummoned",
        vec![150011, 1, 1],
    )));
    for args in [vec![150011, 1], vec![0, 1, 1], vec![150011, 0, 1]] {
        assert!(!supports_add_summoned(&ParsedBehavior::new(
            40009,
            "AddSummoned",
            args,
        )));
    }
}

#[test]
fn change_summoned_level_requires_a_positive_id_and_level() {
    assert!(supports_change_summoned_level(&ParsedBehavior::new(
        40010,
        "ChangeSummonedLevel",
        vec![150011, 4],
    )));
    for args in [
        vec![150011],
        vec![0, 4],
        vec![150011, 0],
        vec![150011, 2],
        vec![150011, 5],
    ] {
        assert!(!supports_change_summoned_level(&ParsedBehavior::new(
            40010,
            "ChangeSummonedLevel",
            args,
        )));
    }
    for raw_args in [
        vec!["150011".into(), "bad".into()],
        vec!["150011".into(), "4".into(), "extra".into()],
    ] {
        assert!(!supports_change_summoned_level(&ParsedBehavior::from_spec(
            BehaviorSpec::new(40010, "ChangeSummonedLevel"),
            vec![150011, 4],
            raw_args,
        )));
    }
}

#[test]
fn change_summoned_level_emits_the_configured_absolute_level() {
    let behavior = ParsedBehavior::new(40010, "ChangeSummonedLevel", vec![150011, 4]);

    assert!(matches!(
        rule_op(7, 7, &behavior),
        Some(RuleOp::Command(BattleCommand::Summon(SummonCommand {
            owner_uid: 7,
            summoned_id: 150011,
            operation: SummonOperation::ChangeLevel { level: 4 },
            ..
        })))
    ));
}

#[test]
fn add_summoned_level_requires_the_observed_single_growth() {
    assert!(supports_add_summoned_level(&ParsedBehavior::new(
        40011,
        "AddSummonedLevel",
        vec![150011, 1],
    )));
    for args in [vec![150011], vec![0, 1], vec![150011, 0], vec![150011, 2]] {
        assert!(!supports_add_summoned_level(&ParsedBehavior::new(
            40011,
            "AddSummonedLevel",
            args,
        )));
    }
    for raw_args in [
        vec!["150011".into(), "bad".into()],
        vec!["150011".into(), "1".into(), "extra".into()],
    ] {
        assert!(!supports_add_summoned_level(&ParsedBehavior::from_spec(
            BehaviorSpec::new(40011, "AddSummonedLevel"),
            vec![150011, 1],
            raw_args,
        )));
    }
}

#[test]
fn add_summoned_level_emits_one_configured_growth() {
    let behavior = ParsedBehavior::new(40011, "AddSummonedLevel", vec![150011, 1]);

    assert!(matches!(
        rule_op(7, 7, &behavior),
        Some(RuleOp::Command(BattleCommand::Summon(SummonCommand {
            owner_uid: 7,
            summoned_id: 150011,
            operation: SummonOperation::AddLevel { delta: 1 },
            ..
        })))
    ));
}

#[test]
fn remove_summoned_requires_the_observed_level_and_count() {
    for count in [1, 2] {
        assert!(supports_remove_summoned(&ParsedBehavior::new(
            40012,
            "RemoveSummoned",
            vec![150011, 4, count],
        )));
    }
    for args in [
        vec![150011, 4],
        vec![0, 4, 1],
        vec![150011, 3, 1],
        vec![150011, 4, 0],
        vec![150011, 4, 3],
    ] {
        assert!(!supports_remove_summoned(&ParsedBehavior::new(
            40012,
            "RemoveSummoned",
            args,
        )));
    }
    for raw_args in [
        vec!["150011".into(), "4".into(), "bad".into()],
        vec!["150011".into(), "4".into(), "1".into(), "extra".into()],
    ] {
        assert!(!supports_remove_summoned(&ParsedBehavior::from_spec(
            BehaviorSpec::new(40012, "RemoveSummoned"),
            vec![150011, 4, 1],
            raw_args,
        )));
    }
}

#[test]
fn remove_summoned_emits_the_configured_level_and_count() {
    let behavior = ParsedBehavior::new(40012, "RemoveSummoned", vec![150011, 4, 2]);

    assert!(matches!(
        rule_op(7, 7, &behavior),
        Some(RuleOp::Command(BattleCommand::Summon(SummonCommand {
            owner_uid: 7,
            summoned_id: 150011,
            operation: SummonOperation::Remove { level: 4, count: 2 },
            ..
        })))
    ));
}
use crate::engine::{
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillModifiers,
        behavior::{classify::BehaviorSpec, registry},
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn positioned_summon_is_registry_ready() {
    let behavior = ParsedBehavior::new(60008, "Summon", vec![150402, 2]);
    let definition = registry::find(&behavior).unwrap();

    assert!(
        definition
            .supports
            .is_some_and(|supports| supports(&behavior))
    );
}

#[test]
fn summon_sp2_emits_entity_state_command_from_configured_model() {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60056, "SummonSp2"),
        vec![151416],
        vec!["151416".into()],
    );

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: -2,
            source_team: 2,
            target_uid: -2,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Entity(EntityCommand {
            source_uid: -2,
            target_uid: -2,
            operation: EntityOperation::SummonSpecial { model_id: 151416 },
            ..
        }))]
    ));
}

#[test]
fn summon_uses_the_configured_or_first_open_combat_position() {
    let fight = Fight {
        battle_id: Some(1407),
        defender: Some(FightTeam {
            entitys: (1..=3)
                .map(|position| FightEntityInfo {
                    uid: Some(-i64::from(position)),
                    team_type: Some(2),
                    position: Some(position),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    for (args, raw_args, expected_position) in [
        (vec![30111003], vec!["30111003".into()], 4),
        (vec![30111003, 4], vec!["30111003".into(), "4".into()], 4),
    ] {
        let behavior =
            ParsedBehavior::from_spec(BehaviorSpec::new(60008, "Summon"), args, raw_args);
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 2,
                target_uid: -1,
                active_skill_id: 530002744,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();

        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Entity(EntityCommand {
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::SummonCombatant {
                    model_id: 30111003,
                    position,
                },
                ..
            }))] if *position == expected_position
        ));
    }
}

#[test]
fn summon_is_a_valid_noop_at_the_configured_combat_capacity() {
    crate::test_support::init_config();
    let fight = Fight {
        battle_id: Some(116330001),
        defender: Some(FightTeam {
            entitys: (1..=3)
                .map(|position| FightEntityInfo {
                    uid: Some(-i64::from(position)),
                    team_type: Some(2),
                    position: Some(position),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    for args in [vec![900110102], vec![900110102, 4]] {
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(60008, "Summon"),
            args.clone(),
            args.into_iter().map(|value| value.to_string()).collect(),
        );
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 2,
                target_uid: -1,
                active_skill_id: 23390171,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();

        assert!(ops.is_empty());
    }
}

#[test]
fn add_summoned_reserves_child_buff_uids_only_outside_v7_shared_lane() {
    let behavior = ParsedBehavior::new(40009, "AddSummoned", vec![15001, 1, 1]);
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let v6_managers = BattleManagers::seeded(&Fight {
        version: Some(6),
        ..Default::default()
    });
    let v6_ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: -5,
            source_team: 2,
            target_uid: -5,
            active_skill_id: 6302111,
            transfer_count: 1,
            event: None,
            managers: &v6_managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    assert!(matches!(
        v6_ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Summon(_)),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::ReserveChildUids(
                BuffChildUidReservation {
                    target_uid: -5,
                    count: 1,
                    ..
                }
            )))
        ]
    ));

    let v7_managers = BattleManagers::seeded(&Fight {
        version: Some(7),
        ..Default::default()
    });
    let v7_ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: -5,
            source_team: 2,
            target_uid: -5,
            active_skill_id: 6302111,
            transfer_count: 1,
            event: None,
            managers: &v7_managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    assert!(matches!(
        v7_ops.as_slice(),
        [RuleOp::Command(BattleCommand::Summon(_))]
    ));
}
