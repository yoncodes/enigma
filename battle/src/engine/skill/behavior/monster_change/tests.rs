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

#[test]
fn monster_change_preserves_configured_model_and_parameters() {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(40006, "MonsterChange"),
        vec![251407, 1000, 1],
        vec!["251407".into(), "1000".into(), "1".into()],
    );

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: -7,
            source_team: 2,
            target_uid: -7,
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
        [RuleOp::Command(BattleCommand::MonsterChange(
            MonsterChangeCommand {
                cleanup: TransformCleanup::OnStateReset,
                entity: EntityCommand {
                    source_uid: -7,
                    target_uid: -7,
                    operation: EntityOperation::Transform {
                        model_id: 251407,
                        parameters: [1000, 1],
                    },
                    ..
                },
            }
        ))]
    ));
}

#[test]
fn clear_self_card_route_accepts_only_witnessed_argument_forms() {
    for (args, supported, unsupported) in [
        (vec![900035102, 0, 0], true, false),
        (vec![900025201, 1000, 0], true, false),
        (vec![900025201, 200, 0], true, false),
        (vec![900025201, 1000, 1], true, false),
        (vec![900025201, -1, 0], false, false),
        (vec![900025201, 1001, 1], false, false),
        (vec![900025201, 200, 2], false, false),
        (vec![117372022, 1000, 1, 0, 500], false, true),
        (vec![117372023, 1000, 1, 0, 0], false, true),
        (vec![117372022, 1000, 1, -1, 500], false, false),
        (vec![117372022, 1000, 1, 1001, 500], false, false),
        (vec![117372022, 1000, 1, 0, -1], false, false),
        (vec![117372022, 1000, 1, 0, 1001], false, false),
        (vec![0, 1000, 0], false, false),
    ] {
        let behavior = ParsedBehavior::new(40008, "MonsterChangeClearSelfCard", args);
        assert_eq!(super::super::is_supported(&behavior), supported);
        assert_eq!(Handler::unsupported_args(&behavior), unsupported);
        if supported {
            let managers = BattleManagers::default();
            let pool = TargetPool::default();
            let ops = super::super::rule_ops(
                BehaviorOpContext {
                    source_uid: -7,
                    source_team: 2,
                    target_uid: -7,
                    active_skill_id: 0,
                    transfer_count: 1,
                    event: None,
                    managers: &managers,
                    pool: &pool,
                    determinism: &mut RoundDeterminism::default(),
                    modifiers: &mut SkillModifiers::default(),
                    target: &mut TargetContext::default(),
                },
                &behavior,
            )
            .unwrap();
            assert!(matches!(
                ops.as_slice(),
                [RuleOp::Command(BattleCommand::MonsterChange(
                    MonsterChangeCommand {
                        cleanup: TransformCleanup::ClearSelfCards,
                        ..
                    }
                ))]
            ));
        }
    }
}

#[test]
fn clear_self_card_route_preserves_all_three_parameters_from_the_frozen_effects() {
    let db = crate::test_support::game_data();
    let mut checked = 0;
    let mut unavailable = 0;
    let mut extended = 0;
    let mut rejected = Vec::new();
    for row in db.skill_effect.iter() {
        let fields = serde_json::to_value(row).unwrap();
        for slot in 1..=20 {
            let Some(raw) = fields[format!("behavior{slot}")]
                .as_str()
                .and_then(|s| s.strip_prefix("40008#"))
            else {
                continue;
            };
            let args = raw
                .split('#')
                .map(|s| s.parse::<i32>().unwrap())
                .collect::<Vec<_>>();
            if args.len() == 5 {
                extended += 1;
                continue;
            }
            let [model, rate, reset] = args[..] else {
                panic!("unexpected shape {raw}")
            };
            if db.monster.get(model).is_none() {
                unavailable += 1;
                continue;
            }
            checked += 1;
            let behavior = ParsedBehavior::from_spec(
                BehaviorSpec::new(40008, "MonsterChangeClearSelfCard"),
                args,
                raw.split('#').map(str::to_owned).collect(),
            );
            if !super::super::is_supported(&behavior) {
                rejected.push((row.id, slot));
                continue;
            }
            assert_eq!(
                transform_parameters(&behavior),
                Some((model, [rate, reset]))
            );
            assert_eq!(Handler::references(&behavior).models, [model]);
        }
    }
    assert_eq!((checked, unavailable, extended), (124, 4, 2));
    assert!(
        rejected.is_empty(),
        "{} rejected: {rejected:?}",
        rejected.len()
    );
}

