use super::*;
use std::collections::{HashMap, HashSet};

pub(super) mod selection;

pub struct PlayerPhaseResult {
    pub drain: DrainResult,
    pub card_energy_finalized: bool,
    pub(crate) refill_slots: RefillSlots,
    pub(crate) next_action_index: i32,
}

/// Allocates configured card energy before the owning action phase begins.
pub fn run_card_energy_allocation(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Result<DrainResult, DrainError> {
    let ops = impromptu::allocate_team_energy_rule_ops(managers, catalog, determinism, team)
        .map_err(DrainError::Impromptu)?
        .unwrap_or_default();
    drain::run_command_group(managers, pool, catalog, determinism, context, ops)
}

pub(super) fn run_action_queue_committed(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    mut queue: crate::engine::round::command::PlayerActionQueue,
    selections: &selection::Selection,
) -> Result<DrainResult, DrainError> {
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
            },
        )?,
    );
    append(
        &mut result,
        selections.commit(managers, pool, catalog, determinism, context)?,
    );
    append(
        &mut result,
        drain::run_event(
            managers,
            pool,
            catalog,
            determinism,
            context,
            BattleEvent::ActionQueueCommitted {
                team,
                emitter_uid,
                cards,
                action_count,
            },
        )?,
    );
    Ok(result)
}

pub fn run_action_phase_start(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Result<DrainResult, DrainError> {
    let ops = managers
        .conduit
        .action_phase_start_commands(team)
        .into_iter()
        .map(|command| RuleOp::Command(BattleCommand::Conduit(command)));
    drain::run_command_group(managers, pool, catalog, determinism, context, ops)
}

pub fn run_action_phase_end(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Result<DrainResult, DrainError> {
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "ActionPhaseEnd"),
    };
    let mut phase = begin_round_phase(RoundPhase::ActionPhaseEnd { team });
    let carried_cards = crate::engine::mechanic::card::CardMechanic.carried_team_cards(managers);
    append_round_phase(
        &mut phase,
        drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::CompleteActionPhase {
                    origin,
                    carried_cards,
                },
            ))],
        )?,
    );
    Ok(phase)
}

fn free_skill_consumed_remaining_buff(action: &DrainResult, source_uid: i64) -> bool {
    let mut amounts = HashMap::new();
    let mut record = |changes: &crate::engine::manager::buff::BuffChanges| {
        for event in changes.events() {
            let change = match event {
                BattleEvent::BuffAdded(change)
                | BattleEvent::BuffChanged(change)
                | BattleEvent::BuffRemoved(change) => change,
                _ => continue,
            };
            if change.target_uid != source_uid {
                continue;
            }
            amounts
                .entry((change.target_uid, change.buff_uid))
                .and_modify(|(_, after)| *after = change.after_amount)
                .or_insert((change.before_amount, change.after_amount));
        }
    };
    for outcome in &action.outcomes {
        match outcome {
            RuleOutcome::Buff(changes) => record(changes),
            RuleOutcome::BuffBatch(changes) => changes.iter().for_each(&mut record),
            _ => {}
        }
    }

    amounts
        .into_values()
        .any(|(before, after)| after > 0 && after < before)
}

pub(crate) struct ConduitPhase<'a> {
    pub(crate) fight: &'a sonettobuf::Fight,
    pub(crate) operations: &'a [sonettobuf::FightDeviceOper],
}

