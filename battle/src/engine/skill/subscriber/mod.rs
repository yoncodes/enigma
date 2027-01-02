use crate::engine::fight::versions::FightVersion;

mod sources;
pub(crate) mod stack_cast;
use crate::engine::{
    entity::passive::PassiveSourceKind,
    event::{kind::EventKind, subscription::SubscriptionKey},
    manager::BattleManagers,
    skill::{
        behavior::magic_circle,
        buff_act,
        condition::registry as condition_registry,
        effect::{SkillEffectCatalog, SkillEffectSlot, catalog::RuleIssue},
        rule::{DefinitionKey, SetupStage, route::RouteError},
        target::{TargetEntity, TargetPool},
    },
};
use sources::{additional_skill_owners, opening_skill_owners};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillSubscriber {
    pub owner_uid: i64,
    pub skill_id: i32,
    pub slot_index: Option<usize>,
    pub key: SubscriptionKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupSubscriber {
    pub owner_uid: i64,
    pub skill_id: i32,
    pub(crate) passive_source: PassiveSourceKind,
    pub occurrence: usize,
    pub enemy_array_side_uid: Option<i64>,
    pub slot_index: usize,
    pub stage: SetupStage,
    pub priority: i32,
    pub key: DefinitionKey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuffActSubscriber {
    pub owner_uid: i64,
    pub source_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub team_type: i32,
    pub owner_alive: bool,
    pub amount: i32,
    pub key: SubscriptionKey,
    pub act_type: String,
    pub effect_time: i32,
    pub effect_condition: i32,
    pub args: Vec<i32>,
    pub raw: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuffActSetupSubscriber {
    pub feature: crate::engine::manager::buff::ActiveBuffFeature,
    pub stage: SetupStage,
    pub priority: i32,
    pub key: DefinitionKey,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EventSubscribers {
    pub skills: Vec<SkillSubscriber>,
    pub buff_acts: Vec<BuffActSubscriber>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubscriberError {
    MissingSkill {
        owner_uid: i64,
        skill_id: i32,
    },
    MalformedCondition {
        skill_id: i32,
        issue: Box<RuleIssue>,
    },
    UncompiledRoute {
        skill_id: i32,
        route: RouteError,
    },
}

fn check_conditions(catalog: &SkillEffectCatalog, skill_id: i32) -> Result<(), SubscriberError> {
    if let Some(issue) = catalog
        .issues(skill_id)
        .iter()
        .find(|issue| issue.reason.is_condition_error())
    {
        return Err(SubscriberError::MalformedCondition {
            skill_id,
            issue: Box::new(issue.clone()),
        });
    }
    Ok(())
}

#[cfg(test)]
pub fn for_entity(
    entity: &TargetEntity,
    catalog: &SkillEffectCatalog,
    event: EventKind,
) -> Vec<SkillSubscriber> {
    for_skills(entity.uid, &entity.passive_skills, catalog, event)
}

pub fn active_skills(pool: &TargetPool, managers: &BattleManagers) -> Vec<(i64, i32)> {
    let mut skills = Vec::new();
    for entity in subscriber_entities(pool) {
        skills.extend(
            entity_skill_owners(entity, pool, managers)
                .into_iter()
                .map(|skill| (skill.owner_uid, skill.skill_id)),
        );
    }
    skills.extend(
        additional_skill_owners(pool, managers)
            .into_iter()
            .map(|(owner_uid, skill_id, _)| (owner_uid, skill_id)),
    );
    skills.sort_unstable();
    skills.dedup();
    skills
}

#[cfg(test)]
pub fn for_skills(
    owner_uid: i64,
    skill_ids: &[i32],
    catalog: &SkillEffectCatalog,
    event: EventKind,
) -> Vec<SkillSubscriber> {
    skill_ids
        .iter()
        .flat_map(|&skill_id| {
            catalog
                .subscriptions(skill_id)
                .into_iter()
                .filter(move |key| key.event == event)
                .map(move |key| SkillSubscriber {
                    owner_uid,
                    skill_id,
                    slot_index: None,
                    key,
                })
        })
        .collect()
}

pub fn for_active_buffs(managers: &BattleManagers, event: EventKind) -> Vec<BuffActSubscriber> {
    let mut subscribers = managers
        .buff
        .active_features_where(&managers.hp, |act_id, act_type, effect_time| {
            act_id.is_some_and(|act_id| {
                buff_act::registry::subscribes_to_event(act_id, act_type, effect_time, event)
            })
        })
        .into_iter()
        .flat_map(|feature| {
            let (&act_id, args) = feature.values.split_first()?;
            let definition = buff_act::registry::find(act_id, &feature.act_type)?;
            let phase = buff_act::registry::runtime_phase(
                act_id,
                &feature.act_type,
                feature.effect_time,
                event,
            );
            let timing = definition.runtime.schedule.timing_for(
                managers.catalog(),
                feature.buff_id,
                args,
                event,
            );
            let primary = BuffActSubscriber {
                owner_uid: feature.owner_uid,
                source_uid: feature.source_uid,
                buff_uid: feature.buff_uid,
                buff_id: feature.buff_id,
                team_type: feature.team_type,
                owner_alive: feature.owner_alive,
                amount: feature.amount,
                key: SubscriptionKey::at_phase_and_publication(
                    event,
                    definition.key,
                    phase,
                    buff_act::registry::runtime_publication(act_id, &feature.act_type, event),
                )
                .with_timing(timing),
                act_type: feature.act_type,
                effect_time: feature.effect_time,
                effect_condition: feature.effect_condition,
                args: args.to_vec(),
                raw: feature.raw,
            };
            let secondary = (definition
                .runtime
                .execution
                .after_settlement_handler
                .is_some()
                && timing != crate::engine::event::subscription::ReactionTiming::AfterSettlement)
                .then(|| {
                    let mut subscriber = primary.clone();
                    subscriber.key = subscriber.key.with_timing(
                        crate::engine::event::subscription::ReactionTiming::AfterSettlement,
                    );
                    subscriber
                });
            Some(std::iter::once(primary).chain(secondary))
        })
        .flatten()
        .collect::<Vec<_>>();
    let owners = managers
        .entity
        .registration_ordered_uids()
        .collect::<Vec<_>>();
    order_in_owner_order(&mut subscribers, &owners, |subscriber| subscriber.owner_uid);
    subscribers
}

fn for_configured_buff_acts(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: EventKind,
) -> Vec<BuffActSubscriber> {
    if event != EventKind::SkillAction {
        return Vec::new();
    }
    let mut subscribers = Vec::new();
    for entity in pool.active_entities() {
        // The extra stack follows the mapped Way buff being active ("Current [Force Field] New Effect
        // Added"), not ownership of the talent passive.
        let field_buff_ids = managers
            .buff
            .active_for(entity.uid)
            .filter_map(|buff| buff.buff_id)
            .collect::<Vec<_>>();
        for field_buff_id in field_buff_ids {
            for (active_skill_id, buff_id, key) in catalog.assassination_stack_grants(field_buff_id)
            {
                let subscriber = BuffActSubscriber {
                    owner_uid: entity.uid,
                    source_uid: entity.uid,
                    buff_uid: 0,
                    buff_id,
                    team_type: pool.team_type(entity.uid).unwrap_or_default(),
                    owner_alive: entity.current_hp > 0,
                    amount: 0,
                    key: SubscriptionKey::at_phase(
                        event,
                        key,
                        Some(crate::engine::skill::action::SkillPhase::Immediate),
                    ),
                    act_type: key.type_name.to_owned(),
                    effect_time: 0,
                    effect_condition: 0,
                    args: vec![active_skill_id],
                    raw: String::new(),
                };
                if !subscribers.contains(&subscriber) {
                    subscribers.push(subscriber);
                }
            }
        }
    }
    subscribers
}

pub fn active_buffs_for_owners(
    managers: &BattleManagers,
    event: EventKind,
    owner_uids: &[i64],
) -> Vec<BuffActSubscriber> {
    let mut subscribers = for_active_buffs(managers, event);
    retain_in_owner_order(&mut subscribers, owner_uids, |subscriber| {
        subscriber.owner_uid
    });
    subscribers
}

pub fn buff_acts_for_setup_stage(
    managers: &BattleManagers,
    stage: SetupStage,
    priority: i32,
) -> Vec<BuffActSetupSubscriber> {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter_map(|feature| {
            let (&act_id, _) = feature.values.split_first()?;
            let definition = buff_act::registry::find(act_id, &feature.act_type)?;
            definition
                .setup
                .routes
                .contains(&(stage, priority))
                .then_some(BuffActSetupSubscriber {
                    feature,
                    stage,
                    priority,
                    key: definition.key,
                })
        })
        .collect()
}

#[cfg(test)]
pub fn for_damage_calculation(managers: &BattleManagers) -> Vec<BuffActSubscriber> {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            buff_act::effect_time::classify(feature.effect_time)
                == buff_act::effect_time::BuffActEvent::DamageCalculation
        })
        .filter_map(|feature| {
            let (&act_id, args) = feature.values.split_first()?;
            Some(BuffActSubscriber {
                owner_uid: feature.owner_uid,
                source_uid: feature.source_uid,
                buff_uid: feature.buff_uid,
                buff_id: feature.buff_id,
                team_type: feature.team_type,
                owner_alive: feature.owner_alive,
                amount: feature.amount,
                key: SubscriptionKey::new(
                    EventKind::DamageCalculation,
                    buff_act::registry::find(act_id, &feature.act_type)?.key,
                ),
                act_type: feature.act_type,
                effect_time: feature.effect_time,
                effect_condition: feature.effect_condition,
                args: args.to_vec(),
                raw: feature.raw,
            })
        })
        .collect()
}

#[cfg(test)]
pub fn for_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: EventKind,
) -> EventSubscribers {
    let skills = collect_event_skills(pool, managers, catalog, &[event], None, |skill_id| {
        Ok(catalog
            .subscriptions(skill_id)
            .into_iter()
            .map(|key| (None, key))
            .collect())
    })
    .expect("legacy subscription lookup is infallible");
    let mut buff_acts = for_active_buffs(managers, event);
    buff_acts.extend(for_configured_buff_acts(pool, managers, catalog, event));
    EventSubscribers { skills, buff_acts }
}

#[cfg(test)]
pub fn for_compiled_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: EventKind,
) -> Result<EventSubscribers, SubscriberError> {
    let mut buff_acts = for_active_buffs(managers, event);
    buff_acts.extend(for_configured_buff_acts(pool, managers, catalog, event));
    Ok(EventSubscribers {
        skills: collect_event_skills(pool, managers, catalog, &[event], None, |skill_id| {
            catalog.compiled_subscription_lanes(skill_id).map(|lanes| {
                lanes
                    .into_iter()
                    .map(|(slot, key)| (Some(slot), key))
                    .collect()
            })
        })?,
        buff_acts,
    })
}

pub fn for_compiled_events(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    events: impl IntoIterator<Item = EventKind>,
) -> Result<EventSubscribers, SubscriberError> {
    let events = events.into_iter().collect::<Vec<_>>();
    // One owner's skills answer an event in their own order, whichever kind each slot listens on.
    let mut merged = EventSubscribers {
        skills: collect_event_skills(pool, managers, catalog, &events, None, |skill_id| {
            catalog.compiled_subscription_lanes(skill_id).map(|lanes| {
                lanes
                    .into_iter()
                    .map(|(slot, key)| (Some(slot), key))
                    .collect()
            })
        })?,
        buff_acts: Vec::new(),
    };
    for event in events {
        let buff_acts = for_active_buffs(managers, event)
            .into_iter()
            .chain(for_configured_buff_acts(pool, managers, catalog, event));
        for buff_act in buff_acts {
            if !merged.buff_acts.contains(&buff_act) {
                merged.buff_acts.push(buff_act);
            }
        }
    }
    Ok(merged)
}

pub(crate) fn for_compiled_owner_skill_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: EventKind,
    owner_uid: i64,
) -> Result<EventSubscribers, SubscriberError> {
    let skills = collect_event_skills(
        pool,
        managers,
        catalog,
        &[event],
        Some(owner_uid),
        |skill_id| {
            catalog.compiled_subscription_lanes(skill_id).map(|lanes| {
                lanes
                    .into_iter()
                    .map(|(slot, key)| (Some(slot), key))
                    .collect()
            })
        },
    )?;
    Ok(EventSubscribers {
        skills,
        buff_acts: Vec::new(),
    })
}

