pub(crate) mod defeating_hit;
mod skill_invocations;

use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent, subscription::ReactionTiming},
    manager::BattleManagers,
    skill::{
        action::{SkillInvocation, SkillRequest},
        buff_act::{
            self,
            registry::{OpeningRoundStartLane, RecurringRoundStart},
        },
        effect::SkillEffectCatalog,
        rule::{SetupStage, output::RuleOp},
        subscriber::{self, BuffActSubscriber, SetupSubscriber, SkillSubscriber, SubscriberError},
        target::{TargetContext, TargetPool, TargetResolver},
    },
};

pub type BuffActDispatch = (
    BuffActSubscriber,
    Result<Option<Vec<buff_act::BuffActRuleOp>>, buff_act::BuffActRuleError>,
);

#[derive(Debug, Default)]
pub struct DispatchBatch {
    pub skills: Vec<(SkillSubscriber, RuleOp)>,
    pub buff_acts: Vec<BuffActDispatch>,
    pub(crate) following: Vec<DispatchBatch>,
}

impl DispatchBatch {
    #[cfg(test)]
    pub(crate) fn passes(&self) -> impl Iterator<Item = &Self> {
        std::iter::once(self).chain(&self.following)
    }

    pub(crate) fn into_passes(self) -> impl Iterator<Item = Self> {
        std::iter::once(Self {
            skills: self.skills,
            buff_acts: self.buff_acts,
            following: Vec::new(),
        })
        .chain(self.following)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundStartBuffLane {
    AllBeforeSettlement,
    BeforeReactionDuration,
    BeforeChannelResolution,
    AfterReactionDuration,
    ChannelResolution,
    AfterSettlement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactionLane {
    Skills,
    BuffActs,
    RoundStart(RoundStartBuffLane),
    Opening(OpeningRoundStartLane),
}

use crate::engine::skill::buff_act::registry::OpeningRoundStart;

impl RoundStartBuffLane {
    fn accepts(self, recurring: RecurringRoundStart, timing: ReactionTiming) -> bool {
        match self {
            Self::AllBeforeSettlement => timing != ReactionTiming::AfterSettlement,
            Self::BeforeReactionDuration => {
                timing != ReactionTiming::AfterSettlement
                    && !matches!(
                        recurring,
                        RecurringRoundStart::AfterReactionDuration
                            | RecurringRoundStart::ChannelResolution
                    )
            }
            Self::BeforeChannelResolution => {
                timing != ReactionTiming::AfterSettlement
                    && recurring != RecurringRoundStart::ChannelResolution
            }
            Self::AfterReactionDuration => {
                timing != ReactionTiming::AfterSettlement
                    && recurring == RecurringRoundStart::AfterReactionDuration
            }
            Self::ChannelResolution => {
                timing != ReactionTiming::AfterSettlement
                    && recurring == RecurringRoundStart::ChannelResolution
            }
            Self::AfterSettlement => timing == ReactionTiming::AfterSettlement,
        }
    }
}

trait OpeningLaneAcceptor {
    fn accepts(
        self,
        opening: OpeningRoundStart,
        effect_time: Option<i32>,
        timing: ReactionTiming,
    ) -> bool;
}

impl OpeningLaneAcceptor for OpeningRoundStartLane {
    fn accepts(
        self,
        opening: OpeningRoundStart,
        effect_time: Option<i32>,
        timing: ReactionTiming,
    ) -> bool {
        timing != ReactionTiming::AfterSettlement && opening.lane_for(effect_time) == Some(self)
    }
}

impl ReactionLane {
    pub(crate) fn accepts_buff_act(
        self,
        opcode: i32,
        type_name: &str,
        effect_time: Option<i32>,
        timing: ReactionTiming,
    ) -> bool {
        let schedule = buff_act::registry::round_start_schedule(opcode, type_name);
        match self {
            Self::Skills => false,
            Self::BuffActs => true,
            Self::RoundStart(lane) => lane.accepts(schedule.recurring, timing),
            Self::Opening(lane) => lane.accepts(schedule.opening, effect_time, timing),
        }
    }

    pub(crate) fn batches_round_start_losses(self) -> bool {
        matches!(
            self,
            Self::RoundStart(
                RoundStartBuffLane::AllBeforeSettlement
                    | RoundStartBuffLane::BeforeReactionDuration
                    | RoundStartBuffLane::BeforeChannelResolution
            ) | Self::Opening(
                OpeningRoundStartLane::HealthSettlement | OpeningRoundStartLane::BeforeSettlement
            )
        )
    }
}

pub(crate) struct DispatchSelection<'a> {
    pub subscribers: &'a subscriber::EventSubscribers,
    pub publication: Option<crate::engine::event::subscription::PublicationPhase>,
    pub completing_skill: Option<(i64, i32)>,
    pub lane: Option<ReactionLane>,
    pub timing: crate::engine::event::subscription::ReactionTiming,
    pub hit_passives_pending: bool,
}

pub(crate) type ReactionMultiplicityKey = (
    i64,
    i32,
    Option<usize>,
    crate::engine::skill::rule::DefinitionKey,
);
pub(crate) type OncePerTargetKey = (
    i64,
    i64,
    crate::engine::skill::rule::DefinitionKey,
    i64,
    i64,
);

pub(crate) struct DispatchMultiplicity<'a> {
    pub once_per_batch_target: &'a mut std::collections::HashSet<OncePerTargetKey>,
    pub once_per_action_target: &'a mut std::collections::HashSet<OncePerTargetKey>,
    pub once_per_event_batch: &'a mut std::collections::HashSet<ReactionMultiplicityKey>,
    pub once_per_action: &'a mut std::collections::HashSet<ReactionMultiplicityKey>,
    pub event_batch_id: u64,
    pub action_path: Option<&'a [usize]>,
    pub paid_assist_grants: &'a [i64],
}

pub(crate) struct DispatchSkillSelection {
    pub owner_skill: (i64, i32),
    pub publication: crate::engine::event::subscription::PublicationPhase,
    pub timing: crate::engine::event::subscription::ReactionTiming,
}

#[cfg(test)]
pub fn dispatch(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: EventKind,
) -> DispatchBatch {
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    outputs(
        subscriber::for_event(pool, managers, catalog, event),
        managers,
        pool,
        catalog,
        &mut determinism,
        None,
        &[],
    )
}

fn outputs(
    subscribers: subscriber::EventSubscribers,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: Option<&BattleEvent>,
    paid_assist_grants: &[i64],
) -> DispatchBatch {
    let skills = skill_invocations::outputs(subscribers.skills, managers, catalog, event);
    let buff_acts = subscribers
        .buff_acts
        .into_iter()
        .filter(|subscriber| buff_act::subscriber_kind(subscriber).is_some())
        .map(|subscriber| {
            let output = buff_act::try_rule_ops(buff_act::registry::RuntimeContext {
                managers,
                pool,
                catalog,
                determinism,
                subscriber: &subscriber,
                event,
                paid_assist_grants,
            });
            (subscriber, output)
        })
        .collect();
    DispatchBatch {
        skills,
        buff_acts,
        following: Vec::new(),
    }
}

fn output_passes(
    subscribers: subscriber::EventSubscribers,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
    paid_assist_grants: &[i64],
) -> DispatchBatch {
    let passes = ordered_subscriber_passes(subscribers, event);
    let mut passes = passes.into_iter().map(|subscribers| {
        outputs(
            subscribers,
            managers,
            pool,
            catalog,
            determinism,
            Some(event),
            paid_assist_grants,
        )
    });
    let mut first = passes.next().unwrap_or_default();
    first.following.extend(passes);
    first
}

fn ordered_subscriber_passes(
    subscribers: subscriber::EventSubscribers,
    event: &BattleEvent,
) -> Vec<subscriber::EventSubscribers> {
    match event {
        BattleEvent::SkillEffectStarted(action) => {
            let (actor_skills, other_skills) = subscribers
                .skills
                .into_iter()
                .partition(|subscriber| subscriber.owner_uid == action.source_uid);
            let (actor_buff_acts, other_buff_acts) = subscribers
                .buff_acts
                .into_iter()
                .partition(|subscriber| subscriber.owner_uid == action.source_uid);
            vec![
                subscriber::EventSubscribers {
                    skills: other_skills,
                    buff_acts: other_buff_acts,
                },
                subscriber::EventSubscribers {
                    skills: actor_skills,
                    buff_acts: actor_buff_acts,
                },
            ]
        }
        BattleEvent::EntityDied(_) => {
            use crate::engine::skill::condition::registry::{
                ReactionFrameSource, ReactionObserverScope, find_key,
            };

            let mut target_skills = Vec::new();
            let mut condition_target_skills = Vec::new();
            let mut broadcast_skills = Vec::new();
            let mut side_skills = Vec::new();
            for subscriber in subscribers.skills {
                let definition = find_key(
                    subscriber.key.definition.opcode,
                    subscriber.key.definition.type_name,
                )
                .expect("compiled death subscriber is registered");
                match (
                    definition.reaction_observer_scope,
                    definition.reaction_frame_source,
                ) {
                    (ReactionObserverScope::EventTarget, _) => target_skills.push(subscriber),
                    (_, ReactionFrameSource::Side) => side_skills.push(subscriber),
                    (ReactionObserverScope::ConditionTarget, _) => {
                        condition_target_skills.push(subscriber);
                    }
                    (ReactionObserverScope::AnySubscriber, ReactionFrameSource::Subscriber) => {
                        broadcast_skills.push(subscriber);
                    }
                }
            }
            vec![
                subscriber::EventSubscribers {
                    skills: target_skills,
                    buff_acts: subscribers.buff_acts,
                },
                subscriber::EventSubscribers {
                    skills: condition_target_skills,
                    buff_acts: Vec::new(),
                },
                subscriber::EventSubscribers {
                    skills: side_skills,
                    buff_acts: Vec::new(),
                },
                subscriber::EventSubscribers {
                    skills: broadcast_skills,
                    buff_acts: Vec::new(),
                },
            ]
        }
        BattleEvent::HealResolved(_) => vec![
            subscriber::EventSubscribers {
                skills: Vec::new(),
                buff_acts: subscribers.buff_acts,
            },
            subscriber::EventSubscribers {
                skills: subscribers.skills,
                buff_acts: Vec::new(),
            },
        ],
        _ => vec![subscribers],
    }
}

#[cfg(test)]
pub fn dispatch_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
) -> Result<DispatchBatch, SubscriberError> {
    subscriber::for_compiled_events(pool, managers, catalog, event.subscription_kinds()).map(
        |subscribers| {
            dispatch_subscribers(subscribers, pool, managers, catalog, determinism, event)
        },
    )
}

