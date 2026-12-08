use std::iter::Peekable;

use crate::engine::{
    event::payload::BattleEvent,
    fight::versions::FightVersion,
    manager::BattleManagers,
    skill::{
        action::{ConditionSlots, SkillInvocation, SkillRequest, SkillTarget},
        behavior::registry as behavior_registry,
        condition::registry as condition_registry,
        effect::SkillEffectCatalog,
        rule::output::RuleOp,
        subscriber::{SkillSubscriber, stack_cast},
    },
};

pub(super) fn outputs(
    subscribers: Vec<SkillSubscriber>,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: Option<&BattleEvent>,
) -> Vec<(SkillSubscriber, RuleOp)> {
    let mut outputs = Vec::with_capacity(subscribers.len());
    let mut subscribers = subscribers.into_iter().peekable();
    while let Some(subscriber) = subscribers.next() {
        let slots = condition_slots(
            subscriber,
            &mut subscribers,
            managers.fight_version(),
            catalog,
        );
        let occurrences = stack_cast::occurrences(&subscriber, managers, catalog, event);
        let plan = SkillRequest {
            source_uid: subscriber.owner_uid,
            skill_id: subscriber.skill_id,
        };
        outputs.extend((0..occurrences.unwrap_or(1)).map(|index| {
            (
                subscriber,
                RuleOp::Skill(SkillInvocation {
                    plan,
                    condition_key: Some(subscriber.key.definition),
                    reaction_multiplicity_key: Some(subscriber.key.multiplicity_policy),
                    condition_slots: slots.clone(),
                    reaction_occurrence: index + i32::from(occurrences.is_some()),
                    phase: subscriber.key.phase,
                    target: SkillTarget::Inherited,
                    card_enchants: event.and_then(current_card_enchants).unwrap_or_default(),
                    ..plan.into()
                }),
            )
        }));
    }
    outputs
}

fn condition_slots(
    subscriber: SkillSubscriber,
    remaining: &mut Peekable<impl Iterator<Item = SkillSubscriber>>,
    version: FightVersion,
    catalog: &SkillEffectCatalog,
) -> ConditionSlots {
    let one = subscriber.slot_index.into();
    let Some(first) = subscriber.slot_index else {
        return one;
    };
    let same_subscription = |next: &SkillSubscriber| {
        next.owner_uid == subscriber.owner_uid
            && next.skill_id == subscriber.skill_id
            && next.key == subscriber.key
    };
    if version != FightVersion::V7
        || subscriber.key.multiplicity_policy != subscriber.key.definition
        || !remaining.peek().is_some_and(same_subscription)
    {
        return one;
    }
    let key = subscriber.key.definition;
    let Some(definition) = condition_registry::find_key(key.opcode, key.type_name) else {
        return one;
    };
    if definition.reaction_multiplicity != condition_registry::ReactionMultiplicity::PerEvent {
        return one;
    }
    let Some(behavior) = definition.grouped_reaction_v7 else {
        return one;
    };
    let Some(effect) = catalog.get(subscriber.skill_id) else {
        return one;
    };
    let matches_behavior = |index: usize| {
        effect
            .slots
            .get(index)
            .and_then(|slot| behavior_registry::find(&slot.behavior))
            .is_some_and(|definition| definition.kind == behavior)
    };
    if !matches_behavior(first) {
        return one;
    }

    let mut grouped = vec![first];
    while let Some(index) = remaining
        .peek()
        .filter(|next| same_subscription(next))
        .and_then(|next| next.slot_index)
        .filter(|&index| matches_behavior(index))
    {
        grouped.push(index);
        remaining.next();
    }
    if grouped.len() == 1 {
        one
    } else {
        ConditionSlots::Sequence(grouped)
    }
}

fn current_card_enchants(event: &BattleEvent) -> Option<Vec<i32>> {
    match event.skill_action_event() {
        Some(action) => Some(action.card_enchants.clone()),
        None => match event {
            BattleEvent::AllyAction(action) => Some(action.card_enchants.clone()),
            _ => None,
        },
    }
}