pub fn for_compiled_owner_events(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    events: impl IntoIterator<Item = EventKind>,
    owner_uids: &[i64],
) -> Result<EventSubscribers, SubscriberError> {
    let mut subscribers = for_compiled_events(pool, managers, catalog, events)?;
    retain_in_owner_order(&mut subscribers.skills, owner_uids, |subscriber| {
        subscriber.owner_uid
    });
    retain_in_owner_order(&mut subscribers.buff_acts, owner_uids, |subscriber| {
        subscriber.owner_uid
    });
    Ok(subscribers)
}

fn retain_in_owner_order<T>(items: &mut Vec<T>, owner_uids: &[i64], owner: impl Fn(&T) -> i64) {
    items.retain(|item| owner_uids.contains(&owner(item)));
    order_in_owner_order(items, owner_uids, owner);
}

fn order_in_owner_order<T>(items: &mut [T], owner_uids: &[i64], owner: impl Fn(&T) -> i64) {
    items.sort_by_key(|item| {
        owner_uids
            .iter()
            .position(|owner_uid| *owner_uid == owner(item))
            .unwrap_or(usize::MAX)
    });
}

#[cfg(test)]
mod owner_order_tests {
    use super::retain_in_owner_order;

    #[test]
    fn owner_scope_preserves_registration_order_within_each_owner() {
        let mut items = vec![(-1, 726), (-2, 726), (-1, 1048), (-3, 726)];

        retain_in_owner_order(&mut items, &[-1, -2], |(owner_uid, _)| *owner_uid);

        assert_eq!(items, vec![(-1, 726), (-1, 1048), (-2, 726)]);
    }
}