pub(crate) fn discover_selected_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    event: &BattleEvent,
    owner_uids: Option<&[i64]>,
) -> Result<subscriber::EventSubscribers, SubscriberError> {
    if let BattleEvent::SkillEffectsPrepared(action) = event {
        let mut subscribers = if owner_uids.is_none_or(|owners| owners.contains(&action.source_uid))
        {
            subscriber::for_compiled_owner_skill_event(
                pool,
                managers,
                catalog,
                EventKind::SkillEffectsPrepared,
                action.source_uid,
            )?
        } else {
            subscriber::EventSubscribers::default()
        };
        if managers.buff.observes(EventKind::SkillEffectsPrepared) {
            subscribers.buff_acts =
                subscriber::for_active_buffs(managers, EventKind::SkillEffectsPrepared);
            if let Some(owners) = owner_uids {
                subscribers
                    .buff_acts
                    .retain(|subscriber| owners.contains(&subscriber.owner_uid));
            }
        }
        return Ok(subscribers);
    }

    let mut subscribers = if let Some(owner_uids) = owner_uids {
        subscriber::for_compiled_owner_events(
            pool,
            managers,
            catalog,
            event.subscription_kinds(),
            owner_uids,
        )
    } else {
        subscriber::for_compiled_events(pool, managers, catalog, event.subscription_kinds())
    }?;
    if let Some(owners) = owner_uids {
        subscribers
            .buff_acts
            .extend(defeating_hit::excluded_receipts(managers, event, owners));
    }
    if awaits_defender_entry_activation(event, managers, pool) {
        subscribers.skills.retain(|subscriber| {
            let key = subscriber.key.definition;
            !crate::engine::skill::condition::registry::find_key(key.opcode, key.type_name)
                .is_some_and(|definition| definition.defers_defender_entry())
        });
    }
    Ok(subscribers)
}

