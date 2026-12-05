use super::*;

#[test]
fn conduit_relic_draws_only_for_incantations() {
    use crate::engine::runtime::determinism::ConditionRandomChoice;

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

        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 103377012,
        }
        .into();
        invocation.phase = Some(SkillPhase::Immediate);
        invocation.condition_key = Some(DefinitionKey::new(502203, "ActiveUseSkill"));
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

        let ops = emit_all_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            &SkillOpTrigger::Event(BattleEvent::SkillAction(event)),
        )
        .unwrap();
        assert_eq!(
            ops.iter().any(|op| matches!(
                op,
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                    if grant.buff_id == 90011 && grant.target_uid == 10
            )),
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