fn collect_event_skills(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    events: &[EventKind],
    selected_owner: Option<i64>,
    subscriptions: impl Fn(i32) -> Result<Vec<(Option<usize>, SubscriptionKey)>, RouteError>,
) -> Result<Vec<SkillSubscriber>, SubscriberError> {
    let mut skills = Vec::new();
    let uses_fields = managers.fight_version() == FightVersion::V7 && condition_registry::definitions().any(|definition| {
        definition.opposing_array == Some(condition_registry::OpposingArrayRoute::Event)
            && matches!(definition.role, condition_registry::ConditionRole::Trigger { event, .. } if events.contains(&event))
    });
    let mut opposing = [None, None];
    if uses_fields {
        for team in [1, 2] {
            let Some((side, field_id, incoming)) =
                magic_circle::opposing_round_start_skills(team, managers)
            else {
                continue;
            };
            // A field may supply only setup rules. Do not demand those skills
            // from an event-only catalog or execute a different phase for them.
            let mut listening = Vec::new();
            for skill_id in incoming {
                let keys = subscriptions(skill_id)
                    .map_err(|route| SubscriberError::UncompiledRoute { skill_id, route })?;
                if keys.iter().any(|(_, key)| {
                    events.contains(&key.event)
                        && magic_circle::supports_opposing_event(key.definition)
                }) {
                    listening.push(skill_id);
                }
            }
            if !listening.is_empty() {
                opposing[(team - 1) as usize] = Some((side, field_id, listening));
            }
        }
    }
    for entity in subscriber_entities(pool) {
        let mut sources = entity_skill_owners(entity, pool, managers);
        if let Some(team @ (1 | 2)) = pool.team_type(entity.uid)
            && let Some((side, field_id, incoming)) = &opposing[(team - 1) as usize]
            && managers.hp.current(entity.uid) > 0
            && !pool.is_assist_boss(entity.uid)
        {
            insert_opposing_skills(&mut sources, entity.uid, *side, *field_id, incoming);
        }
        for OwnedSkill {
            owner_uid,
            skill_id,
            source,
        } in sources
        {
            if selected_owner.is_some_and(|selected| selected != owner_uid) {
                continue;
            }
            push_skill_subscribers(
                &mut skills,
                owner_uid,
                &[skill_id],
                catalog,
                events,
                &subscriptions,
                matches!(source, SkillSource::EnemyArray(_)),
                managers.entity.passive_source(owner_uid, skill_id),
                managers.fight_version(),
            )?;
        }
    }
    for (owner_uid, skill_id, passive_source) in additional_skill_owners(pool, managers) {
        if selected_owner.is_some_and(|selected| selected != owner_uid) {
            continue;
        }
        push_skill_subscribers(
            &mut skills,
            owner_uid,
            &[skill_id],
            catalog,
            events,
            &subscriptions,
            false,
            passive_source,
            managers.fight_version(),
        )?;
    }
    Ok(skills)
}