fn awaits_defender_entry_activation(
    event: &BattleEvent,
    managers: &BattleManagers,
    pool: &TargetPool,
) -> bool {
    let (target_uid, defers) = match event {
        BattleEvent::EntityEntered {
            target_uid,
            entry: crate::engine::event::payload::EntityEntry::Reserve,
        } => (
            *target_uid,
            managers.fight_version() == crate::engine::fight::versions::FightVersion::V7,
        ),
        BattleEvent::EntityTransformed { target_uid, .. } => (
            *target_uid,
            managers.entity.defender_entry_window()
                == crate::engine::manager::entity::DefenderEntryWindow::Deferred,
        ),
        _ => return false,
    };
    defers
        && pool
            .team_type(target_uid)
            .is_some_and(|team| crate::engine::fight::rules::Side::Defender.is(team))
}

pub(crate) fn dispatch_selected_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
    selection: DispatchSelection<'_>,
    multiplicity: Option<&mut DispatchMultiplicity<'_>>,
) -> Result<DispatchBatch, SubscriberError> {
    let mut subscribers = selection.subscribers.clone();
    if let Some(publication) = selection.publication {
        let released_target_hit = matches!(selection.lane, Some(ReactionLane::Skills))
            && selection.hit_passives_pending
            && matches!(event, BattleEvent::Hit(_));
        retain_publication(
            &mut subscribers,
            publication,
            released_target_hit,
            |subscriber| {
                crate::engine::skill::condition::registry::publication::phase(
                    subscriber, event, managers, catalog,
                )
            },
        );
    }
    if let Some((owner_uid, skill_id)) = selection.completing_skill
        && subscribers
            .skills
            .iter()
            .any(|subscriber| (subscriber.owner_uid, subscriber.skill_id) == (owner_uid, skill_id))
    {
        let owned = catalog
            .completion_lanes(skill_id)
            .map_err(|route| SubscriberError::UncompiledRoute { skill_id, route })?;
        subscribers.skills.retain(|subscriber| {
            (subscriber.owner_uid, subscriber.skill_id) != (owner_uid, skill_id)
                || !owned
                    .iter()
                    .any(|(index, _)| subscriber.slot_index == Some(*index))
        });
    }
    retain_reaction_lane(&mut subscribers, selection.lane);
    retain_reaction_timing(
        &mut subscribers,
        selection.timing,
        event,
        matches!(selection.lane, Some(ReactionLane::Skills)),
        selection.hit_passives_pending,
    );
    Ok(if let Some(multiplicity) = multiplicity {
        dispatch_subscribers_with_multiplicity(
            subscribers,
            pool,
            managers,
            catalog,
            determinism,
            event,
            multiplicity,
        )
    } else {
        dispatch_subscribers(subscribers, pool, managers, catalog, determinism, event)
    })
}

