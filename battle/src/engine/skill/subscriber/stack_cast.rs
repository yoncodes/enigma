use crate::engine::{
    event::payload::BattleEvent,
    manager::BattleManagers,
    skill::{
        action::{SkillExecutionMode, SkillPhase},
        behavior::{classify::BehaviorKind, registry as behavior_registry},
        buff_act::registry::{self as buff_act_registry, BuffActKind},
        condition::registry as condition_registry,
        effect::{SkillEffectCatalog, SkillEffectSlot},
        target::request::SOURCE_TARGET_CODE,
    },
};

use super::SkillSubscriber;

pub(crate) fn occurrences(
    subscriber: &SkillSubscriber,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: Option<&BattleEvent>,
) -> Option<i32> {
    if subscriber.key.definition != condition_registry::AFTER_HIT_ATTACK_KEY {
        return None;
    }
    let slot = catalog
        .get(subscriber.skill_id)?
        .slots
        .get(subscriber.slot_index?)?;
    if !behavior_registry::find(&slot.behavior).is_some_and(|definition| {
        definition.kind == BehaviorKind::DirectUseSkillNotExtra
            && definition
                .supports
                .is_some_and(|supports| supports(&slot.behavior))
    }) {
        return None;
    }
    let child = catalog.get(slot.behavior.arg(0)?)?;
    let (selector, amount) = child.slots.iter().find_map(debit)?;
    let feature = managers
        .buff
        .active_features_where(&managers.hp, |opcode, name, _| {
            opcode
                .and_then(|opcode| buff_act_registry::find(opcode, name))
                .is_some_and(|definition| definition.kind == BuffActKind::AddPassiveSkills)
        })
        .into_iter()
        .find(|feature| {
            feature.owner_uid == subscriber.owner_uid
                && feature
                    .values
                    .get(1..)
                    .is_some_and(|skill_ids| skill_ids.contains(&subscriber.skill_id))
                && (feature.buff_id == selector
                    || managers.catalog().buff_type_id(feature.buff_id) == selector)
        })?;
    let played_attack = matches!(
        event,
        Some(BattleEvent::SkillAction(action))
            if action.mode == SkillExecutionMode::Active
                && action.card_index > 0
                && action.source_uid == subscriber.owner_uid
                && action.is_attack
    );
    Some(if played_attack && feature.owner_alive {
        feature.amount / amount
    } else {
        0
    })
}

fn debit(slot: &SkillEffectSlot) -> Option<(i32, i32)> {
    let [condition] = slot.conditions.as_slice() else {
        return None;
    };
    if slot.target.code != SOURCE_TARGET_CODE
        || !slot.target.raw.is_empty()
        || slot.target_from_condition
        || !condition_registry::AFTER_HIT_KEY.matches(condition.opcode, &condition.type_name)
        || !condition.raw_args.is_empty()
        || !behavior_registry::find(&slot.behavior)
            .is_some_and(|definition| definition.kind == BehaviorKind::ConsumeBuffByTypeId)
        || !slot
            .active_phases()
            .is_ok_and(|phases| phases == [SkillPhase::AfterHit])
    {
        return None;
    }
    let [selector, amount] = slot.behavior.args.as_slice() else {
        return None;
    };
    (*selector > 0 && *amount > 0).then_some((*selector, *amount))
}