#[allow(clippy::too_many_arguments)]
fn push_skill_subscribers(
    subscribers: &mut Vec<SkillSubscriber>,
    owner_uid: i64,
    skill_ids: &[i32],
    catalog: &SkillEffectCatalog,
    events: &[EventKind],
    subscriptions: &impl Fn(i32) -> Result<Vec<(Option<usize>, SubscriptionKey)>, RouteError>,
    opposing_array: bool,
    passive_source: PassiveSourceKind,
    fight_version: crate::engine::fight::versions::FightVersion,
) -> Result<(), SubscriberError> {
    for &skill_id in skill_ids {
        if catalog.get(skill_id).is_none() {
            return Err(SubscriberError::MissingSkill {
                owner_uid,
                skill_id,
            });
        }
        check_conditions(catalog, skill_id)?;
        let keys = subscriptions(skill_id)
            .map_err(|route| SubscriberError::UncompiledRoute { skill_id, route })?;
        let mut entry_slot = None;
        for (slot_index, mut key) in keys.into_iter().filter(|(_, key)| {
            events.contains(&key.event)
                && (!opposing_array || magic_circle::supports_opposing_event(key.definition))
        }) {
            if key.event.is_entry()
                && let Some(slot_index) = slot_index
            {
                if entry_slot == Some(slot_index) {
                    continue;
                }
                entry_slot = Some(slot_index);
            }
            if let Some(definition) =
                condition_registry::find_key(key.timing_policy.opcode, key.timing_policy.type_name)
            {
                let slot = slot_index.and_then(|index| catalog.get(skill_id)?.slots.get(index));
                key = key.with_timing(definition.reaction_timing.resolve_slot(
                    passive_source,
                    slot,
                    definition.key,
                    fight_version,
                ));
            }
            let subscriber = SkillSubscriber {
                owner_uid,
                skill_id,
                slot_index,
                key,
            };
            if !subscribers.contains(&subscriber) {
                subscribers.push(subscriber);
            }
        }
    }
    Ok(())
}