pub(crate) fn dispatch_selected_skill_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
    selection: DispatchSkillSelection,
) -> Result<DispatchBatch, SubscriberError> {
    let (owner_uid, skill_id) = selection.owner_skill;
    let mut skills = Vec::new();
    for event_kind in event.subscription_kinds() {
        for subscriber in subscriber::for_compiled_skill_event(
            managers, catalog, owner_uid, skill_id, event_kind,
        )? {
            if !skills.contains(&subscriber) {
                skills.push(subscriber);
            }
        }
    }
    let mut subscribers = subscriber::EventSubscribers {
        skills,
        buff_acts: Vec::new(),
    };
    if let BattleEvent::AllyAction(action) = event {
        subscribers.skills.retain(|subscriber| {
            (subscriber.owner_uid, subscriber.skill_id) == (action.source_uid, action.skill_id)
                && action.mode.completes_action()
        });
    } else {
        retain_publication(
            &mut subscribers,
            selection.publication,
            false,
            |subscriber| {
                crate::engine::skill::condition::registry::publication::phase(
                    subscriber, event, managers, catalog,
                )
            },
        );
    }
    retain_reaction_timing(&mut subscribers, selection.timing, event, false, false);
    Ok(dispatch_subscribers(
        subscribers,
        pool,
        managers,
        catalog,
        determinism,
        event,
    ))
}

fn dispatch_subscribers(
    mut subscribers: subscriber::EventSubscribers,
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
) -> DispatchBatch {
    retain_observing_subscribers(
        &mut subscribers,
        pool,
        managers,
        catalog,
        determinism,
        event,
    );
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Event) {
        eprintln!(
            "event {event:?} skills={:?} buff_acts={:?}",
            subscribers
                .skills
                .iter()
                .map(|subscriber| (
                    subscriber.owner_uid,
                    subscriber.skill_id,
                    subscriber.key.definition.opcode
                ))
                .collect::<Vec<_>>(),
            subscribers
                .buff_acts
                .iter()
                .map(|subscriber| (subscriber.owner_uid, subscriber.buff_id))
                .collect::<Vec<_>>(),
        );
    }
    output_passes(
        subscribers,
        managers,
        pool,
        catalog,
        determinism,
        event,
        &[],
    )
}

