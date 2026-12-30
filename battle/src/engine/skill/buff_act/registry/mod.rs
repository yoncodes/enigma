#[macro_use]
mod schema;

mod definitions;
mod feature;
mod kind;
mod model;

use crate::engine::{
    event::{
        kind::EventKind,
        payload::HitEvent,
        subscription::{PublicationPhase, ReactionTiming},
    },
    skill::rule::{DefinitionKey, SetupStage, output::RuleOp},
};

pub use feature::{ParsedBuffAct, destination_for_feature, resolve_feature};
use feature::{empty_references, references_for_feature};
pub use kind::BuffActKind;
pub use model::*;

pub fn has_authored_description(db: &config::GameDB, description_key: &str) -> bool {
    !description_key.trim().is_empty()
        && db
            .language_en
            .get(description_key)
            .is_some_and(|description| !matches!(description.trim(), "" | "0"))
}

#[cfg(test)]
use feature::{BuffActParseError, parse_integer_projection};

#[cfg(test)]
pub(crate) use definitions::PERIODIC_CURE_KEY;
pub(crate) use definitions::{
    ATTR_BY_LOST_HP_KEY, DEADLY_POISON_KEY, POISON_KEY, POWERFUL_POISON_KEY,
};

pub fn definitions() -> impl Iterator<Item = &'static BuffActDefinition> {
    definitions::DEFINITIONS.iter()
}

pub fn transaction_definitions(
    event: EventKind,
) -> impl Iterator<Item = &'static BuffActDefinition> {
    definitions().filter(move |definition| definition.transaction.events.contains(&event))
}

pub(crate) fn expiry_publication(
    feature: &[i32],
    act_type: &str,
    stage: i32,
) -> Option<PublicationPhase> {
    let [opcode, attribute, ..] = feature else {
        return None;
    };
    find(*opcode, act_type)?
        .transaction
        .expiry_publications
        .iter()
        .find_map(|(take_stage, attr, phase)| {
            (*take_stage == stage && attr.id() == *attribute).then_some(*phase)
        })
}

/// Exact buff-act support and execution gateway.
/// `effectTime` selects an event lane but never substitutes for this key.
pub fn find(opcode: i32, type_name: &str) -> Option<&'static BuffActDefinition> {
    definitions().find(|definition| definition.key.matches(opcode, type_name))
}

pub fn kind(opcode: i32, type_name: &str) -> Option<BuffActKind> {
    find(opcode, type_name).map(|definition| definition.kind)
}

pub fn reserves_trigger_child_uid(key: DefinitionKey) -> bool {
    find(key.opcode, key.type_name)
        .is_some_and(|definition| definition.runtime.frame.reserves_trigger_child_uid)
}

pub fn publishes_reactions_after_frame(key: DefinitionKey) -> bool {
    find(key.opcode, key.type_name).is_some_and(|definition| {
        definition.runtime.frame.frame_scope
            == model::RuntimeFrameScope::SubscriberFramePublishAfter
    })
}

pub fn owns_duration(opcode: i32, type_name: &str) -> bool {
    find(opcode, type_name)
        .is_some_and(|definition| definition.runtime.execution.owns_duration.is_some())
}

pub fn owns_buff_duration(db: &config::GameDB, features: &str, take_stage: i32) -> bool {
    features
        .split('|')
        .filter_map(|raw| resolve_feature(Some(db), raw))
        .filter(|feature| feature.arguments_supported)
        .any(|feature| {
            feature
                .definition
                .and_then(|definition| definition.runtime.execution.owns_duration)
                .is_some_and(|owns_duration| owns_duration(take_stage))
        })
}

pub(crate) fn defeating_hit_receipt(key: DefinitionKey, hit: &HitEvent) -> Option<EventKind> {
    let receipt = find(key.opcode, key.type_name)?
        .runtime
        .execution
        .defeating_hit_receipt?;
    (receipt.accepts)(hit).then_some(receipt.subscription)
}

#[cfg(test)]
pub fn runtime_marker(key: DefinitionKey) -> Option<RuntimeMarker> {
    find(key.opcode, key.type_name)?.runtime.frame.marker
}

pub fn runtime_event(act_id: i32, act_type: &str, effect_time: i32) -> Option<EventKind> {
    let definition = find(act_id, act_type)?;
    if !definition.runtime.subscription.effect_time_subscription {
        return None;
    }
    if let Some(event) = definition.runtime.subscription.event_override {
        return Some(event);
    }
    match super::effect_time::classify(effect_time) {
        super::effect_time::BuffActEvent::Runtime(event) => Some(event),
        _ => None,
    }
}