pub(crate) fn for_compiled_skill_event(
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    owner_uid: i64,
    skill_id: i32,
    event: EventKind,
) -> Result<Vec<SkillSubscriber>, SubscriberError> {
    let mut subscribers = Vec::new();
    push_skill_subscribers(
        &mut subscribers,
        owner_uid,
        &[skill_id],
        catalog,
        &[event],
        &|skill_id| {
            let lanes = if event == EventKind::AllyAction {
                catalog.completion_lanes(skill_id)
            } else {
                catalog.compiled_subscription_lanes(skill_id)
            }?;
            Ok(lanes
                .into_iter()
                .map(|(slot, key)| (Some(slot), key))
                .collect())
        },
        false,
        managers.entity.passive_source(owner_uid, skill_id),
        managers.fight_version(),
    )?;
    Ok(subscribers)
}

#[cfg(test)]
pub fn for_round_start_priority(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    priority: i32,
) -> Vec<SkillSubscriber> {
    for_setup_stage(pool, managers, catalog, SetupStage::RoundStart, priority)
        .into_iter()
        .map(|subscriber| SkillSubscriber {
            owner_uid: subscriber.owner_uid,
            skill_id: subscriber.skill_id,
            slot_index: Some(subscriber.slot_index),
            key: SubscriptionKey::new(EventKind::RoundStart, subscriber.key),
        })
        .collect()
}

