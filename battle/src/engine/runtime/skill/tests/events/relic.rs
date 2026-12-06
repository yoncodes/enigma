use crate::engine::{
    runtime::determinism::{ConditionRandomChoice, ConduitConditionRoll},
    skill::action::SkillActionEvent,
};

use super::*;

fn relic_fixture() -> (BattleManagers, TargetPool, SkillEffectCatalog) {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        custom_data: vec![sonettobuf::CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
            data: Some(
                r#"{"career":4,"attrFinalVal":{"101":6,"102":16,"103":12,"104":4,"105":11}}"#
                    .to_owned(),
            ),
        }],
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                entity_type: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [103377012], []);
    assert!(catalog.issues(103377012).is_empty());
    (managers, pool, catalog)
}

#[test]
fn conduit_relic_draws_only_for_incantations() {
    let (managers, pool, catalog) = relic_fixture();

    for (mode, expected) in [
        (SkillExecutionMode::DeviceCard, false),
        (SkillExecutionMode::Active, true),
        (SkillExecutionMode::DirectBig, true),
        (SkillExecutionMode::Device, true),
    ] {
        let BattleEvent::SkillAction(mut event) = skill_action_event(0, 0) else {
            unreachable!();
        };
        event.phase = SkillPhase::Immediate;
        event.mode = mode;

        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_condition_random_choices(
            [0, 999]
                .map(|roll| ConditionRandomChoice {
                    skill_id: 103377012,
                    source_uid: 10,
                    opcode: 1022203,
                    roll,
                })
                .to_vec(),
        );

        assert_eq!(
            grants_lucky(&managers, &pool, &catalog, &mut determinism, event),
            expected,
            "{mode:?}"
        );
        assert_eq!(
            determinism.condition_random_roll(103377012, 10, 1022203),
            if expected { 999 } else { 0 },
            "{mode:?}"
        );
    }
}

#[test]
fn conduit_relic_replays_only_its_observed_cast() {
    let (managers, pool, catalog) = relic_fixture();
    let BattleEvent::SkillAction(mut event) = skill_action_event(0, 0) else {
        unreachable!();
    };
    event.phase = SkillPhase::Immediate;
    event.mode = SkillExecutionMode::Device;
    event.skill_id = 31490111;
    let mut natural = RoundDeterminism::default();
    natural.condition_random_roll(103377012, 10, 1022203);
    let mut replay = natural.clone();
    replay.replace_conduit_condition_rolls([ConduitConditionRoll {
        cast: SkillRequest {
            source_uid: 10,
            skill_id: event.skill_id,
        },
        target_uid: 10,
        reaction: ConditionRandomChoice {
            skill_id: 103377012,
            source_uid: 10,
            opcode: 1022203,
            roll: 0,
        },
    }]);

    for (target_uid, expected) in [(11, false), (10, true)] {
        event.target_uid = target_uid;
        assert!(!grants_lucky(
            &managers,
            &pool,
            &catalog,
            &mut natural,
            event.clone()
        ));
        assert_eq!(
            grants_lucky(&managers, &pool, &catalog, &mut replay, event.clone()),
            expected
        );
    }

    assert_eq!(
        replay.condition_random_roll(103377012, 10, 1022203),
        natural.condition_random_roll(103377012, 10, 1022203)
    );
}

fn grants_lucky(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    event: SkillActionEvent,
) -> bool {
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 103377012,
    }
    .into();
    invocation.phase = Some(SkillPhase::Immediate);
    invocation.condition_key = Some(DefinitionKey::new(502203, "ActiveUseSkill"));
    let ops = emit_all_ops(
        invocation,
        managers,
        pool,
        catalog,
        determinism,
        TargetContext::default(),
        &SkillOpTrigger::Event(BattleEvent::SkillAction(event)),
    )
    .unwrap();

    ops.iter().any(|op| {
        matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 90011 && grant.target_uid == 10
        )
    })
}