fn dispatch_subscribers_with_multiplicity(
    mut subscribers: subscriber::EventSubscribers,
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
    multiplicity: &mut DispatchMultiplicity<'_>,
) -> DispatchBatch {
    retain_observing_subscribers(
        &mut subscribers,
        pool,
        managers,
        catalog,
        determinism,
        event,
    );
    subscribers.skills.retain(|subscriber| {
        let Some(definition) = crate::engine::skill::condition::registry::find_key(
            subscriber.key.multiplicity_policy.opcode,
            subscriber.key.multiplicity_policy.type_name,
        ) else {
            return true;
        };
        let key = (
            subscriber.owner_uid,
            subscriber.skill_id,
            subscriber.slot_index,
            subscriber.key.definition,
        );
        match definition.reaction_multiplicity {
            crate::engine::skill::condition::registry::ReactionMultiplicity::PerEvent => true,
            crate::engine::skill::condition::registry::ReactionMultiplicity::OncePerEventBatch => {
                !multiplicity.once_per_event_batch.contains(&key)
            }
            crate::engine::skill::condition::registry::ReactionMultiplicity::OncePerAction => {
                !multiplicity.once_per_action.contains(&key)
            }
        }
    });
    let paid_assist_grants = multiplicity.paid_assist_grants;
    let BattleEvent::Hit(hit) = event else {
        return output_passes(
            subscribers,
            managers,
            pool,
            catalog,
            determinism,
            event,
            paid_assist_grants,
        );
    };
    let claim = |subscriber: &BuffActSubscriber| {
        use buff_act::registry::RuntimeEventMultiplicity;
        let policy =
            buff_act::registry::find(subscriber.key.definition.opcode, &subscriber.act_type)
                .map_or(RuntimeEventMultiplicity::EveryEvent, |definition| {
                    definition.runtime.subscription.event_multiplicity
                });
        let key = (
            subscriber.owner_uid,
            subscriber.buff_uid,
            subscriber.key.definition,
            hit.source_uid,
            hit.target_uid,
        );
        (policy, key)
    };
    use buff_act::registry::RuntimeEventMultiplicity;
    subscribers
        .buff_acts
        .retain(|subscriber| match claim(subscriber) {
            (RuntimeEventMultiplicity::EveryEvent, _) => true,
            (RuntimeEventMultiplicity::OncePerActionTarget, key) => {
                !multiplicity.once_per_action_target.contains(&key)
            }
            (RuntimeEventMultiplicity::OncePerBatchTarget, key) => {
                multiplicity.once_per_batch_target.insert(key)
            }
        });
    let mut batch = output_passes(
        subscribers,
        managers,
        pool,
        catalog,
        determinism,
        event,
        paid_assist_grants,
    );
    let claims = &mut multiplicity.once_per_action_target;
    for dispatches in std::iter::once(&mut batch.buff_acts)
        .chain(batch.following.iter_mut().map(|pass| &mut pass.buff_acts))
    {
        dispatches.retain(|(subscriber, output)| {
            matches!(output, Ok(Some(ops)) if !ops.is_empty())
                .then(|| claim(subscriber))
                .is_none_or(|(policy, key)| {
                    policy != RuntimeEventMultiplicity::OncePerActionTarget || claims.insert(key)
                })
        });
    }
    batch
}

