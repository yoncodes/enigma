use super::*;

#[derive(Clone, Copy)]
pub(in crate::engine::runtime::drain) struct ReactionFrame<'a> {
    pub event: &'a BattleEvent,
    pub parent_path: Option<&'a [usize]>,
    pub reuse_path: Option<&'a [usize]>,
    pub action_path: Option<&'a [usize]>,
    pub reentry_skill: Option<(i64, i32, Option<i64>)>,
    pub current_skill_target: Option<i64>,
    pub ancestor_reactive_skills: &'a [(i64, i32)],
}

impl<'a> ReactionFrame<'a> {
    pub(in crate::engine::runtime::drain) fn for_event(event: &'a BattleEvent) -> Self {
        Self {
            event,
            parent_path: None,
            reuse_path: None,
            action_path: None,
            reentry_skill: None,
            current_skill_target: None,
            ancestor_reactive_skills: &[],
        }
    }
}

pub(in crate::engine::runtime::drain) fn queued_reactions(
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    dispatched: dispatcher::DispatchBatch,
    frame: ReactionFrame<'_>,
    reaction_scope: Option<(u64, Option<Vec<usize>>)>,
) -> Result<Vec<QueuedOp>, DrainError> {
    let mut reactions = Vec::new();
    for pass in dispatched.into_passes() {
        reactions.extend(queued_reaction_pass(
            pool,
            catalog,
            pass,
            frame,
            reaction_scope.clone(),
        )?);
    }
    Ok(reactions)
}