pub fn run_conduit_phase(
    battle_catalog: crate::catalog::BattleCatalog,
    phase: ConduitPhase<'_>,
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &mut SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let ConduitPhase { fight, operations } = phase;
    let mut result = DrainResult::default();
    if crate::engine::round::outcome::battle_ended(fight, pool, managers) {
        return Ok(result);
    }
    let devices = operations
        .iter()
        .filter_map(|operation| Some((operation.uid?, operation.index?)))
        .enumerate()
        .map(|(index, (source_uid, selected_group))| (source_uid, selected_group, index as i32 + 1))
        .collect::<Vec<_>>();
    let mut used_free_skills = HashSet::new();
    loop {
        let mut pass_ran = false;
        for &(source_uid, selected_group, device_index) in &devices {
            let skills = managers
                .conduit
                .selected_skills(source_uid)
                .map_err(|error| DrainError::Command(error.into()))?;
            battle_catalog.extend_skill_roots(
                catalog,
                skills.iter().map(|skill| skill.skill_id),
                std::iter::empty(),
            );
            let mut ran = false;
            let mut stop_emitted_this_pass = false;
            for (position, skill) in skills.into_iter().enumerate() {
                let current_pool = pool.runtime_view(managers);
                let admission = crate::engine::runtime::conduit::admit(
                    managers,
                    &current_pool,
                    catalog,
                    determinism,
                    context,
                    crate::engine::runtime::conduit::ActivationRequest {
                        source_uid,
                        skill,
                        free_skill_used: used_free_skills.contains(&(source_uid, skill.skill_id)),
                    },
                );
                let Some(admission) =
                    admission.filter(|admission| admission.runtime_ready && admission.funded)
                else {
                    if !crate::engine::round::outcome::battle_ended(fight, pool, managers)
                        || !stop_emitted_this_pass
                    {
                        append(
                            &mut result,
                            drain::run_conduit_stop(
                                BattleAccess::new(managers, pool, catalog, determinism, context),
                                source_uid,
                                device_index,
                                position as i32 + 1,
                            )?,
                        );
                        stop_emitted_this_pass = true;
                    }
                    continue;
                };
                let cost_modifier = admission.cost_modifier;
                let frame_target_uid =
                    crate::engine::skill::target::TargetResolver::self_skill_anchor(
                        catalog,
                        &current_pool,
                        source_uid,
                        skill.skill_id,
                    );
                let action = drain::run_conduit_action(
                    BattleAccess::new(managers, pool, catalog, determinism, context),
                    source_uid,
                    selected_group,
                    crate::engine::runtime::drain::ConduitSlot {
                        device_index,
                        skill_position: position as i32 + 1,
                    },
                    skill.skill_id,
                    frame_target_uid,
                    cost_modifier,
                )?;
                let restarted_devices = action
                    .outcomes
                    .iter()
                    .filter_map(|outcome| match outcome {
                        RuleOutcome::Conduit(
                            crate::engine::manager::conduit::ConduitChange::DeviceRestarted {
                                source_uid,
                                ..
                            },
                        ) => Some(*source_uid),
                        _ => None,
                    })
                    .collect::<HashSet<_>>();
                let group_changed = action.outcomes.iter().any(|outcome| {
                    matches!(
                        outcome,
                        RuleOutcome::Conduit(
                            crate::engine::manager::conduit::ConduitChange::SkillGroupChanged {
                                source_uid: changed_uid,
                                ..
                            }
                        ) if *changed_uid == source_uid
                    )
                });
                let can_repeat = skill.cost_value <= 0
                    && free_skill_consumed_remaining_buff(&action, source_uid);
                used_free_skills.retain(|(uid, _)| !restarted_devices.contains(uid));
                let activated = action.outcomes.iter().any(|outcome| {
                    matches!(
                        outcome,
                        RuleOutcome::Conduit(
                            crate::engine::manager::conduit::ConduitChange::SkillBegan {
                                source_uid: owner_uid, skill_id, ..
                            }
                        ) if *owner_uid == source_uid && *skill_id == skill.skill_id
                    )
                });
                append(&mut result, action);
                ran |= activated;
                if activated
                    && skill.cost_value <= 0
                    && !can_repeat
                    && !restarted_devices.contains(&source_uid)
                {
                    used_free_skills.insert((source_uid, skill.skill_id));
                }
                if group_changed {
                    break;
                }
            }
            if ran {
                pass_ran = true;
            }
        }
        if !pass_ran {
            break;
        }
    }
    Ok(result)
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
    )
    .map(|(drain, ..)| drain)
}

fn player_ops_from_commands(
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
                choice: determinism.take_card_play(),
                recorded_skill,
            }),
        })
        .collect()
}

#[cfg(test)]
pub fn run_player_commands(
    battle: BattleAccess<'_>,
    commands: impl IntoIterator<Item = RoundCommand>,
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
    let ops = player_ops_from_commands(commands, determinism);
    run_player_card_ops(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        ops,
        team,
        emitter_uid,
        None,
        &[],
    )
    .map(|(drain, ..)| drain)
}