#[test]
fn monster_change_classifies_unwitnessed_arities_as_unsupported_not_malformed() {
    for (args, raw_args, supported, unsupported) in [
        (
            vec![119381111, 1000, 1],
            vec!["119381111", "1000", "1"],
            true,
            false,
        ),
        (
            vec![119381111, 1000, 1],
            vec!["119381111", "1000", "1", ""],
            true,
            false,
        ),
        (
            vec![104341111, 1000],
            vec!["104341111", "1000"],
            false,
            true,
        ),
        (
            vec![117371020, 1000, 1, 1000],
            vec!["117371020", "1000", "1", "1000"],
            true,
            false,
        ),
        (
            vec![117371020, 1000, 1, 500],
            vec!["117371020", "1000", "1", "500"],
            false,
            true,
        ),
        (
            vec![117372012, 1000, 1, 0, 500],
            vec!["117372012", "1000", "1", "0", "500"],
            false,
            true,
        ),
        (vec![104341111, -1], vec!["104341111", "-1"], false, false),
        (
            vec![104341111, 1001],
            vec!["104341111", "1001"],
            false,
            false,
        ),
        (
            vec![0, 1000, 1, 1000],
            vec!["0", "1000", "1", "1000"],
            false,
            false,
        ),
        (
            vec![117371020, 1000, 2, 1000],
            vec!["117371020", "1000", "2", "1000"],
            false,
            false,
        ),
        (
            vec![117371020, 1000, 1, -1],
            vec!["117371020", "1000", "1", "-1"],
            false,
            false,
        ),
        (
            vec![117371020, 1000, 1, 1001],
            vec!["117371020", "1000", "1", "1001"],
            false,
            false,
        ),
        (
            vec![117372012, 1000, 1, -1, 500],
            vec!["117372012", "1000", "1", "-1", "500"],
            false,
            false,
        ),
        (
            vec![117372012, 1000, 1, 1001, 500],
            vec!["117372012", "1000", "1", "1001", "500"],
            false,
            false,
        ),
        (
            vec![117372012, 1000, 1, 0, -1],
            vec!["117372012", "1000", "1", "0", "-1"],
            false,
            false,
        ),
        (
            vec![117372012, 1000, 1, 0, 1001],
            vec!["117372012", "1000", "1", "0", "1001"],
            false,
            false,
        ),
        (
            vec![117371020, 1000, 1, 1000],
            vec!["117371020", "1000", "1", "1000", ""],
            false,
            false,
        ),
        (
            vec![117371020, 1000, 1],
            vec!["117371020", "1000", "1", "bad"],
            false,
            false,
        ),
    ] {
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(40006, "MonsterChange"),
            args,
            raw_args.into_iter().map(str::to_owned).collect(),
        );
        assert_eq!(
            super::super::is_supported(&behavior),
            supported,
            "{behavior:?}"
        );
        assert_eq!(
            Handler::unsupported_args(&behavior),
            unsupported,
            "{behavior:?}"
        );
    }
}

#[test]
fn monster_change_four_arg_full_reset_emits_transform_command() {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(40006, "MonsterChange"),
        vec![117371020, 1000, 1, 1000],
        vec!["117371020".into(), "1000".into(), "1".into(), "1000".into()],
    );

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: -5,
            source_team: 2,
            target_uid: -5,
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
        [RuleOp::Command(BattleCommand::MonsterChange(
            MonsterChangeCommand {
                cleanup: TransformCleanup::OnStateReset,
                entity: EntityCommand {
                    source_uid: -5,
                    target_uid: -5,
                    operation: EntityOperation::Transform {
                        model_id: 117371020,
                        parameters: [1000, 1],
                    },
                    ..
                },
            }
        ))]
    ));
}
