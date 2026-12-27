use super::{passive_hit::source_passives, *};
use crate::engine::{
    manager::injury::InjuryCommand,
    skill::{
        rule::{CommandOrigin, RuleDomain},
        target::request::SOURCE_TARGET_CODE,
    },
};

pub(super) fn uses_opening(slot: &SkillEffectSlot) -> bool {
    slot.behavior.spec.kind == BehaviorKind::SkillRateUp
        && slot.target.code == SOURCE_TARGET_CODE
        && slot.condition_target.code == SOURCE_TARGET_CODE
        && !slot.target_from_condition
        && slot.conditions.iter().any(|condition| {
            matches!(
                condition.kind,
                ParsedConditionKind::TeamInjuryCountRound { .. }
            )
        })
        && !slot
            .conditions
            .iter()
            .any(|condition| matches!(condition.kind, ParsedConditionKind::Any(_)))
}

pub(crate) fn consume(
    modifiers: &mut SkillModifiers,
    action: SkillRequest,
    source_team: i32,
    mut runtime: RateRuntime<'_>,
    determinism: &mut RoundDeterminism,
) -> Option<RuleOp> {
    let count = runtime.managers.injury.team_count(source_team);
    if count == 0 {
        return None;
    }
    let source = runtime.pool.entity(action.source_uid)?;
    runtime.context.team_injury_count_round = count;
    let mut consumed = None;
    for skill_id in source_passives(action.source_uid, &source.passive_skills, runtime) {
        let Some(effect) = runtime.effects.get(skill_id) else {
            continue;
        };
        for slot in &effect.slots {
            let key = collect_attack_modifier_slot(
                modifiers,
                ModifierOwner {
                    uid: action.source_uid,
                    skill_id,
                    hit_scope: PassiveHitScope::default(),
                },
                action.skill_id,
                slot,
                runtime,
                determinism,
                ModifierRoute::InjuryOpening,
            );
            consumed = consumed.or(key);
        }
    }
    let key = consumed?;
    Some(RuleOp::Command(BattleCommand::Injury(
        InjuryCommand::Reset {
            origin: CommandOrigin {
                domain: RuleDomain::Condition,
                key,
            },
            team_type: source_team,
        },
    )))
}