pub fn run_player_phase(
    fight: &sonettobuf::Fight,
    battle: BattleAccess<'_>,
    commands: impl IntoIterator<Item = RoundCommand>,
    device_operations: &[sonettobuf::FightDeviceOper],
    team: i32,
    emitter_uid: i64,
) -> Result<PlayerPhaseResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let context = TargetContext {
        battle_id: fight.battle_id.unwrap_or_default(),
        ..context
    };
    let ops = player_ops_from_commands(commands, determinism);
    let (mut result, refill_slots, next_action_index) = run_player_card_ops(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        ops,
        team,
        emitter_uid,
        Some(fight),
        device_operations,
    )?;
    let impromptu = run_impromptu(
        managers,
        pool,
        catalog,
        determinism,
        context,
        team,
        emitter_uid,
    )?;
    let card_energy_finalized = impromptu.card_energy_finalized;
    append(&mut result, impromptu.drain);
    Ok(PlayerPhaseResult {
        drain: result,
        card_energy_finalized,
        refill_slots,
        next_action_index,
    })
}

#[allow(clippy::large_enum_variant)]
enum PlayerCardOp {
    Move {
        from_index: usize,
        to_index: usize,
    },
    UseUniversal {
        universal_index: usize,
        target_index: usize,
    },
    Dissolve {
        card_index: usize,
    },
    AssistBoss {
        skill_id: i32,
        target_uid: Option<i64>,
    },
    Play(crate::engine::manager::card::CardPlay),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayerActionSource {
    Card,
    Queued,
    AssistBoss,
}

struct QueuedPlayerAction {
    skill: crate::engine::skill::action::SkillInvocation,
    source: PlayerActionSource,
    grants_ex_point: bool,
    grant_after_action: bool,
    composed_owners: Vec<(i64, i32)>,
    before_rewards: Vec<(i64, i32)>,
    prelude: Vec<RuleOp>,
}

pub(crate) fn card_skill_is_blocked(
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    owner_uid: i64,
    skill_id: i32,
) -> bool {
    let effect_tag = catalog.effect_tag(skill_id);
    let is_big_skill = catalog.is_big_skill(skill_id);
    managers
        .buff
        .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::Sleep)
        || managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::Dizzy)
        || managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::Petrified)
        || managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::Frozen)
        || (managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::Forbid)
            && buff_act::forbid::blocks(effect_tag, is_big_skill))
        || (managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::Disarm)
            && buff_act::disarm::blocks(effect_tag, is_big_skill))
        || (managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::Seal)
            && is_big_skill)
        || managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::CastChannel)
        || managers.buff.has_buff_act_kind(
            owner_uid,
            buff_act::registry::BuffActKind::ContractCastChannel,
        )
        || managers
            .buff
            .has_buff_act_kind(owner_uid, buff_act::registry::BuffActKind::NoneCastChannel)
}