fn queued_reaction_pass(
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    dispatched: dispatcher::DispatchBatch,
    frame: ReactionFrame<'_>,
    reaction_scope: Option<(u64, Option<Vec<usize>>)>,
) -> Result<Vec<QueuedOp>, DrainError> {
    let ReactionFrame {
        event,
        parent_path,
        reuse_path,
        action_path,
        reentry_skill,
        current_skill_target,
        ..
    } = frame;
    let mut skill_groups = HashMap::<(i64, i32, i32), Rc<RefCell<Option<FramePath>>>>::new();
    let mut independent_skill_groups = HashMap::<(i64, i32), Rc<RefCell<Option<FramePath>>>>::new();
    let mut shared_independent_wrappers = HashMap::<i64, Rc<RefCell<Option<FramePath>>>>::new();
    let shared_independent_root = Rc::new(RefCell::new(None));
    let skills = dispatched
        .skills
        .into_iter()
        .map(|(subscriber, op)| {
            let definition = crate::engine::skill::condition::registry::find_key(
                subscriber.key.definition.opcode,
                subscriber.key.definition.type_name,
            )
            .ok_or_else(|| {
                DrainError::Subscriber(
                    crate::engine::skill::subscriber::SubscriberError::UncompiledRoute {
                        skill_id: subscriber.skill_id,
                        route:
                            crate::engine::skill::rule::route::RouteError::UnregisteredExactKey {
                                opcode: subscriber.key.definition.opcode,
                                type_name: subscriber.key.definition.type_name.to_owned(),
                            },
                    },
                )
            })?;
            let multiplicity_policy = crate::engine::skill::condition::registry::find_key(
                subscriber.key.multiplicity_policy.opcode,
                subscriber.key.multiplicity_policy.type_name,
            )
            .ok_or_else(|| {
                DrainError::Subscriber(
                    crate::engine::skill::subscriber::SubscriberError::UncompiledRoute {
                        skill_id: subscriber.skill_id,
                        route:
                            crate::engine::skill::rule::route::RouteError::UnregisteredExactKey {
                                opcode: subscriber.key.multiplicity_policy.opcode,
                                type_name: subscriber.key.multiplicity_policy.type_name.to_owned(),
                            },
                    },
                )
            })?;
            Ok((subscriber, op, definition, multiplicity_policy))
        })
        .collect::<Result<Vec<_>, DrainError>>()?;
    let mut reactions = skills
        .into_iter()
        .map(|(subscriber, mut op, definition, multiplicity_policy)| {
            if multiplicity_policy.reaction_multiplicity
                != crate::engine::skill::condition::registry::ReactionMultiplicity::PerEvent
                && let RuleOp::Skill(invocation) = &mut op
                && let Some((batch_id, action_path)) = &reaction_scope
            {
                invocation.reaction_batch_id = Some(*batch_id);
                invocation.reaction_action_path = action_path.clone();
            }
            let slot = subscriber.slot_index.and_then(|slot_index| {
                catalog
                    .get(subscriber.skill_id)
                    .and_then(|effect| effect.slots.get(slot_index))
            });
            let behavior = slot
                .and_then(|slot| crate::engine::skill::behavior::registry::find(&slot.behavior));
            let frame_source_uid = match definition.reaction_frame_source {
                crate::engine::skill::condition::registry::ReactionFrameSource::Subscriber => {
                    subscriber.owner_uid
                }
                crate::engine::skill::condition::registry::ReactionFrameSource::Side => {
                    match pool.team_type(subscriber.owner_uid) {
                        Some(1) => crate::engine::fight::rules::ATTACKER_SIDE_UID,
                        Some(2) => crate::engine::fight::rules::DEFENDER_SIDE_UID,
                        _ => return Err(DrainError::MissingReactionSide(subscriber.owner_uid)),
                    }
                }
            };
            let reentry_target = reentry_skill.and_then(|(owner_uid, skill_id, target_uid)| {
                (owner_uid == subscriber.owner_uid && skill_id == subscriber.skill_id)
                    .then_some(target_uid)
                    .flatten()
            });
            let reenters_current_skill = reentry_skill.is_some_and(|(owner_uid, skill_id, _)| {
                owner_uid == subscriber.owner_uid && skill_id == subscriber.skill_id
            });
            let frame_scope = if reenters_current_skill
                && matches!(event, BattleEvent::AllyAction(_))
                && behavior.is_some_and(|behavior| {
                    behavior.active_completion_key() == Some(subscriber.key.definition)
                }) {
                crate::engine::skill::condition::registry::ReactionFrameScope::Causing
            } else {
                behavior
                    .and_then(|behavior| behavior.reaction_scope(subscriber.key.definition))
                    .unwrap_or(definition.reaction_frame_scope)
            };
            let (frame_path, parent_path) = match frame_scope {
                crate::engine::skill::condition::registry::ReactionFrameScope::Causing => {
                    (reuse_path.or(parent_path).map(|path| path.to_vec()), None)
                }
                crate::engine::skill::condition::registry::ReactionFrameScope::EventSibling
                    if matches!(
                        event,
                        BattleEvent::EntityTransformed {
                            entry: crate::engine::event::payload::TransformEntry::WithinTransform,
                            ..
                        }
                    ) =>
                {
                    (None, reuse_path.or(parent_path).map(|path| path.to_vec()))
                }
                crate::engine::skill::condition::registry::ReactionFrameScope::EventSibling => {
                    let parent = reuse_path
                        .or(parent_path)
                        .and_then(|path| (path.len() > 1).then(|| path[..path.len() - 1].to_vec()));
                    (None, parent)
                }
                crate::engine::skill::condition::registry::ReactionFrameScope::Independent
                | crate::engine::skill::condition::registry::ReactionFrameScope::SharedIndependent => (None, None),
                crate::engine::skill::condition::registry::ReactionFrameScope::Subscriber
                    if reenters_current_skill =>
                {
                    let parent = reuse_path
                        .and_then(|path| (path.len() > 1).then(|| path[..path.len() - 1].to_vec()));
                    (None, parent)
                }
                crate::engine::skill::condition::registry::ReactionFrameScope::Subscriber => {
                    (None, parent_path.map(|path| path.to_vec()))
                }
            };
            let frame_group = matches!(
                frame_scope,
                crate::engine::skill::condition::registry::ReactionFrameScope::Causing
                    | crate::engine::skill::condition::registry::ReactionFrameScope::EventSibling
                    | crate::engine::skill::condition::registry::ReactionFrameScope::Subscriber
            )
            .then(|| {
                let occurrence = match &op {
                    RuleOp::Skill(invocation) => invocation.reaction_occurrence,
                    _ => 0,
                };
                skill_groups
                    .entry((frame_source_uid, subscriber.skill_id, occurrence))
                    .or_default()
                    .clone()
            });
            let frame_target = behavior
                .and_then(|behavior| behavior.reaction_target(definition.key))
                .unwrap_or_else(|| definition.reaction_frame_target.for_slot(slot));
            let mut context =
                SubscriberContext::for_skill(subscriber.owner_uid, subscriber.skill_id);
            context.field_level = super::super::field_level::grant_scope(
                definition.key,
                event,
                parent_path.as_deref(),
            );
            Ok(QueuedOp {
                op,
                trigger: SkillOpTrigger::Event(event.clone()),
                skill_execution: None,
                frame_path,
                parent_path,
                frame_group,
                independent_parent_group: match frame_scope {
                    crate::engine::skill::condition::registry::ReactionFrameScope::Independent => Some(IndependentParent::PerSkill(
                        independent_skill_groups
                            .entry((subscriber.owner_uid, subscriber.skill_id))
                            .or_default()
                            .clone(),
                    )),
                    crate::engine::skill::condition::registry::ReactionFrameScope::SharedIndependent => Some(IndependentParent::SharedRoot {
                        root: shared_independent_root.clone(),
                        wrapper: shared_independent_wrappers
                            .entry(subscriber.owner_uid)
                            .or_default()
                            .clone(),
                    }),
                    _ => None,
                },
                frame_owner: Some(FrameOwner::Skill {
                    source_uid: frame_source_uid,
                    skill_id: subscriber.skill_id,
                    card_index: 0,
                    target_uid: reaction_skill_target(
                        pool,
                        event,
                        subscriber.owner_uid,
                        frame_target,
                        current_skill_target,
                    )
                    .or(reentry_target),
                }),
                subscriber: Some(context),
                caster_frame: None,
            })
        })
        .collect::<Result<Vec<_>, DrainError>>()?;
    let mut instance_groups = std::collections::HashMap::new();
    for (subscriber, ops) in &dispatched.buff_acts {
        if let Ok(Some(ops)) = ops
            && ops.iter().any(|op| {
                op.frame_owner == crate::engine::skill::buff_act::BuffActFrameOwner::Instance
            })
        {
            let (count, group) = instance_groups
                .entry((subscriber.owner_uid, subscriber.buff_uid))
                .or_insert((0usize, None));
            *count += 1;
            if *count > 1 {
                group.get_or_insert_with(|| Rc::new(RefCell::new(None)));
            }
        }
    }
    for (subscriber, ops) in dispatched.buff_acts {
        let ops = ops?.ok_or(DrainError::MissingBuffActOp(
            subscriber.key.definition.opcode,
        ))?;
        let key = required_buff_act_definition(
            Some(subscriber.key.definition.opcode),
            &subscriber.act_type,
        )?
        .key;
        let frame_group = Rc::new(RefCell::new(None));
        let independent_parent_group = Rc::new(RefCell::new(None));
        reactions.extend(ops.into_iter().map(|scoped| {
            use crate::engine::skill::buff_act::BuffActFrameScope;
            let causing_path = reuse_path.or(parent_path);
            let reused_path = match scoped.scope {
                BuffActFrameScope::CausingFrame => causing_path,
                BuffActFrameScope::ParentFrame => causing_path.map(|path| {
                    if path.len() > 1 {
                        &path[..path.len() - 1]
                    } else {
                        path
                    }
                }),
                _ => None,
            };
            let parent_scope = match scoped.scope {
                BuffActFrameScope::ActionFrame => action_path,
                BuffActFrameScope::ActionOrSubscriberFrame => action_path.or(parent_path),
                _ => parent_path,
            };
            let independent_event =
                scoped.scope == crate::engine::skill::buff_act::BuffActFrameScope::IndependentEvent;
            let source_uid = match scoped.source {
                crate::engine::skill::buff_act::BuffActFrameSource::Counterparty => {
                    reaction_counterparty(pool, event, subscriber.owner_uid)
                        .unwrap_or(subscriber.source_uid)
                }
                crate::engine::skill::buff_act::BuffActFrameSource::EventTarget => {
                    event_target(event).unwrap_or(subscriber.owner_uid)
                }
                crate::engine::skill::buff_act::BuffActFrameSource::Owner => subscriber.owner_uid,
                crate::engine::skill::buff_act::BuffActFrameSource::Applier => {
                    subscriber.source_uid
                }
            };
            let instance_group = if scoped.frame_owner
                == crate::engine::skill::buff_act::BuffActFrameOwner::Instance
            {
                instance_groups
                    .get(&(subscriber.owner_uid, subscriber.buff_uid))
                    .and_then(|(_, group)| group.clone())
            } else {
                None
            };
            let instance_owned = instance_group.is_some();
            QueuedOp {
                op: scoped.op,
                trigger: SkillOpTrigger::Event(event.clone()),
                skill_execution: None,
                frame_path: reused_path.map(|path| path.to_vec()),
                parent_path: (reused_path.is_none() && !independent_event)
                    .then(|| parent_scope.map(|path| path.to_vec()))
                    .flatten(),
                frame_group: instance_group
                    .or_else(|| scoped.group_with_siblings.then(|| frame_group.clone())),
                independent_parent_group: (independent_event && scoped.group_with_siblings)
                    .then(|| IndependentParent::PerSkill(independent_parent_group.clone())),
                frame_owner: Some(if instance_owned {
                    FrameOwner::BuffInstance {
                        owner_uid: subscriber.owner_uid,
                        source_uid,
                        buff_uid: subscriber.buff_uid,
                        buff_id: subscriber.buff_id,
                    }
                } else if let crate::engine::skill::buff_act::BuffActFrameOwner::Reward {
                    buff_id,
                } = scoped.frame_owner
                {
                    FrameOwner::BuffReward {
                        owner_uid: subscriber.owner_uid,
                        buff_id,
                    }
                } else if let crate::engine::skill::buff_act::BuffActFrameOwner::SkillActionEffect {
                    source_uid,
                    target_uid,
                    skill_id,
                } = scoped.frame_owner
                {
                    FrameOwner::SkillActionEffect {
                        source_uid,
                        target_uid,
                        skill_id,
                    }
                } else if scoped.frame_owner
                    == crate::engine::skill::buff_act::BuffActFrameOwner::Command
                {
                    FrameOwner::Command
                } else if scoped.frame_owner
                    == crate::engine::skill::buff_act::BuffActFrameOwner::Event
                    || scoped.frame_owner
                        == crate::engine::skill::buff_act::BuffActFrameOwner::UntargetedEvent
                    || independent_event && !scoped.group_with_siblings
                {
                    FrameOwner::EventEffect {
                        source_uid,
                        target_uid: if scoped.frame_owner
                            == crate::engine::skill::buff_act::BuffActFrameOwner::UntargetedEvent
                        {
                            0
                        } else {
                            source_uid
                        },
                    }
                } else {
                    FrameOwner::BuffAct {
                        owner_uid: subscriber.owner_uid,
                        source_uid,
                        buff_uid: subscriber.buff_uid,
                        buff_id: subscriber.buff_id,
                        key,
                    }
                }),
                subscriber: Some(SubscriberContext::new(subscriber.owner_uid)),
                caster_frame: None,
            }
        }));
    }
    Ok(reactions)
}