fn retain_observing_subscribers(
    subscribers: &mut subscriber::EventSubscribers,
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
) {
    subscribers.skills.retain(|subscriber| {
        crate::engine::skill::condition::registry::find_key(
            subscriber.key.definition.opcode,
            subscriber.key.definition.type_name,
        )
        .is_none_or(|definition| {
            definition.reaction_observer_scope
                != crate::engine::skill::condition::registry::ReactionObserverScope::EventTarget
                || event.target_uid() == Some(subscriber.owner_uid)
        })
    });
    if let Some(action) = event.skill_action_event() {
        subscribers.skills.retain(|subscriber| {
            skill_subscriber_observes_action(pool, subscriber, action)
                && (subscriber.key.event != EventKind::SkillAction
                    || subscriber.key.phase == Some(action.phase)
                    || (subscriber.key.phase.is_none()
                        && action.phase == crate::engine::skill::action::SkillPhase::AfterHit))
        });
        subscribers.buff_acts.retain(|subscriber| {
            let observes_actor = match buff_act::registry::runtime_actor_scope(
                subscriber.key.definition.opcode,
                &subscriber.act_type,
            ) {
                buff_act::registry::RuntimeActorScope::Owner => {
                    subscriber.owner_uid == action.source_uid
                }
                buff_act::registry::RuntimeActorScope::Team => {
                    pool.source_is_attacker(subscriber.owner_uid)
                        == pool.source_is_attacker(action.source_uid)
                }
                buff_act::registry::RuntimeActorScope::OpposingTeam => {
                    pool.source_is_attacker(subscriber.owner_uid)
                        != pool.source_is_attacker(action.source_uid)
                }
                buff_act::registry::RuntimeActorScope::OwnerOrTarget => {
                    subscriber.owner_uid == action.source_uid
                        || action.target_uids.contains(&subscriber.owner_uid)
                }
            };
            observes_actor
                && subscriber
                    .key
                    .phase
                    .is_none_or(|phase| phase == action.phase)
        });
    }
    if let BattleEvent::AllyAction(action) = event {
        let attacker = pool.source_is_attacker(action.source_uid);
        subscribers.skills.retain(|subscriber| {
            if subscriber.key.event == EventKind::SkillCast {
                subscriber.owner_uid == action.source_uid
            } else {
                skill_subscriber_observes_completed_action(
                    pool, managers, catalog, subscriber, action,
                )
            }
        });
        let team = if attacker { 1 } else { 2 };
        subscribers.buff_acts.retain(|subscriber| {
            if subscriber.key.event == EventKind::SkillCast {
                subscriber.owner_uid == action.source_uid
            } else {
                match buff_act::registry::runtime_team_scope(
                    subscriber.key.definition.opcode,
                    &subscriber.act_type,
                ) {
                    buff_act::registry::RuntimeTeamScope::Same => subscriber.team_type == team,
                    buff_act::registry::RuntimeTeamScope::Opposing => subscriber.team_type != team,
                    buff_act::registry::RuntimeTeamScope::Any => true,
                }
            }
        });
    }
    if let BattleEvent::BuffFeatureTriggered(trigger) = event {
        subscribers
            .skills
            .retain(|subscriber| subscriber.owner_uid == trigger.owner_uid);
        subscribers
            .buff_acts
            .retain(|subscriber| subscriber.owner_uid == trigger.owner_uid);
    }
    if let BattleEvent::QteRoundEnter { team_type } | BattleEvent::QteRoundExit { team_type } =
        event
    {
        let is_attacker = *team_type == 1;
        subscribers
            .skills
            .retain(|subscriber| pool.source_is_attacker(subscriber.owner_uid) == is_attacker);
        subscribers
            .buff_acts
            .retain(|subscriber| subscriber.team_type == *team_type);
    }
    if let BattleEvent::EntityTransformed { target_uid, .. } = event {
        subscribers
            .skills
            .retain(|subscriber| subscriber.owner_uid == *target_uid);
        subscribers
            .buff_acts
            .retain(|subscriber| subscriber.owner_uid == *target_uid);
    }
    // V6 wave entry preserves passive declaration order. V7 reactivates
    // battle-start effects before entry effects, including on reserve promotion.
    let staged_entry = managers.fight_version() == crate::engine::fight::versions::FightVersion::V7
        && matches!(
            event,
            BattleEvent::EntityEntered {
                entry: crate::engine::event::payload::EntityEntry::Reserve
                    | crate::engine::event::payload::EntityEntry::Wave,
                ..
            }
        );
    if staged_entry || matches!(event, BattleEvent::EntityTransformed { .. }) {
        subscribers.skills.sort_by_key(|subscriber| {
            crate::engine::skill::condition::registry::find_key(
                subscriber.key.definition.opcode,
                subscriber.key.definition.type_name,
            )
            .map_or((u8::MAX, i32::MAX), |definition| {
                definition.entry_setup_order()
            })
        });
    }
    if let BattleEvent::EntityDied(death) = event {
        subscribers.skills.retain(|subscriber| {
            let Some(definition) = crate::engine::skill::condition::registry::find_key(
                subscriber.key.definition.opcode,
                subscriber.key.definition.type_name,
            ) else {
                return true;
            };
            match definition.reaction_observer_scope {
                crate::engine::skill::condition::registry::ReactionObserverScope::AnySubscriber => {
                    true
                }
                crate::engine::skill::condition::registry::ReactionObserverScope::EventTarget => {
                    subscriber.owner_uid == death.target_uid
                }
                crate::engine::skill::condition::registry::ReactionObserverScope::ConditionTarget => {
                    let slot_index = subscriber
                        .slot_index
                        .expect("compiled death subscriber has a condition slot");
                    let slot = catalog
                        .get(subscriber.skill_id)
                        .and_then(|effect| effect.slots.get(slot_index))
                        .expect("compiled death subscriber references an existing effect slot");
                    let mut observer_determinism = determinism.clone();
                    TargetResolver::resolve(
                        &slot.condition_target,
                        subscriber.skill_id,
                        subscriber.owner_uid,
                        pool,
                        &mut observer_determinism,
                        Some(managers),
                        TargetContext {
                            runtime_target_uid: death.target_uid,
                            event_source_uid: death.source_uid,
                            ..Default::default()
                        },
                    )
                    .contains(&death.target_uid)
                }
            }
        });
        subscribers
            .buff_acts
            .retain(|subscriber| subscriber.owner_uid == death.target_uid);
    }
}