fn run_player_card_ops(
    battle: BattleAccess<'_>,
    ops: impl IntoIterator<Item = PlayerCardOp>,
    team: i32,
    emitter_uid: i64,
    fight: Option<&sonettobuf::Fight>,
    device_operations: &[sonettobuf::FightDeviceOper],
) -> Result<(DrainResult, RefillSlots, i32), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    let selections = selection::Selection::from_operations(device_operations);
    let mut skills = Vec::new();
    let mut pending_rewards = Vec::new();
    for op in ops {
        let skill_count = skills.len();
        if let PlayerCardOp::AssistBoss {
            skill_id,
            target_uid,
        } = op
        {
            let fight = fight.ok_or(DrainError::MissingAssistBoss)?;
            let team = fight
                .attacker
                .as_ref()
                .ok_or(DrainError::MissingAssistBoss)?;
            let source_uid = team
                .assist_boss
                .as_ref()
                .and_then(|boss| boss.uid)
                .ok_or(DrainError::MissingAssistBoss)?;
            let skill = team
                .assist_boss_info
                .as_ref()
                .and_then(|info| {
                    info.skills
                        .iter()
                        .find(|skill| skill.skill_id == Some(skill_id))
                })
                .ok_or(DrainError::InvalidAssistBossSkill(skill_id))?;
            let cost = skill.need_power.unwrap_or_default().max(0);
            if managers
                .eureka
                .get(source_uid, PowerType::AssistBoss.id())
                .current
                < cost
            {
                return Err(DrainError::InsufficientAssistBossPower(skill_id));
            }
            let mut invocation: crate::engine::skill::action::SkillInvocation =
                crate::engine::skill::action::SkillRequest {
                    source_uid,
                    skill_id,
                }
                .into();
            if let Some(target_uid) = target_uid {
                invocation.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
            }
            let prelude = (cost > 0)
                .then(|| {
                    RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(EurekaChange {
                        origin: CARD_PLAY_ORIGIN,
                        source_uid,
                        target_uid: source_uid,
                        power_id: PowerType::AssistBoss.id(),
                        delta: -cost,
                        effect_type: sonettobuf::effect_type_enum::EffectType::Powerchange as i32,
                    })))
                })
                .into_iter()
                .collect();
            skills.push(QueuedPlayerAction {
                skill: invocation,
                source: PlayerActionSource::AssistBoss,
                grants_ex_point: false,
                grant_after_action: false,
                composed_owners: Vec::new(),
                before_rewards: std::mem::take(&mut pending_rewards),
                prelude,
            });
            continue;
        }
        let composes_adjacent = matches!(
            &op,
            PlayerCardOp::Move { .. } | PlayerCardOp::UseUniversal { .. } | PlayerCardOp::Play(_)
        );
        if let PlayerCardOp::Play(play) = &op {
            let card = managers
                .card
                .check_play_permission(play.hand_index, play.choice.as_ref())
                .map_err(|error| DrainError::Command(error.into()))?;
            crate::engine::manager::card::CardPlay::check_choice(
                card,
                play.chosen_skill_id,
                managers.catalog(),
            )
            .map_err(|error| DrainError::Command(error.into()))?;
        }
        let blocked_card_index = match &op {
            PlayerCardOp::Play(play)
                if play
                    .planned_skill(managers.card.visible_card(play.hand_index))
                    .is_some_and(|(owner_uid, skill_id)| {
                        card_skill_is_blocked(managers, catalog, owner_uid, skill_id)
                    }) =>
            {
                Some(play.hand_index)
            }
            _ => None,
        };
        let moved_ex_point = match &op {
            PlayerCardOp::Move { from_index, .. } => managers
                .card
                .hand()
                .get(*from_index)
                .and_then(|card| card.uid)
                .filter(|uid| managers.entity.team_type(*uid) == Some(team))
                .filter(|uid| managers.ex_point.gains_card_move_ex_point(*uid))
                .and_then(|owner_uid| {
                    let delta = 1_i32.saturating_add(managers.buff.buff_act_scalar(
                        owner_uid,
                        crate::engine::skill::buff_act::registry::BuffActKind::ExPointCardMove,
                    ));
                    (delta > 0).then_some((owner_uid, delta))
                }),
            _ => None,
        };
        let command = if let Some(card_index) = blocked_card_index {
            CardCommand::Dissolve {
                origin: CARD_PLAY_ORIGIN,
                card_index,
            }
        } else {
            match op {
                PlayerCardOp::Move {
                    from_index,
                    to_index,
                } => CardCommand::Move {
                    origin: CARD_PLAY_ORIGIN,
                    from_index,
                    to_index,
                },
                PlayerCardOp::UseUniversal {
                    universal_index,
                    target_index,
                } => CardCommand::UseUniversal(crate::engine::manager::card::CardUseUniversal {
                    origin: CARD_PLAY_ORIGIN,
                    universal_index,
                    target_index,
                }),
                PlayerCardOp::Dissolve { card_index } => CardCommand::Dissolve {
                    origin: CARD_PLAY_ORIGIN,
                    card_index,
                },
                PlayerCardOp::AssistBoss { .. } => unreachable!("handled before card commands"),
                PlayerCardOp::Play(play) => CardCommand::Play(play),
            }
        };

        let played = drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(command))],
        )?;
        skills.extend(played.outcomes.iter().filter_map(|outcome| {
            let RuleOutcome::Card(changes) = outcome else {
                return None;
            };
            let played = changes.played.as_ref()?;
            let mut invocation: crate::engine::skill::action::SkillInvocation =
                crate::engine::skill::action::SkillRequest {
                    source_uid: played.caster_uid,
                    skill_id: played.skill_id,
                }
                .into();
            if crate::engine::mechanic::card::CardMechanic.is_device_card(managers, &played.card) {
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::DeviceCard;
            }
            invocation.card_index = played.card_index;
            invocation.card_enchants = played
                .card
                .enchants
                .iter()
                .filter_map(|enchant| enchant.enchant_id)
                .collect();
            invocation.recorded_skill = played.recorded_skill;
            if let Some(target_uid) = played.target_uid {
                invocation.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
            }
            let grants_ex_point = managers.entity.team_type(played.caster_uid) == Some(team)
                && managers.ex_point.kind(played.caster_uid) == 0
                && catalog.grants_resource_on_card_play(played.skill_id)
                && played.card.card_type != Some(sonettobuf::card_info::CardType::Skill3 as i32)
                && !crate::engine::manager::card::deck::has_enchant_type(
                    &played.card,
                    crate::engine::manager::card::EnchantedType::Lorenz,
                );
            Some(QueuedPlayerAction {
                skill: invocation,
                source: PlayerActionSource::Card,
                grants_ex_point,
                grant_after_action: played.card.temp_card.unwrap_or_default(),
                composed_owners: Vec::new(),
                before_rewards: Vec::new(),
                prelude: Vec::new(),
            })
        }));
        append(&mut result, played);
        if blocked_card_index.is_some() {
            continue;
        }
        if let Some((owner_uid, delta)) = moved_ex_point {
            pending_rewards.push((owner_uid, delta));
        }
        if !composes_adjacent {
            continue;
        }
        let composed = drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::ComposeAdjacent {
                    origin: CARD_PLAY_ORIGIN,
                },
            ))],
        )?;
        let composed_owners = composed
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Card(changes) => Some(changes.composed_owners.as_slice()),
                _ => None,
            })
            .flatten()
            .copied()
            .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(*owner_uid))
            .collect::<Vec<_>>();
        append(&mut result, composed);
        if skills.len() > skill_count {
            let queued = skills.last_mut().expect("a played card records its skill");
            queued.before_rewards.append(&mut pending_rewards);
            queued
                .composed_owners
                .extend(composed_owners.into_iter().map(|owner_uid| (owner_uid, 1)));
        } else {
            pending_rewards.extend(composed_owners.into_iter().map(|owner_uid| (owner_uid, 1)));
        }
    }
    if skills.is_empty() {
        append(
            &mut result,
            run_card_composition_rewards(
                managers,
                pool,
                catalog,
                determinism,
                context,
                CARD_PLAY_ORIGIN,
                std::mem::take(&mut pending_rewards),
            )?,
        );
    }
    let submitted_actions = skills.len();
    let has_submission = submitted_actions > 0 || !selections.is_empty();
    let refill_slots = if has_submission {
        RefillSlots::capture(managers, pool)
    } else {
        RefillSlots::default()
    };
    let actions = managers
        .card
        .played()
        .iter()
        .map(|played| {
            let mut card = played.card.clone();
            card.skill_id = Some(played.skill_id);
            crate::engine::round::command::PlayerQueuedAction::Card(Box::new(card))
        })
        .collect::<Vec<_>>();
    let committed = if has_submission {
        run_action_queue_committed(
            managers,
            pool,
            catalog,
            determinism,
            context,
            crate::engine::round::command::PlayerActionQueue {
                team,
                emitter_uid,
                actions,
            },
            &selections,
        )
    } else {
        drain::run_event(
            managers,
            pool,
            catalog,
            determinism,
            context,
            BattleEvent::EmptyActionAreaResolving { emitter_uid },
        )
    }?;
    skills.extend(committed.outcomes.iter().filter_map(|outcome| {
        let RuleOutcome::Card(changes) = outcome else {
            return None;
        };
        let action = changes.queued_use_card.as_ref()?.action.clone()?;
        Some(QueuedPlayerAction {
            skill: action,
            source: PlayerActionSource::Queued,
            grants_ex_point: false,
            grant_after_action: false,
            composed_owners: Vec::new(),
            before_rewards: Vec::new(),
            prelude: Vec::new(),
        })
    }));
    append(&mut result, committed);
    if !has_submission && skills.is_empty() {
        return Ok((result, refill_slots, 1));
    }
    let reserved_slots = (skills.len() + usize::from(!selections.is_empty())) as i32;
    let next_action_index = managers
        .card
        .queued_use_cards()
        .iter()
        .map(|queued| queued.card_index)
        .fold(reserved_slots, i32::max)
        .saturating_add(1);
    let queue_preparation = queue_preparation_ops(managers, pool, catalog, context, &skills);
    if !queue_preparation.is_empty() {
        append(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                queue_preparation,
            )?,
        );
    }
    append(
        &mut result,
        drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::ResolvePlayedRanks {
                    origin: CARD_PLAY_ORIGIN,
                },
            ))],
        )?,
    );
    let mut skills = skills.into_iter();
    for position in 0..=skills.len() {
        if position == submitted_actions && !pending_rewards.is_empty() {
            append(
                &mut result,
                run_card_composition_rewards(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    CARD_PLAY_ORIGIN,
                    std::mem::take(&mut pending_rewards),
                )?,
            );
        }
        let Some(queued) = skills.next() else {
            break;
        };
        if fight
            .is_some_and(|fight| crate::engine::round::outcome::battle_ended(fight, pool, managers))
        {
            return Ok((result, refill_slots, next_action_index));
        }
        let current_pool = pool
            .roster_changed(managers)
            .then(|| pool.runtime_view(managers));
        let pool = current_pool.as_ref().unwrap_or(pool);
        let QueuedPlayerAction {
            mut skill,
            source,
            grants_ex_point,
            grant_after_action,
            composed_owners,
            before_rewards,
            prelude,
        } = queued;
        let is_card_action = source == PlayerActionSource::Card;
        if let Some(played) = managers
            .card
            .played()
            .iter()
            .find(|played| played.card_index == skill.card_index)
        {
            skill.plan.skill_id = played.skill_id;
        }
        let source_uid = skill.plan.source_uid;
        let side_owned_card =
            is_card_action && crate::engine::fight::rules::is_side_uid(source_uid);
        let source_alive =
            !is_card_action || side_owned_card || managers.hp.current(source_uid) > 0;
        let is_ultimate = pool.entity(source_uid).is_some_and(|entity| {
            crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
                managers,
                skill.plan.skill_id,
                entity,
            )
        });
        if source_alive
            && let crate::engine::skill::action::SkillTarget::Explicit(target_uid) = skill.target
            && managers.hp.current(target_uid) <= 0
            && let Some(replacement_uid) =
                crate::engine::skill::target::TargetResolver::retarget_stale_explicit(
                    source_uid, target_uid, pool, managers,
                )
        {
            skill.target = crate::engine::skill::action::SkillTarget::Explicit(replacement_uid);
        }
        let logic_target = match skill.target {
            crate::engine::skill::action::SkillTarget::LogicRule(code) => code,
            _ => catalog.logic_target(skill.plan.skill_id),
        };
        let configured_targets_enemy = crate::engine::skill::target::targets_enemy(logic_target);
        let explicit_targets_enemy = match skill.target {
            crate::engine::skill::action::SkillTarget::Explicit(target_uid) => pool
                .team_type(source_uid)
                .zip(pool.team_type(target_uid))
                .map(|(source_team, target_team)| source_team != target_team),
            crate::engine::skill::action::SkillTarget::Inherited
            | crate::engine::skill::action::SkillTarget::Configured
            | crate::engine::skill::action::SkillTarget::LogicRule(_) => None,
        };
        let targets_enemy = configured_targets_enemy
            .or(explicit_targets_enemy)
            .unwrap_or_else(|| catalog.is_attack(skill.plan.skill_id));
        let target_alive = match (configured_targets_enemy, skill.target) {
            (None, crate::engine::skill::action::SkillTarget::Explicit(target_uid)) => {
                managers.hp.current(target_uid) > 0
            }
            (Some(_), _)
            | (None, crate::engine::skill::action::SkillTarget::Inherited)
            | (None, crate::engine::skill::action::SkillTarget::Configured)
            | (None, crate::engine::skill::action::SkillTarget::LogicRule(_)) => true,
        };
        let current_opponents_defeated =
            crate::engine::round::outcome::opponents_defeated(team, managers);
        append(
            &mut result,
            run_card_composition_rewards(
                managers,
                pool,
                catalog,
                determinism,
                context,
                CARD_PLAY_ORIGIN,
                before_rewards,
            )?,
        );
        if !source_alive
            || !target_alive
            || current_opponents_defeated && (targets_enemy || side_owned_card)
        {
            append(
                &mut result,
                run_card_composition_rewards(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    CARD_PLAY_ORIGIN,
                    composed_owners,
                )?,
            );
            let mut rewards = Vec::new();
            if !grant_after_action
                && let Some(delta) =
                    card_play_resource_delta(managers, source_uid, grants_ex_point, is_ultimate)
            {
                rewards.push((source_uid, delta));
            }
            if is_card_action {
                let restore = source_alive && is_ultimate;
                push_attributed_cue(
                    &mut result.frames,
                    source_uid,
                    RoundCue::CardInvalid {
                        card_index: skill.card_index,
                        team_type: team,
                        reason: if current_opponents_defeated {
                            CardInvalidReason::OpponentsDefeated
                        } else {
                            CardInvalidReason::Default
                        },
                    },
                );
                append(
                    &mut result,
                    drain::run(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        [RuleOp::Command(BattleCommand::Card(
                            CardCommand::InvalidatePlayed(CardInvalidatePlayed {
                                origin: CARD_PLAY_ORIGIN,
                                card_index: skill.card_index,
                                restore,
                            }),
                        ))],
                    )?,
                );
            }
            append(
                &mut result,
                run_card_composition_rewards(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    CARD_PLAY_ORIGIN,
                    rewards,
                )?,
            );
            continue;
        }
        let (own_rewards, other_rewards): (Vec<_>, Vec<_>) = composed_owners
            .into_iter()
            .partition(|(owner_uid, _)| *owner_uid == source_uid);
        append(
            &mut result,
            run_card_composition_rewards(
                managers,
                pool,
                catalog,
                determinism,
                context,
                CARD_PLAY_ORIGIN,
                other_rewards,
            )?,
        );
        let composition_rewards = super::card_rewards::changes(CARD_PLAY_ORIGIN, own_rewards);
        append(
            &mut result,
            run_active_action(
                managers,
                pool,
                catalog,
                determinism,
                context,
                ActiveActionRequest {
                    skill,
                    grants_ex_point,
                    grant_after_action,
                    composition_rewards,
                    prelude,
                },
            )?,
        );
    }
    Ok((result, refill_slots, next_action_index))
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