fn event_target(event: &BattleEvent) -> Option<i64> {
    match event {
        BattleEvent::HpLost { target_uid, .. } | BattleEvent::HpHealed { target_uid, .. } => {
            Some(*target_uid)
        }
        BattleEvent::HealResolved(heal) => Some(heal.target_uid),
        BattleEvent::Hit(hit) => Some(hit.target_uid),
        BattleEvent::EntityTransformed { target_uid, .. } => Some(*target_uid),
        BattleEvent::EntityDied(death) => Some(death.target_uid),
        BattleEvent::BuffAdded(change)
        | BattleEvent::BuffChanged(change)
        | BattleEvent::BuffRemoved(change) => Some(change.target_uid),
        BattleEvent::BuffRejected(change) => Some(change.target_uid),
        BattleEvent::BuffStateChanged(change) => Some(change.target_uid),
        BattleEvent::ExPointChanged(change) | BattleEvent::ExPointOverflow(change) => {
            Some(change.target_uid)
        }
        BattleEvent::EurekaChanged(change) => Some(change.target_uid),
        BattleEvent::ConduitActivated(change) => Some(change.source_uid),
        BattleEvent::SkillEffectStarted(started) => Some(started.target_uid),
        BattleEvent::SkillEffectsPrepared(action) => Some(action.target_uid),
        BattleEvent::SkillAction(action) => Some(action.target_uid),
        BattleEvent::AllyAction(action) => Some(action.target_uid),
        BattleEvent::BuffFeatureTriggered(trigger) => Some(trigger.target_uid),
        BattleEvent::PositionChanged(change) => Some(change.entity_uid),
        _ => None,
    }
}

