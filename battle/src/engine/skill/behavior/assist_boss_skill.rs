use sonettobuf::AssistBossSkillInfo;

use crate::engine::{
    manager::assist_cooldown::AssistCooldownCommand,
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.spec.kind == BehaviorKind::AddAssistBossActiveSkill
            && matches!(
                behavior.args.as_slice(),
                [skill_id, need_power, power_low, power_high]
                    if *skill_id > 0
                        && *need_power >= 0
                        && *power_low >= 0
                        && *power_high >= *power_low
            )
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        let mut references = RuleReferences::default();
        if let Some(skill_id) = behavior.arg(0).filter(|&id| id > 0) {
            references.skills.push(skill_id);
        }
        references
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::supports(behavior).then(|| {
            vec![RuleOp::Command(BattleCommand::AssistCooldown(
                AssistCooldownCommand::AddActiveSkill {
                    target_uid: context.target_uid,
                    config_effect: behavior.spec.key.opcode,
                    skill: AssistBossSkillInfo {
                        skill_id: Some(behavior.args[0]),
                        need_power: Some(behavior.args[1]),
                        power_low: Some(behavior.args[2]),
                        power_high: Some(behavior.args[3]),
                    },
                },
            ))]
        })
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{
        AssistBossInfo, AssistBossSkillInfo, Fight, FightEntityInfo, FightTeam, PowerInfo,
        effect_type_enum::EffectType,
    };

    use super::*;
    use crate::engine::{
        manager::BattleManagers,
        packet::timeline::project_test,
        round::command::RoundCommand,
        runtime::{
            determinism::RoundDeterminism,
            drain::{self, BattleAccess},
            record::{FrameOwner, FrameTrigger},
            schedule::run_player_phase,
        },
        skill::{
            action::SkillModifiers,
            behavior::registry,
            effect::{ParsedSkillEffect, SkillEffectCatalog},
            target::{TargetContext, TargetPool},
        },
    };

    fn assist_boss_fight() -> Fight {
        Fight {
            attacker: Some(FightTeam {
                assist_boss: Some(FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(1231001),
                    team_type: Some(1),
                    power_infos: vec![PowerInfo {
                        power_id: Some(4),
                        num: Some(200),
                        max: Some(200),
                    }],
                    ..Default::default()
                }),
                assist_boss_info: Some(AssistBossInfo {
                    skills: vec![AssistBossSkillInfo {
                        skill_id: Some(12310011),
                        need_power: Some(25),
                        power_low: Some(25),
                        power_high: Some(49),
                    }],
                    curr_cd: Some(0),
                    cd_cfg: Some(3),
                    form_id: Some(0),
                    round_use_limit: Some(20),
                    exceed_use_free: Some(0),
                    r#type: Some(0),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    current_hp: Some(1000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn validates_arguments_and_collects_skill_reference() {
        let valid = ParsedBehavior::new(
            60123,
            "AddAssistBossActiveSkill",
            vec![12310018, 200, 200, 999],
        );
        assert!(Handler::supports(&valid));
        assert_eq!(Handler::references(&valid).skills, vec![12310018]);

        let wrong_arity = ParsedBehavior::new(60123, "AddAssistBossActiveSkill", vec![12310018]);
        assert!(!Handler::supports(&wrong_arity));

        let inverted_range = ParsedBehavior::new(
            60123,
            "AddAssistBossActiveSkill",
            vec![12310018, 200, 500, 200],
        );
        assert!(!Handler::supports(&inverted_range));
    }

    #[test]
    fn appends_active_skill_via_registry_allows_round_one_queue_and_syncs_fight() {
        let mut fight = assist_boss_fight();
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert(ParsedSkillEffect {
            skill_id: 12310018,
            slots: Vec::new(),
        });
        let mut determinism = RoundDeterminism::default();

        let parsed = ParsedBehavior::new(
            60123,
            "AddAssistBossActiveSkill",
            vec![12310018, 200, 200, 999],
        );
        let definition = registry::find(&parsed).expect("registered 60123 definition");
        let mut modifiers = SkillModifiers::default();
        let mut target_context = TargetContext::default();
        let ops = (definition.emit_ops)(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 123900503,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target_context,
            },
            &parsed,
        )
        .expect("registry emits AddActiveSkill op");

        let drained = drain::run_command_group_as(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            FrameOwner::Command,
            ops,
        )
        .expect("add assist boss active skill drains");
        assert_eq!(drained.frames.len(), 1);
        assert_eq!(drained.frames[0].trigger, FrameTrigger::Active);

        let steps = project_test(&drained.frames).expect("projects timeline");
        let effect = steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .find(|effect| effect.effect_type == Some(EffectType::Assistbossskillchange as i32))
            .expect("emits Assistbossskillchange");
        assert_eq!(effect.target_id, Some(-1));
        assert_eq!(effect.config_effect, Some(60123));
        let info = effect
            .assist_boss_info
            .as_ref()
            .expect("includes updated assist_boss_info");
        assert_eq!(info.skills.len(), 2);
        assert_eq!(info.skills[1].skill_id, Some(12310018));
        assert_eq!(info.skills[1].need_power, Some(200));
        assert_eq!(info.skills[1].power_low, Some(200));
        assert_eq!(info.skills[1].power_high, Some(999));

        // Before sync_entities runs (as in Round 1 after opening setup), queuing the newly added
        // skill must read from manager state rather than the pre-opening Fight snapshot.
        let phase = run_player_phase(
            &fight,
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
            ),
            [RoundCommand::UseAssistBoss {
                skill_id: 12310018,
                target_uid: Some(-2),
            }],
            &[],
            1,
            0,
        )
        .expect("queues 60123-added assist boss skill before sync_entities");
        assert!(phase.drain.frames.iter().any(|frame| matches!(
            frame.owner,
            FrameOwner::Skill {
                skill_id: 12310018,
                ..
            }
        )));

        managers.sync_entities(&mut fight);
        let synced = fight
            .attacker
            .as_ref()
            .and_then(|team| team.assist_boss_info.as_ref())
            .expect("synced assist_boss_info");
        assert_eq!(synced.skills.len(), 2);
        assert_eq!(synced.skills[1].skill_id, Some(12310018));
    }

    #[test]
    fn added_active_skill_orders_boss_skills_by_java_hashmap_bucket() {
        let mut fight = assist_boss_fight();
        fight
            .attacker
            .as_mut()
            .unwrap()
            .assist_boss_info
            .as_mut()
            .unwrap()
            .skills = vec![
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
        ];
        let mut managers = BattleManagers::seeded(&fight);
        let outcome = managers
            .assist_cooldown
            .execute(AssistCooldownCommand::AddActiveSkill {
                target_uid: -1,
                config_effect: 60123,
                skill: AssistBossSkillInfo {
                    skill_id: Some(12310018),
                    need_power: Some(200),
                    power_low: Some(200),
                    power_high: Some(999),
                },
            })
            .expect("adds skill 12310018");
        let crate::engine::manager::assist_cooldown::AssistCooldownOutcome::SkillChange(change) =
            outcome
        else {
            panic!("expected SkillChange outcome");
        };
        let ids: Vec<_> = change
            .info
            .skills
            .iter()
            .filter_map(|skill| skill.skill_id)
            .collect();
        assert_eq!(ids, vec![12310011, 12310018, 12310013, 12310012]);
    }

    #[test]
    fn updates_existing_skill_without_duplication_and_ignores_other_targets() {
        let fight = assist_boss_fight();
        let mut managers = BattleManagers::seeded(&fight);

        assert_eq!(
            managers
                .assist_cooldown
                .execute(AssistCooldownCommand::AddActiveSkill {
                    target_uid: 99,
                    config_effect: 60123,
                    skill: AssistBossSkillInfo {
                        skill_id: Some(12310018),
                        need_power: Some(200),
                        power_low: Some(200),
                        power_high: Some(999),
                    },
                }),
            None
        );

        let updated = managers
            .assist_cooldown
            .execute(AssistCooldownCommand::AddActiveSkill {
                target_uid: -1,
                config_effect: 60123,
                skill: AssistBossSkillInfo {
                    skill_id: Some(12310011),
                    need_power: Some(30),
                    power_low: Some(30),
                    power_high: Some(60),
                },
            })
            .expect("updates matching skill id");
        let crate::engine::manager::assist_cooldown::AssistCooldownOutcome::SkillChange(change) =
            updated
        else {
            panic!("expected SkillChange outcome");
        };
        assert_eq!(change.info.skills.len(), 1);
        assert_eq!(change.info.skills[0].need_power, Some(30));
    }
}
