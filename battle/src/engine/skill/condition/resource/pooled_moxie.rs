use crate::engine::{
    event::payload::BattleEvent,
    fight::versions::FightVersion,
    manager::{eureka::PowerType, ex_point::ExPointKind},
    skill::{
        behavior::registry::{self, CHANGE_POWER_KEY},
        condition::{ParsedCondition, ParsedConditionKind},
        effect::SkillEffectSlot,
        target::{TargetPool, TargetResolver},
    },
};

use super::ExPointIncreaseScope;

pub(crate) struct PooledMoxie {
    pub(crate) threshold: i32,
}

impl PooledMoxie {
    pub(crate) fn for_slot(slot: &SkillEffectSlot, version: FightVersion) -> Option<Self> {
        if version != FightVersion::V7
            || !CHANGE_POWER_KEY.matches(
                slot.behavior.spec.key.opcode,
                &slot.behavior.spec.key.type_name,
            )
            || !matches!(slot.behavior.args.as_slice(), [power, 1] if *power == PowerType::AssistBoss.id())
            || slot.condition_target != slot.target
            || slot.target_from_condition
            || !TargetResolver::is_assist_boss(&slot.target)
            || slot.limit != 0
            || slot.round_limit != 0
        {
            return None;
        }
        registry::find(&slot.behavior)?;
        let [condition] = slot.conditions.as_slice() else {
            return None;
        };
        let ParsedConditionKind::Any(groups) = &condition.kind else {
            return None;
        };
        let [first, second] = groups.as_slice() else {
            return None;
        };
        let ([first], [second]) = (first.as_slice(), second.as_slice()) else {
            return None;
        };
        let (first_threshold, first_scope) = gain(first)?;
        let (second_threshold, second_scope) = gain(second)?;
        if first_threshold != second_threshold || first_scope == second_scope {
            return None;
        }
        Some(Self {
            threshold: first_threshold,
        })
    }

    pub(crate) fn receives(event: &BattleEvent, owner_uid: i64, pool: &TargetPool) -> bool {
        let BattleEvent::ExPointChanged(gain) = event else {
            return false;
        };
        gain.kind == ExPointKind::Common
            && gain.applied_delta > 0
            && super::super::ex_point::increase_in_scope(
                gain.target_uid,
                owner_uid,
                ExPointIncreaseScope::OtherAlly,
                pool.team_type(owner_uid)
                    .is_some_and(|team| pool.team_type(gain.target_uid) == Some(team)),
            )
    }
}

// ExPointIncrChange arg 1 uses 2 for other-ally Moxie gains (matching ExPointIncreaseScope::OtherAlly).
const OTHER_ALLY_MOXIE_POOL_KIND: i32 = 2;

fn gain(condition: &ParsedCondition) -> Option<(i32, ExPointIncreaseScope)> {
    let ParsedConditionKind::ExPointIncrChange {
        threshold,
        kind,
        scope,
    } = condition.kind
    else {
        return None;
    };
    (kind == OTHER_ALLY_MOXIE_POOL_KIND && threshold > 1).then_some((threshold, scope))
}

#[cfg(test)]
mod tests;