fn skill_subscriber_observes_action(
    pool: &TargetPool,
    subscriber: &SkillSubscriber,
    action: &crate::engine::skill::action::SkillActionEvent,
) -> bool {
    match crate::engine::skill::condition::registry::find_key(
        subscriber.key.definition.opcode,
        subscriber.key.definition.type_name,
    )
    .map(|definition| definition.skill_action_observer)
    .unwrap_or_default()
    {
        crate::engine::skill::condition::registry::SkillActionObserver::Actor => {
            subscriber.owner_uid == action.source_uid
        }
        crate::engine::skill::condition::registry::SkillActionObserver::AttackTarget => {
            action.is_attack && action.target_uids.contains(&subscriber.owner_uid)
        }
        crate::engine::skill::condition::registry::SkillActionObserver::OpposingTarget => {
            pool.source_is_attacker(subscriber.owner_uid)
                != pool.source_is_attacker(action.source_uid)
                && action.target_uids.contains(&subscriber.owner_uid)
        }
        crate::engine::skill::condition::registry::SkillActionObserver::Team => {
            pool.source_is_attacker(subscriber.owner_uid)
                == pool.source_is_attacker(action.source_uid)
        }
        crate::engine::skill::condition::registry::SkillActionObserver::OpposingTeam => {
            pool.source_is_attacker(subscriber.owner_uid)
                != pool.source_is_attacker(action.source_uid)
        }
    }
}

fn skill_subscriber_observes_completed_action(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    subscriber: &SkillSubscriber,
    action: &crate::engine::skill::action::ActionEvent,
) -> bool {
    if subscriber.key.event == EventKind::AllyAction
        && let Some(slot) = subscriber
            .slot_index
            .and_then(|index| catalog.get(subscriber.skill_id)?.slots.get(index))
        && crate::engine::skill::behavior::registry::find(&slot.behavior)
            .is_some_and(|definition| definition.completed_action_actor_only)
    {
        if subscriber.owner_uid != action.source_uid {
            return false;
        }
        let mut context = TargetContext::default();
        action.apply_context(&mut context);
        return crate::engine::skill::condition::conditions_match(
            &slot.conditions,
            subscriber.owner_uid,
            &[subscriber.owner_uid],
            Some(managers),
            pool,
            context,
        );
    }
    let same_team =
        pool.source_is_attacker(subscriber.owner_uid) == pool.source_is_attacker(action.source_uid);
    match crate::engine::skill::condition::registry::find_key(
        subscriber.key.definition.opcode,
        subscriber.key.definition.type_name,
    )
    .map(|definition| definition.skill_action_observer)
    .unwrap_or_default()
    {
        crate::engine::skill::condition::registry::SkillActionObserver::OpposingTeam => !same_team,
        _ => same_team,
    }
}

pub fn dispatch_owner_event(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    event: &BattleEvent,
    owner_uids: &[i64],
) -> Result<DispatchBatch, SubscriberError> {
    discover_selected_event(pool, managers, catalog, event, Some(owner_uids)).map(|subscribers| {
        dispatch_subscribers(subscribers, pool, managers, catalog, determinism, event)
    })
}

fn retain_publication(
    subscribers: &mut subscriber::EventSubscribers,
    publication: crate::engine::event::subscription::PublicationPhase,
    released_target_hit: bool,
    subscriber_phase: impl Fn(&SkillSubscriber) -> crate::engine::event::subscription::PublicationPhase,
) {
    use crate::engine::event::subscription::{PublicationPhase, ReactionTiming};

    subscribers.skills.retain(|subscriber| {
        if subscriber.key.timing == ReactionTiming::ReleasedTargetHit {
            return released_target_hit == (publication == PublicationPhase::BeforePublish);
        }
        match publication {
            PublicationPhase::BeforePublish => {
                subscriber.key.timing == ReactionTiming::Immediate
                    && subscriber_phase(subscriber) == PublicationPhase::BeforePublish
            }
            PublicationPhase::AfterEachHit => {
                subscriber.key.timing == ReactionTiming::Immediate
                    && subscriber_phase(subscriber) == PublicationPhase::AfterEachHit
            }
            PublicationPhase::AfterPublish => {
                subscriber.key.timing != ReactionTiming::Immediate
                    || subscriber_phase(subscriber) == PublicationPhase::AfterPublish
            }
        }
    });
    subscribers
        .buff_acts
        .retain(|subscriber| subscriber.key.publication == publication);
}

