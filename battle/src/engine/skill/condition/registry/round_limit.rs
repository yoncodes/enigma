use crate::engine::event::kind::EventKind;
use crate::engine::skill::condition::{ParsedCondition, parse::ParsedConditionKind, query};

use super::{
    ConditionDefinition, ConditionRole, ReactionMultiplicity, ReactionTiming, ReactionTimingPolicy,
};

pub(crate) fn consumes_per_fire_count(definition: &ConditionDefinition) -> bool {
    definition.reaction_multiplicity == ReactionMultiplicity::OncePerEventBatch
        && definition.reaction_timing
            == ReactionTimingPolicy::Fixed(ReactionTiming::AfterSettlement)
        && matches!(
            definition.role,
            ConditionRole::Trigger {
                event: EventKind::EntityDied,
                phase: None
            }
        )
}

pub(crate) fn effective_round_limit(round_limit: i32, conditions: &[ParsedCondition]) -> i32 {
    let condition_limit = query::find(conditions, &|condition| {
        matches!(condition.kind, ParsedConditionKind::TeamEntityExited { .. })
    })
    .and_then(|condition| {
        if let ParsedConditionKind::TeamEntityExited { max_count } = condition.kind {
            (max_count > 0).then_some(max_count)
        } else {
            None
        }
    });
    condition_limit.map_or(round_limit, |limit| {
        if round_limit > 0 {
            round_limit.min(limit)
        } else {
            limit
        }
    })
}