pub(super) fn run_card_composition_rewards(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    origin: CommandOrigin,
    rewards: impl IntoIterator<Item = (i64, i32)>,
) -> Result<DrainResult, DrainError> {
    let ops = super::card_rewards::changes(origin, rewards)
        .into_iter()
        .map(|change| RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Change(change))));
    drain::run_command_group(managers, pool, catalog, determinism, context, ops)
}

pub(super) fn card_play_resource_delta(
    managers: &BattleManagers,
    source_uid: i64,
    grants_ex_point: bool,
    is_ultimate: bool,
) -> Option<i32> {
    if crate::engine::mechanic::card::CardMechanic
        .boss_ultimate_power(managers, source_uid)
        .is_some()
        || !managers.ex_point.gains_card_play_ex_point(source_uid)
    {
        return None;
    }
    (grants_ex_point && !is_ultimate).then(|| {
        1 + managers
            .buff
            .buff_act_scalar(
                source_uid,
                crate::engine::skill::buff_act::registry::BuffActKind::UseCardFixExPoint,
            )
            .max(0)
    })
}

pub(super) struct ActiveActionRequest {
    pub(super) skill: crate::engine::skill::action::SkillInvocation,
    pub(super) grants_ex_point: bool,
    pub(super) grant_after_action: bool,
    pub(super) composition_rewards: Vec<ExPointChange>,
    pub(super) prelude: Vec<RuleOp>,
}

