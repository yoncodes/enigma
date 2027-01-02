use super::*;

#[cfg(test)]
pub(in super::super) fn run_action_queue_committed(
    battle: BattleAccess<'_>,
    queue: crate::engine::round::command::PlayerActionQueue,
    selections: &selection::Selection,
    submitted_actions: &[QueuedPlayerAction],
) -> Result<DrainResult, DrainError> {
    run_action_queue_committed_with_extra_round(battle, queue, selections, submitted_actions, None)
        .map(|(result, _)| result)
}

pub(super) fn run_action_queue_committed_with_extra_round(
    battle: BattleAccess<'_>,
    mut queue: crate::engine::round::command::PlayerActionQueue,
    selections: &selection::Selection,
    submitted_actions: &[QueuedPlayerAction],
    extra_grant: Option<crate::engine::mechanic::extra_round::ExtraRoundGrant>,
) -> Result<(DrainResult, Option<i32>), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    if !selections.is_empty() {
        queue
            .actions
            .push(crate::engine::round::command::PlayerQueuedAction::Conduit);
    }
    let team = queue.team;
    let emitter_uid = queue.emitter_uid;
    let cards = queue.cards();
    let action_count = queue.action_count();
    let card_state = managers.card.action_queue_state(team);
    let mut result = DrainResult {
        frames: vec![SemanticFrame {
            owner: FrameOwner::PlayerActionCommit,
            trigger: FrameTrigger::Active,
            items: vec![
                FrameItem::Change(Box::new(
                    crate::engine::runtime::change::BattleChange::PlayerActionQueue(queue),
                )),
                FrameItem::Change(Box::new(
                    crate::engine::runtime::change::BattleChange::ActionQueueCardState(card_state),
                )),
            ],
        }],
        ..Default::default()
    };
    append(
        &mut result,
        drain::run_event(
            managers,
            pool,
            catalog,
            determinism,
            context,
            BattleEvent::ActionQueueSubmitted {
                team,
                emitter_uid,
                cards: cards.clone(),
                action_count,
            },
        )?,
    );
    append(
        &mut result,
        selections.commit(managers, pool, catalog, determinism, context)?,
    );
    let queued_before_commit = result
        .outcomes
        .iter()
        .filter(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Card(changes)
                    if changes
                        .queued_use_card
                        .as_ref()
                        .and_then(|queued| queued.action.as_ref())
                        .is_some()
            )
        })
        .count();
    let reserved_slots = (submitted_actions.len()
        + queued_before_commit
        + usize::from(!selections.is_empty())) as i32;
    let extra_card_index = managers
        .card
        .queued_use_cards()
        .iter()
        .map(|queued| queued.card_index)
        .fold(reserved_slots, i32::max)
        .saturating_add(1);
    let extra_round_card_index = super::card_ops::push_extra_round_use_card(
        managers,
        pool,
        extra_grant,
        extra_card_index,
        &mut result,
    );
    let durations = super::super::duration::action_queue_durations(managers, pool, team);
    let commit = BattleEvent::ActionQueueCommitted {
        current_round: context.current_round,
        team,
        emitter_uid,
        cards: cards.clone(),
        action_count,
    };
    append(
        &mut result,
        drain::run_event(
            managers,
            pool,
            catalog,
            determinism,
            context,
            commit.clone(),
        )?,
    );
    let preparation = queue_preparation_ops(managers, pool, catalog, context, submitted_actions);
    if !preparation.is_empty() {
        append(
            &mut result,
            drain::run(managers, pool, catalog, determinism, context, preparation)?,
        );
    }
    let inspiration =
        impromptu::collect_inspiration_on_commit_rule_ops(managers, team, emitter_uid, &cards);
    if !inspiration.is_empty() {
        append(
            &mut result,
            drain::run_command_group(managers, pool, catalog, determinism, context, inspiration)?,
        );
    }
    append(
        &mut result,
        drain::run_event_durations(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &commit,
            durations,
        )?,
    );
    let impromptu_action_count = action_count.max(
        extra_round_card_index
            .and_then(|index| usize::try_from(index).ok())
            .unwrap_or_default(),
    );
    if let Some(op) =
        impromptu::queue_use_card_rule_op(managers, team, emitter_uid, impromptu_action_count)
    {
        append(
            &mut result,
            drain::run_command_group(managers, pool, catalog, determinism, context, [op])?,
        );
    }
    Ok((result, extra_round_card_index))
}