pub(in crate::engine::runtime::drain) fn reaction_counterparty(
    pool: &TargetPool,
    event: &BattleEvent,
    owner_uid: i64,
) -> Option<i64> {
    let observer_inherits_target = matches!(
        event,
        BattleEvent::SkillEffectStarted(_)
            | BattleEvent::SkillEffectsPrepared(_)
            | BattleEvent::SkillAction(_)
            | BattleEvent::AllyAction(_)
            | BattleEvent::BuffAdded(_)
            | BattleEvent::BuffChanged(_)
            | BattleEvent::BuffStateChanged(_)
            | BattleEvent::BuffRemoved(_)
            | BattleEvent::BuffRejected(_)
    );
    let (source_uid, target_uid) = match event {
        BattleEvent::SkillEffectStarted(started) => (started.source_uid, started.target_uid),
        BattleEvent::SkillEffectsPrepared(action) => (action.source_uid, action.target_uid),
        BattleEvent::SkillAction(action) => (action.source_uid, action.target_uid),
        BattleEvent::AllyAction(action) => (action.source_uid, action.target_uid),
        BattleEvent::BuffFeatureTriggered(trigger) => (trigger.owner_uid, trigger.target_uid),
        BattleEvent::BuffAdded(change)
        | BattleEvent::BuffChanged(change)
        | BattleEvent::BuffRemoved(change) => (change.source_uid, change.target_uid),
        BattleEvent::BuffRejected(change) => (change.source_uid, change.target_uid),
        BattleEvent::BuffStateChanged(change) => (change.source_uid, change.target_uid),
        BattleEvent::HpLost {
            source_uid,
            target_uid,
            ..
        } => (*source_uid, *target_uid),
        BattleEvent::HpHealed {
            source_uid,
            target_uid,
            ..
        } => (*source_uid, *target_uid),
        BattleEvent::HealResolved(heal) => (heal.source_uid, heal.target_uid),
        BattleEvent::Hit(hit) => (hit.source_uid, hit.target_uid),
        BattleEvent::DamageShared {
            source_uid,
            target_uid,
            ..
        } => (*source_uid, *target_uid),
        BattleEvent::EntityDied(death) => (death.source_uid, death.target_uid),
        BattleEvent::ExPointChanged(change) | BattleEvent::ExPointOverflow(change) => {
            (change.source_uid, change.target_uid)
        }
        BattleEvent::EurekaChanged(change) => (change.source_uid, change.target_uid),
        BattleEvent::ConduitActivated(change) => (change.source_uid, change.source_uid),
        _ => return None,
    };
    if crate::engine::fight::rules::is_side_uid(target_uid) {
        return Some(source_uid);
    }
    if crate::engine::fight::rules::is_side_uid(source_uid) {
        return Some(target_uid);
    }
    if owner_uid == source_uid {
        Some(target_uid)
    } else if owner_uid == target_uid {
        Some(source_uid)
    } else if pool
        .team_type(owner_uid)
        .is_some_and(|team| pool.team_type(source_uid) == Some(team))
    {
        Some(target_uid)
    } else if pool
        .team_type(owner_uid)
        .is_some_and(|team| pool.team_type(target_uid) == Some(team))
    {
        Some(source_uid)
    } else {
        observer_inherits_target.then_some(target_uid)
    }
}