#[cfg(test)]
pub fn for_setup_stage(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stage: SetupStage,
    priority: i32,
) -> Vec<SetupSubscriber> {
    collect_setup_stages(
        pool,
        managers,
        catalog,
        &[(stage, priority)],
        None,
        |slot, route_stage, stage_priority, team, source| {
            Ok(slot
                .compiled_setup_keys_for_owner(
                    route_stage,
                    stage_priority,
                    managers.fight_version(),
                    team,
                    source,
                )
                .unwrap_or_default())
        },
    )
    .expect("legacy setup opcode lookup is infallible")
}

#[cfg(test)]
pub fn for_compiled_setup_stage(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stage: SetupStage,
    priority: i32,
    round_start_team: Option<i32>,
) -> Result<Vec<SetupSubscriber>, SubscriberError> {
    for_compiled_setup_stages(
        pool,
        managers,
        catalog,
        &[(stage, priority)],
        round_start_team,
    )
}

pub fn for_compiled_setup_stages(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stages: &[(SetupStage, i32)],
    round_start_team: Option<i32>,
) -> Result<Vec<SetupSubscriber>, SubscriberError> {
    collect_setup_stages(
        pool,
        managers,
        catalog,
        stages,
        round_start_team,
        |slot, route_stage, priority, team, source| {
            slot.compiled_setup_keys_for_owner(
                route_stage,
                priority,
                managers.fight_version(),
                team,
                source,
            )
        },
    )
}