fn retain_reaction_lane(
    subscribers: &mut subscriber::EventSubscribers,
    lane: Option<ReactionLane>,
) {
    let Some(lane) = lane else {
        return;
    };
    if lane != ReactionLane::Skills {
        subscribers.skills.clear();
    }
    subscribers.buff_acts.retain(|subscriber| {
        lane.accepts_buff_act(
            subscriber.key.definition.opcode,
            &subscriber.act_type,
            Some(subscriber.effect_time),
            subscriber.key.timing,
        )
    });
}

fn retain_reaction_timing(
    subscribers: &mut subscriber::EventSubscribers,
    timing: crate::engine::event::subscription::ReactionTiming,
    event: &BattleEvent,
    delay_shared_hit: bool,
    hit_passives_pending: bool,
) {
    use crate::engine::event::subscription::ReactionTiming;

    let shared_hit =
        delay_shared_hit && matches!(event, BattleEvent::Hit(hit) if hit.share_count > 0);
    let selected = |declared| match declared {
        ReactionTiming::ReleasedTargetHit if hit_passives_pending => {
            timing == ReactionTiming::Immediate
        }
        ReactionTiming::AfterSharedHit | ReactionTiming::ReleasedTargetHit if shared_hit => {
            timing == ReactionTiming::AfterSharedHit
        }
        ReactionTiming::AfterSharedHit | ReactionTiming::ReleasedTargetHit => {
            timing == ReactionTiming::Immediate
        }
        ReactionTiming::AfterHitPassives if hit_passives_pending => {
            timing == ReactionTiming::BeforeAfterHitObservers
        }
        ReactionTiming::AfterHitPassives => timing == ReactionTiming::Immediate,
        declared => declared == timing,
    };
    subscribers
        .skills
        .retain(|subscriber| selected(subscriber.key.timing));
    subscribers
        .buff_acts
        .retain(|subscriber| selected(subscriber.key.timing));
}

#[cfg(test)]
pub fn dispatch_setup(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stage: SetupStage,
    priority: i32,
) -> Vec<(SetupSubscriber, RuleOp)> {
    setup_outputs(subscriber::for_setup_stage(
        pool, managers, catalog, stage, priority,
    ))
}

#[cfg(test)]
pub fn dispatch_compiled_setup(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stage: SetupStage,
    priority: i32,
    round_start_team: Option<i32>,
) -> Result<Vec<(SetupSubscriber, RuleOp)>, SubscriberError> {
    dispatch_compiled_setup_stages(
        pool,
        managers,
        catalog,
        &[(stage, priority)],
        round_start_team,
    )
}

pub fn dispatch_compiled_setup_stages(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stages: &[(SetupStage, i32)],
    round_start_team: Option<i32>,
) -> Result<Vec<(SetupSubscriber, RuleOp)>, SubscriberError> {
    subscriber::for_compiled_setup_stages(pool, managers, catalog, stages, round_start_team)
        .map(compiled_setup_outputs)
}

pub fn dispatch_buff_act_setup(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    stage: SetupStage,
    priority: i32,
    defender_start_round: Option<i32>,
) -> Vec<(subscriber::BuffActSetupSubscriber, Option<Vec<RuleOp>>)> {
    subscriber::buff_acts_for_setup_stage(managers, stage, priority)
        .into_iter()
        .map(|subscriber| {
            let ops = buff_act::setup_rule_ops(
                pool,
                managers,
                catalog,
                &subscriber,
                defender_start_round,
            );
            (subscriber, ops)
        })
        .collect()
}

fn compiled_setup_outputs(subscribers: Vec<SetupSubscriber>) -> Vec<(SetupSubscriber, RuleOp)> {
    subscribers
        .into_iter()
        .map(|subscriber| {
            let plan = SkillRequest {
                source_uid: subscriber.owner_uid,
                skill_id: subscriber.skill_id,
            };
            (
                subscriber,
                RuleOp::Skill(SkillInvocation {
                    plan,
                    condition_key: Some(subscriber.key),
                    condition_slots: Some(subscriber.slot_index).into(),
                    passive_source: subscriber.passive_source,
                    ..plan.into()
                }),
            )
        })
        .collect()
}

#[cfg(test)]
fn setup_outputs(subscribers: Vec<SetupSubscriber>) -> Vec<(SetupSubscriber, RuleOp)> {
    subscribers
        .into_iter()
        .map(|subscriber| {
            let plan = SkillRequest {
                source_uid: subscriber.owner_uid,
                skill_id: subscriber.skill_id,
            };
            let output = RuleOp::Skill(SkillInvocation {
                plan,
                condition_key: Some(subscriber.key),
                condition_slots: Some(subscriber.slot_index).into(),
                passive_source: subscriber.passive_source,
                ..plan.into()
            });
            (subscriber, output)
        })
        .collect()
}

#[cfg(test)]
mod tests;