pub(in crate::engine::runtime::drain) fn reaction_skill_target(
    pool: &TargetPool,
    event: &BattleEvent,
    owner_uid: i64,
    target: crate::engine::skill::condition::registry::ReactionFrameTarget,
    current_skill_target: Option<i64>,
) -> Option<i64> {
    use crate::engine::skill::condition::registry::ReactionFrameTarget;

    match target {
        ReactionFrameTarget::OwnerOnSide
            if event
                .target_uid()
                .is_some_and(crate::engine::fight::rules::is_side_uid) =>
        {
            Some(owner_uid)
        }
        ReactionFrameTarget::Counterparty
        | ReactionFrameTarget::OwnerOnSide
        | ReactionFrameTarget::EnemyBuffFamilySelfGrant
        | ReactionFrameTarget::SelfOriginDamage => reaction_counterparty(pool, event, owner_uid),
        ReactionFrameTarget::Owner => Some(owner_uid),
        ReactionFrameTarget::OwnerOnMoxieSpend => {
            if event.moxie_spender().is_some() {
                Some(owner_uid)
            } else {
                reaction_counterparty(pool, event, owner_uid)
            }
        }
        ReactionFrameTarget::EventTarget => event.target_uid(),
        ReactionFrameTarget::EventSource => event.source_uid(),
        ReactionFrameTarget::CausingFrame => current_skill_target.or_else(|| event.target_uid()),
        ReactionFrameTarget::DelegatedAnchor => current_skill_target
            .filter(|_| is_delegated_self_action(event))
            .or_else(|| reaction_counterparty(pool, event, owner_uid)),
    }
}

fn is_delegated_self_action(event: &BattleEvent) -> bool {
    use crate::engine::skill::action::SkillExecutionMode;

    let (mode, source_uid, target_uid) = match event {
        BattleEvent::SkillAction(action) => (action.mode, action.source_uid, action.target_uid),
        BattleEvent::AllyAction(action) => (action.mode, action.source_uid, action.target_uid),
        _ => return false,
    };
    mode == SkillExecutionMode::DirectBig && source_uid == target_uid
}