pub fn runtime_phase(
    act_id: i32,
    act_type: &str,
    effect_time: i32,
    event: EventKind,
) -> Option<crate::engine::skill::action::SkillPhase> {
    let definition = find(act_id, act_type)?;
    if definition.runtime.subscription.event_override == Some(event)
        && let Some(phase) = definition.runtime.subscription.phase_override
    {
        return Some(phase);
    }
    (event == EventKind::SkillAction)
        .then(|| super::effect_time::find(effect_time)?.duration_phase)
        .flatten()
}

pub fn participates_in_skill_phase(
    act_id: i32,
    act_type: &str,
    effect_time: i32,
    phase: crate::engine::skill::action::SkillPhase,
) -> bool {
    if runtime_phase(act_id, act_type, effect_time, EventKind::SkillAction) == Some(phase) {
        return true;
    }
    find(act_id, act_type).is_some_and(|definition| {
        definition.runtime.subscription.event_override == Some(EventKind::SkillAction)
            && definition.runtime.subscription.phase_override.is_none()
    })
}

pub fn subscribes_to_event(
    act_id: i32,
    act_type: &str,
    effect_time: i32,
    event: EventKind,
) -> bool {
    find(act_id, act_type)
        .is_some_and(|definition| definition.runtime.subscription.events.contains(&event))
        || runtime_event(act_id, act_type, effect_time) == Some(event)
}

pub fn runtime_publication(act_id: i32, act_type: &str, event: EventKind) -> PublicationPhase {
    find(act_id, act_type)
        .map(|definition| {
            definition
                .runtime
                .schedule
                .publications
                .iter()
                .find_map(|(registered, phase)| (*registered == event).then_some(*phase))
                .unwrap_or(definition.runtime.schedule.publication)
        })
        .unwrap_or_default()
}

pub fn runtime_team_scope(act_id: i32, act_type: &str) -> RuntimeTeamScope {
    find(act_id, act_type)
        .map(|definition| definition.runtime.subscription.team_scope)
        .unwrap_or_default()
}

pub fn runtime_actor_scope(act_id: i32, act_type: &str) -> RuntimeActorScope {
    find(act_id, act_type)
        .map(|definition| definition.runtime.subscription.actor_scope)
        .unwrap_or_default()
}

pub fn reaction_timing(act_id: i32, act_type: &str) -> ReactionTiming {
    find(act_id, act_type)
        .map(|definition| definition.runtime.schedule.reaction_timing)
        .unwrap_or_default()
}

pub fn linked_rule_ops(
    owner_uid: i64,
    opcode: i32,
    type_name: &str,
    args: &[i32],
) -> Option<Vec<RuleOp>> {
    super::use_skill::linked_for(owner_uid, opcode, type_name, args)
        .map(|plan| vec![RuleOp::Skill(plan.into())])
}

pub fn destination(
    game: Option<&config::GameDB>,
    opcode: i32,
    type_name: &str,
    args: &[i32],
    raw: Option<&str>,
) -> Option<BuffActDestination> {
    let definition = find(opcode, type_name)?;
    if !definition.validate_arguments(game, args, raw) {
        return None;
    }
    definition.destination().or_else(|| {
        linked_rule_ops(0, opcode, type_name, args)
            .is_some()
            .then_some(BuffActDestination::LinkedSkill)
    })
}

pub(crate) fn defeating_hit_charge(opcode: i32, type_name: &str) -> Option<DefeatingHitCharge> {
    find(opcode, type_name)?.state.hooks.defeating_hit_charge
}

pub(crate) fn healing_taken(opcode: i32, type_name: &str) -> Option<HealingTaken> {
    find(opcode, type_name)?.state.hooks.healing_taken
}

pub(crate) fn round_start_schedule(opcode: i32, type_name: &str) -> RoundStartSchedule {
    find(opcode, type_name).map_or_else(RoundStartSchedule::default, |definition| {
        definition.runtime.schedule.round_start
    })
}

#[cfg(test)]
pub fn has_destination(opcode: i32, type_name: &str, args: &[i32]) -> bool {
    destination(None, opcode, type_name, args, None).is_some()
}

#[cfg(test)]
mod tests;