pub(super) fn run_active_action(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    request: ActiveActionRequest,
) -> Result<DrainResult, DrainError> {
    let ActiveActionRequest {
        mut skill,
        grants_ex_point,
        grant_after_action,
        composition_rewards,
        prelude,
    } = request;
    let mut result = DrainResult::default();
    if skill.mode == crate::engine::skill::action::SkillExecutionMode::Nested {
        skill.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    }
    let source_uid = skill.plan.source_uid;
    if let Some(target_uid) = crate::engine::skill::target::resolve::provoke_target(
        source_uid,
        pool,
        catalog.is_attack(skill.plan.skill_id),
    ) {
        skill.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
    }
    let is_ultimate = pool.entity(source_uid).is_some_and(|entity| {
        crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
            managers,
            skill.plan.skill_id,
            entity,
        )
    });
    let boss_power =
        crate::engine::mechanic::card::CardMechanic.boss_ultimate_power(managers, source_uid);
    let current_resource = boss_power
        .map(|power| power.current)
        .unwrap_or_else(|| managers.ex_point.get(source_uid));
    let ultimate_cost = if is_ultimate {
        if let Some(power) = boss_power {
            power.max
        } else if crate::engine::manager::ex_point::ExPointKind::from_wire(
            managers.ex_point.kind(source_uid),
        ) == crate::engine::manager::ex_point::ExPointKind::Common
        {
            pool.entity(source_uid)
                .map(|entity| {
                    crate::engine::skill::cost::moxie(managers, entity, skill.plan.skill_id)
                })
                .unwrap_or(current_resource)
        } else {
            current_resource
        }
    } else {
        0
    };
    if is_ultimate && current_resource < ultimate_cost {
        return Err(DrainError::InsufficientUltimateResource {
            owner_uid: source_uid,
            skill_id: skill.plan.skill_id,
            required: ultimate_cost,
            current: current_resource,
        });
    }
    if let Some(card) = managers
        .card
        .played()
        .iter()
        .find(|played| played.card_index == skill.card_index)
        .map(|played| played.card.clone())
    {
        let uses_action_point = crate::engine::mechanic::card::CardMechanic.uses_action_point(
            &card,
            source_uid,
            skill.plan.skill_id,
            managers,
            catalog,
        );
        managers
            .card
            .record_action_point_use(skill.card_index, uses_action_point);
    }
    let resource_delta =
        card_play_resource_delta(managers, source_uid, grants_ex_point, is_ultimate);
    let ultimate_moxie = if boss_power.is_some() {
        0
    } else {
        ultimate_cost.max(0)
    };
    let (composition_delta, payment) = if ultimate_moxie > 0 {
        (
            0,
            Some(crate::engine::skill::action::ActionPayment {
                cost: ExPointCommand::Spend(ExPointChange {
                    origin: CARD_PLAY_ORIGIN,
                    source_uid,
                    target_uid: source_uid,
                    delta: -ultimate_moxie,
                    config_effect: 0,
                    effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
                }),
                composition: composition_rewards,
            }),
        )
    } else {
        (
            composition_rewards
                .into_iter()
                .map(|change| change.delta)
                .fold(0, i32::saturating_add),
            None,
        )
    };
    let pre_action_delta = composition_delta.saturating_add(
        resource_delta
            .filter(|_| !grant_after_action)
            .unwrap_or_default(),
    );
    if pre_action_delta > 0 {
        append(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::ExPoint(
                    ExPointCommand::Change(ExPointChange {
                        origin: CARD_PLAY_ORIGIN,
                        source_uid,
                        target_uid: source_uid,
                        delta: pre_action_delta,
                        config_effect: 0,
                        effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
                    }),
                ))],
            )?,
        );
    }
    append(
        &mut result,
        drain::run_round_action(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            prelude,
            payment,
            skill,
        )?,
    );
    if let Some(delta) = resource_delta.filter(|_| grant_after_action) {
        append(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::ExPoint(
                    ExPointCommand::Change(ExPointChange {
                        origin: CARD_PLAY_ORIGIN,
                        source_uid,
                        target_uid: source_uid,
                        delta,
                        config_effect: 0,
                        effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
                    }),
                ))],
            )?,
        );
    }
    append(
        &mut result,
        promotion::run_cycles(managers, pool, catalog, determinism, context)?,
    );
    Ok(result)
}
