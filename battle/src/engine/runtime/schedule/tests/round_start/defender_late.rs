use super::*;
use crate::engine::manager::conduit::ConduitChange;

#[test]
fn defender_actor_late_setup_runs_after_power_clear_in_version_seven() {
    init_config();
    for version in [6, 7] {
        let fight = Fight {
            version: Some(version),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![2120, 40],
                    ..Default::default()
                }],
                device_area: Some(Default::default()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut hp_gate = SkillEffectSlot::new(
            ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
            TargetRequest::self_only(),
        );
        let raw_args = vec!["500".to_owned()];
        hp_gate.conditions = vec![ParsedCondition {
            opcode: 2104,
            type_name: "LifeMore".to_owned(),
            kind: crate::engine::skill::condition::registry::parse(2104, "LifeMore", &raw_args)
                .unwrap(),
            raw_args,
        }];
        hp_gate.compiled_route = ConditionRoute::compile(&hp_gate.conditions, Default::default());
        catalog.insert(ParsedSkillEffect {
            skill_id: 40,
            slots: vec![hp_gate],
        });
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let result = run_before_ai_round_start(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext {
                    current_round: 2,
                    ..Default::default()
                },
            ),
            2,
            &[],
            Some(2),
        )
        .unwrap();
        let sequence: Vec<_> = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Buff(changes)
                    if changes
                        .change
                        .added
                        .iter()
                        .any(|added| added.buff.buff_id == Some(21201)) =>
                {
                    Some("Aura of Exuberance")
                }
                RuleOutcome::ExPoint(_) => Some("HP gate"),
                RuleOutcome::Conduit(ConduitChange::PowersReset { team: 2 }) => Some("power clear"),
                _ => None,
            })
            .collect();
        if version == 7 {
            assert_eq!(sequence, ["HP gate", "power clear", "Aura of Exuberance"]);
            assert!(matches!(
                result.frames.last().unwrap().owner,
                FrameOwner::SetupSide(SetupSide::Defender)
            ));
        } else {
            assert_eq!(sequence, ["Aura of Exuberance", "HP gate", "power clear"]);
        }
        assert!(managers.buff.has_buff_id(-1, 21201));
        assert_eq!(managers.ex_point.get(-1), 1);
    }
}