fn collect_setup_stages(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stages: &[(SetupStage, i32)],
    round_start_team: Option<i32>,
    mut keys: impl FnMut(
        &SkillEffectSlot,
        SetupStage,
        i32,
        Option<i32>,
        PassiveSourceKind,
    ) -> Result<Vec<DefinitionKey>, RouteError>,
) -> Result<Vec<SetupSubscriber>, SubscriberError> {
    let route_stage = |stage| match stage {
        SetupStage::DefenderArraySync => SetupStage::BuffSync,
        _ => stage,
    };
    let Some(&(primary_stage, _)) = stages.first() else {
        return Ok(Vec::new());
    };
    let split_array_sync = stages
        .iter()
        .any(|&(stage, _)| route_stage(stage) == SetupStage::BuffSync)
        && managers.field.get(2).is_some()
        && managers.fight_version() == FightVersion::V7;
    if !split_array_sync && stages.len() == 1 && primary_stage == SetupStage::DefenderArraySync {
        return Ok(Vec::new());
    }
    let version_seven = managers.fight_version() == FightVersion::V7;
    let opening_entry =
        stages.len() == 1 && primary_stage == SetupStage::EnterFight && version_seven;
    let early = stages.contains(&(
        SetupStage::RoundStart,
        crate::engine::skill::rule::setup_priority::EARLY_ROUND_START,
    ));
    let side_stage = stages.iter().any(|&(stage, _)| {
        matches!(
            stage,
            SetupStage::RoundStartCondition | SetupStage::RoundStartLate
        )
    });
    let opposing_arrays = [1, 2].map(|team| {
        if version_seven && (early || (side_stage && round_start_team == Some(team))) {
            magic_circle::opposing_round_start_skills(team, managers)
        } else {
            None
        }
    });
    let mut skills = Vec::new();
    for entity in subscriber_entities(pool) {
        let mut sources = if split_array_sync || opening_entry {
            entity_skill_sources(entity, pool, managers)
        } else if version_seven {
            setup_skill_owners(entity, pool, managers, catalog, stages)
        } else {
            entity_skill_owners(entity, pool, managers)
        };
        if let Some(team @ (1 | 2)) = pool.team_type(entity.uid)
            && let Some((side_uid, field_id, enemy_skills)) = &opposing_arrays[(team - 1) as usize]
            && !pool.is_assist_boss(entity.uid)
            && managers.hp.current(entity.uid) > 0
        {
            insert_opposing_skills(&mut sources, entity.uid, *side_uid, *field_id, enemy_skills);
        }
        skills.extend(sources);
    }
    let extra_owners = if opening_entry {
        opening_skill_owners(pool, managers)
    } else {
        additional_skill_owners(pool, managers)
    };
    skills.extend(
        extra_owners
            .into_iter()
            .map(|(owner_uid, skill_id, source)| OwnedSkill {
                owner_uid,
                skill_id,
                source: if source == PassiveSourceKind::Tuning {
                    SkillSource::Tuning
                } else {
                    SkillSource::Passive
                },
            }),
    );
    let array_skills = split_array_sync
        .then(|| defender_array_skills(&skills, &pool.defender_action_owner_uids(&managers.hp)));

    let mut subscribers = Vec::new();
    let mut occurrences = std::collections::HashMap::new();
    for skill in skills {
        let (owner_uid, skill_id) = skill.identity();
        let effect = catalog.get(skill_id).ok_or(SubscriberError::MissingSkill {
            owner_uid,
            skill_id,
        })?;
        check_conditions(catalog, skill_id)?;
        let owned_occurrence = if version_seven && skill.source == SkillSource::EntityPassive {
            let next = occurrences.entry((owner_uid, skill_id)).or_insert(0);
            let occurrence = *next;
            *next += 1;
            occurrence
        } else {
            0
        };
        let passive_source = if skill.source == SkillSource::Tuning {
            PassiveSourceKind::Tuning
        } else {
            PassiveSourceKind::Unknown
        };
        for (slot_index, slot) in effect.slots.iter().enumerate() {
            for &(stage, priority) in stages {
                let route_stage = route_stage(stage);
                if let Some(array_skills) = &array_skills
                    && route_stage == SetupStage::BuffSync
                    && array_skills.contains(&(owner_uid, skill_id))
                        != (stage == SetupStage::DefenderArraySync)
                {
                    continue;
                }
                for key in keys(
                    slot,
                    route_stage,
                    priority,
                    pool.team_type(owner_uid),
                    passive_source,
                )
                .map_err(|route| SubscriberError::UncompiledRoute { skill_id, route })?
                {
                    let enemy_array_side_uid = match skill.source {
                        SkillSource::EnemyArray(side_uid) => {
                            match magic_circle::opposing_setup_by_side(key) {
                                Some(by_side) => by_side.then_some(side_uid),
                                None => continue,
                            }
                        }
                        _ => None,
                    };
                    let occurrence =
                        if key == condition_registry::ENTER_FIGHT_KEY || repeats_owned_setup(key) {
                            owned_occurrence
                        } else {
                            0
                        };
                    let subscriber = SetupSubscriber {
                        owner_uid,
                        skill_id,
                        passive_source,
                        occurrence,
                        enemy_array_side_uid,
                        slot_index,
                        stage: route_stage,
                        priority,
                        key,
                    };
                    if !subscribers.contains(&subscriber) {
                        subscribers.push(subscriber);
                    }
                }
            }
        }
    }
    subscribers.sort_by_key(|subscriber| !pool.source_is_attacker(subscriber.owner_uid));
    Ok(subscribers)
}

