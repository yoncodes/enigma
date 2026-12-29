use crate::engine::{
    mechanic::assist_boss_change::AssistBossChangeCommand,
    skill::{
        behavior::{
            BehaviorOpContext,
            classify::BehaviorKind,
            registry::{ASSIST_BOSS_CHANGE_SELF_KEY, BehaviorHandler},
        },
        effect::ParsedBehavior,
        rule::{
            CommandOrigin, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.spec.kind == BehaviorKind::AssistBossChangeSelf
            && matches!(
                behavior.args.as_slice(),
                [form, keep_buffs] if *form > 0 && *keep_buffs == 1
            )
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::AssistBossChange(
                AssistBossChangeCommand {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: ASSIST_BOSS_CHANGE_SELF_KEY,
                    },
                    target_uid: context.target_uid,
                    form: behavior.args[0],
                    config_effect: behavior.spec.key.opcode,
                },
            ))]
        })
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{
        AssistBossInfo, AssistBossSkillInfo, BuffInfo, Fight, FightEntityInfo, FightTeam,
        PowerInfo, effect_type_enum::EffectType,
    };

    use super::*;
    use crate::engine::{
        event::payload::{BattleEvent, TransformEntry},
        manager::BattleManagers,
        packet::timeline::project_test,
        runtime::{determinism::RoundDeterminism, drain, record::FrameOwner},
        skill::{
            action::SkillModifiers,
            behavior::registry,
            effect::SkillEffectCatalog,
            target::{TargetContext, TargetPool},
        },
    };

    fn operatic_reflection_fight(form_id: i32) -> Fight {
        Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                assist_boss: Some(FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(3),
                    skin: Some(6304062),
                    entity_type: Some(5),
                    team_type: Some(1),
                    current_hp: Some(999_999),
                    passive_skill: vec![
                        12310014, 12310015, 33011000, 12310016, 12310017, 123900303, 123900503,
                    ],
                    buffs: vec![
                        BuffInfo {
                            uid: Some(1058),
                            buff_id: Some(1239005031),
                            from_uid: Some(-2),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(1064),
                            buff_id: Some(12300030),
                            from_uid: Some(-2),
                            ..Default::default()
                        },
                    ],
                    power_infos: vec![PowerInfo {
                        power_id: Some(4),
                        num: Some(79),
                        max: Some(200),
                    }],
                    ..Default::default()
                }),
                assist_boss_info: Some(AssistBossInfo {
                    skills: vec![
                        AssistBossSkillInfo {
                            skill_id: Some(12310011),
                            need_power: Some(25),
                            power_low: Some(25),
                            power_high: Some(49),
                        },
                        AssistBossSkillInfo {
                            skill_id: Some(12310013),
                            need_power: Some(100),
                            power_low: Some(100),
                            power_high: Some(999),
                        },
                        AssistBossSkillInfo {
                            skill_id: Some(12310012),
                            need_power: Some(50),
                            power_low: Some(50),
                            power_high: Some(99),
                        },
                    ],
                    curr_cd: Some(2),
                    cd_cfg: Some(3),
                    form_id: Some(form_id),
                    round_use_limit: Some(20),
                    exceed_use_free: Some(0),
                    r#type: Some(0),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn validates_exact_assist_boss_change_self_arguments() {
        let valid = ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![1, 1]);
        let definition = registry::find(&valid).expect("registered 60122 AssistBossChangeSelf");
        assert!(definition.supports.is_some_and(|supports| supports(&valid)));

        let form_two = ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![2, 1]);
        assert!(
            definition
                .supports
                .is_some_and(|supports| supports(&form_two))
        );

        for invalid in [
            ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![0, 1]),
            ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![1, 0]),
            ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![1]),
            ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![1, 1, 0]),
        ] {
            assert!(
                definition
                    .supports
                    .is_some_and(|supports| !supports(&invalid)),
                "expected {invalid:?} to be rejected"
            );
        }
    }

    #[test]
    fn evolves_operatic_reflection_emits_wire_effects_and_runs_transformed_enter_passives() {
        crate::test_support::init_config();
        let mut fight = operatic_reflection_fight(0);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();

        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: -2,
                source_team: 1,
                target_uid: -2,
                active_skill_id: 12310015,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![1, 1]),
        )
        .expect("emits AssistBossChange op");

        let drained = drain::run_command_group_as(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            FrameOwner::Skill {
                source_uid: -2,
                skill_id: 12310015,
                card_index: 0,
                target_uid: Some(-2),
            },
            ops,
        )
        .expect("drains assist boss evolution");

        assert!(drained.events.contains(&BattleEvent::EntityTransformed {
            target_uid: -2,
            entry: TransformEntry::Sibling,
        }));

        let steps = project_test(&drained.frames).expect("projects assist boss evolution");
        let root_effects = &steps[0].act_effect;
        assert_eq!(
            root_effects[0].effect_type,
            Some(EffectType::Assistbosschange as i32)
        );
        assert_eq!(root_effects[0].config_effect, Some(60122));
        assert_eq!(root_effects[0].effect_num, Some(1));
        let changed_entity = root_effects[0]
            .entity
            .as_ref()
            .expect("includes updated assist boss entity");
        assert_eq!(changed_entity.skin, Some(6304072));
        assert_eq!(
            changed_entity.passive_skill,
            vec![
                12310024, 12310025, 12310026, 12310027, 123900303, 1239005031,
            ]
        );
        assert_eq!(changed_entity.power_infos[0].max, Some(200));

        assert_eq!(
            root_effects[1].effect_type,
            Some(EffectType::Assistbossskillchange as i32)
        );
        assert_eq!(root_effects[1].config_effect, Some(60122));
        let info = root_effects[1]
            .assist_boss_info
            .as_ref()
            .expect("includes updated assist_boss_info");
        assert_eq!(info.form_id, Some(1));
        assert_eq!(info.cd_cfg, Some(4));
        assert_eq!(info.curr_cd, Some(2));
        assert_eq!(
            info.skills
                .iter()
                .filter_map(|skill| skill.skill_id)
                .collect::<Vec<_>>(),
            vec![12310023, 12310022, 12310021]
        );

        // Transformed EnterFight passives (19002 on 12310025 and 5 on 123900303 / 1239005031)
        // ran as sibling frames in passive-skill order.
        let sibling_skill_ids = steps
            .iter()
            .skip(1)
            .filter_map(|step| step.act_id)
            .collect::<Vec<_>>();
        assert!(sibling_skill_ids.contains(&12310025));
        assert!(sibling_skill_ids.contains(&123900303));
        assert!(sibling_skill_ids.contains(&1239005031));
        assert!(managers.buff.has_buff_id(-2, 123100251));
        assert!(managers.buff.has_buff_id(-3, 1231002511));

        managers.sync_entities(&mut fight);
        let synced = fight
            .attacker
            .as_ref()
            .and_then(|team| team.assist_boss_info.as_ref())
            .expect("synced assist_boss_info");
        assert_eq!(synced.form_id, Some(1));
        assert_eq!(synced.cd_cfg, Some(4));
        assert!(
            synced
                .skills
                .iter()
                .any(|skill| skill.skill_id == Some(12310028))
        );
    }

    #[test]
    fn already_evolved_form_is_a_no_op() {
        crate::test_support::init_config();
        let fight = operatic_reflection_fight(1);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();

        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: -2,
                source_team: 1,
                target_uid: -2,
                active_skill_id: 12310015,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &ParsedBehavior::new(60122, "AssistBossChangeSelf", vec![1, 1]),
        )
        .expect("emits AssistBossChange op");

        let drained = drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            ops,
        )
        .expect("no-op when already in target form");
        assert!(drained.events.is_empty());
        assert!(project_test(&drained.frames).expect("projects").is_empty());
    }
}