/// Decodes and executes the player's authoritative queued card actions.
pub fn run_player_action_queue(
    battle: BattleAccess<'_>,
    plays: impl IntoIterator<Item = crate::engine::manager::card::CardPlay>,
    team: i32,
    emitter_uid: i64,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    run_player_card_ops(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        plays.into_iter().map(PlayerCardOp::Play),
        team,
        emitter_uid,
        None,
        &[],
        None,
    )
    .map(|result| result.drain)
}

pub(super) fn player_ops_from_commands(
    commands: impl IntoIterator<Item = RoundCommand>,
    determinism: &mut RoundDeterminism,
) -> Vec<PlayerCardOp> {
    commands
        .into_iter()
        .map(|command| match command {
            RoundCommand::MoveCard {
                from_index,
                to_index,
            } => PlayerCardOp::Move {
                from_index,
                to_index,
            },
            RoundCommand::UseUniversal {
                universal_index,
                target_index,
            } => PlayerCardOp::UseUniversal {
                universal_index,
                target_index,
            },
            RoundCommand::DissolveCard { card_index } => PlayerCardOp::Dissolve { card_index },
            RoundCommand::UseAssistBoss {
                skill_id,
                target_uid,
            } => PlayerCardOp::AssistBoss {
                skill_id,
                target_uid,
            },
            RoundCommand::PlayCard {
                card_index,
                target_uid,
                chosen_skill_id,
                recorded_skill,
            } => PlayerCardOp::Play(crate::engine::manager::card::CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: card_index,
                target_uid,
                chosen_skill_id,
                choice: determinism.take_card_play().map(Box::new),
                recorded_skill,
            }),
        })
        .collect()
}

fn queue_preparation_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    context: TargetContext,
    actions: &[QueuedPlayerAction],
) -> Vec<RuleOp> {
    actions
        .iter()
        .filter(|action| action.source == PlayerActionSource::Card)
        .flat_map(|action| {
            let skill_id = action.skill.plan.skill_id;
            let source_uid = action.skill.plan.source_uid;
            catalog.get(skill_id).into_iter().flat_map(move |effect| {
                effect.slots.iter().flat_map(move |slot| {
                    let Some(definition) =
                        crate::engine::skill::behavior::registry::find(&slot.behavior)
                    else {
                        return Vec::new().into_iter();
                    };
                    let Some(collect) = definition.collect_queue_preparation else {
                        return Vec::new().into_iter();
                    };
                    let Ok(setup_keys) = slot.compiled_setup_keys(SetupStage::GeneratedCard, 0)
                    else {
                        return Vec::new().into_iter();
                    };
                    if setup_keys.is_empty() {
                        return Vec::new().into_iter();
                    }
                    let conditions =
                        setup_keys
                            .into_iter()
                            .fold(slot.conditions.clone(), |conditions, key| {
                                crate::engine::skill::condition::satisfied_conditions(
                                    &conditions,
                                    key,
                                )
                            });
                    let repeats = crate::engine::skill::condition::conditions_fire_count(
                        &conditions,
                        source_uid,
                        &[source_uid],
                        Some(managers),
                        pool,
                        TargetContext {
                            active_skill_id: skill_id,
                            active_skill_source_uid: source_uid,
                            active_card_index: action.skill.card_index,
                            ..context
                        },
                    );
                    (0..repeats)
                        .flat_map(|_| {
                            collect(action.skill.card_index, &slot.behavior).unwrap_or_default()
                        })
                        .collect::<Vec<_>>()
                        .into_iter()
                })
            })
        })
        .collect()
}