fn subscriber_entities(pool: &TargetPool) -> impl Iterator<Item = &TargetEntity> {
    pool.entities()
        .filter(|entity| !pool.is_reserve(entity.uid))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SkillSource {
    EntityPassive,
    Passive,
    Tuning,
    Array,
    EnemyArray(i64),
}

struct OwnedSkill {
    owner_uid: i64,
    skill_id: i32,
    source: SkillSource,
}

impl OwnedSkill {
    fn passive(owner_uid: i64, skill_id: i32) -> Self {
        Self {
            owner_uid,
            skill_id,
            source: SkillSource::Passive,
        }
    }

    fn identity(&self) -> (i64, i32) {
        (self.owner_uid, self.skill_id)
    }
}

fn insert_opposing_skills(
    sources: &mut Vec<OwnedSkill>,
    owner_uid: i64,
    side_uid: i64,
    field_id: i32,
    enemy_skills: &[i32],
) {
    let source = SkillSource::EnemyArray(side_uid);
    let mut insert_at = sources
        .iter()
        .position(|skill| skill.source == SkillSource::Passive)
        .unwrap_or(sources.len());
    for &skill_id in enemy_skills {
        if sources
            .iter()
            .any(|skill| skill.identity() == (owner_uid, skill_id))
        {
            tracing::warn!(
                field_id,
                owner_uid = owner_uid,
                skill_id,
                "UnsupportedOpposingArrayOverlap"
            );
            continue;
        }
        sources.insert(
            insert_at,
            OwnedSkill {
                owner_uid,
                skill_id,
                source,
            },
        );
        insert_at += 1;
    }
}

fn defender_array_skills(
    skills: &[OwnedSkill],
    action_owners: &[i64],
) -> std::collections::HashSet<(i64, i32)> {
    let mut selected = skills
        .iter()
        .filter(|skill| {
            skill.source == SkillSource::Array && action_owners.contains(&skill.owner_uid)
        })
        .map(OwnedSkill::identity)
        .collect::<std::collections::HashSet<_>>();
    for skill in skills
        .iter()
        .filter(|skill| skill.source != SkillSource::Array)
    {
        selected.remove(&skill.identity());
    }
    selected
}

fn entity_skill_owners(
    entity: &TargetEntity,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> Vec<OwnedSkill> {
    let mut skills = entity_skill_sources(entity, pool, managers);
    let mut seen = std::collections::HashSet::new();
    skills.retain(|skill| seen.insert(skill.identity()));
    skills
}

fn setup_skill_owners(
    entity: &TargetEntity,
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stages: &[(SetupStage, i32)],
) -> Vec<OwnedSkill> {
    let mut skills = entity_skill_sources(entity, pool, managers);
    let mut seen = std::collections::HashSet::new();
    skills.retain(|skill| {
        seen.insert(skill.identity())
            || (skill.source == SkillSource::EntityPassive
                && catalog.get(skill.skill_id).is_some_and(|effect| {
                    effect.slots.iter().any(|slot| {
                        stages.iter().any(|&(stage, priority)| {
                            slot.setup_keys(stage, priority)
                                .into_iter()
                                .any(repeats_owned_setup)
                        })
                    })
                }))
    });
    skills
}

fn repeats_owned_setup(key: DefinitionKey) -> bool {
    condition_registry::find_key(key.opcode, key.type_name).is_some_and(|definition| {
        definition.setup_multiplicity == condition_registry::SetupMultiplicity::PerOwnedPassiveV7
    })
}

fn entity_skill_sources(
    entity: &TargetEntity,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> Vec<OwnedSkill> {
    let qte_active = managers.qte.is_active();
    let catalog_data = managers.catalog();
    let mut skills = managers
        .entity
        .passive_skills(entity.uid)
        .filter(|_| !managers.passives_disabled(entity.uid))
        .into_iter()
        .flatten()
        .copied()
        .filter(|&skill_id| !qte_active || !catalog_data.is_qte_block(skill_id))
        .map(|skill_id| OwnedSkill {
            owner_uid: entity.uid,
            skill_id,
            source: SkillSource::EntityPassive,
        })
        .collect::<Vec<_>>();
    skills.extend(
        crate::engine::skill::behavior::magic_circle::active_self_skills(
            entity.uid, managers, pool,
        )
        .into_iter()
        .map(|skill_id| OwnedSkill {
            owner_uid: entity.uid,
            skill_id,
            source: SkillSource::Array,
        }),
    );
    skills.extend(
        managers
            .buff
            .passive_skill_links_for(entity.uid)
            .into_iter()
            .map(|link| OwnedSkill::passive(link.owner_uid, link.skill_id)),
    );
    skills
}

#[cfg(test)]
mod tests;
