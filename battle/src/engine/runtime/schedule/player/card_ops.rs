use super::*;

pub(crate) fn card_skill_is_blocked(
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    owner_uid: i64,
    skill_id: i32,
) -> bool {
    managers.buff.blocks_card(
        owner_uid,
        catalog.effect_tag(skill_id),
        catalog.is_big_skill(skill_id),
    )
}

pub(super) fn push_extra_round_use_card(
    managers: &BattleManagers,
    pool: &TargetPool,
    extra_grant: Option<crate::engine::mechanic::extra_round::ExtraRoundGrant>,
    card_index: i32,
    result: &mut DrainResult,
) -> Option<i32> {
    let grant = extra_grant?;
    if grant.carrier_buff_id <= 0 || managers.hp.current(grant.skill.source_uid) <= 0 {
        return None;
    }
    let hero_id = pool
        .entity(grant.skill.source_uid)
        .map(|entity| entity.model_id)
        .unwrap_or_default();
    let root = crate::engine::runtime::record::push_root(
        &mut result.frames,
        crate::engine::runtime::record::FrameOwner::Command,
        crate::engine::runtime::record::FrameTrigger::Active,
    );
    let carrier = crate::engine::runtime::record::push_child(
        &mut result.frames,
        &root,
        crate::engine::runtime::record::FrameOwner::BuffAct {
            owner_uid: grant.skill.source_uid,
            source_uid: grant.skill.source_uid,
            buff_uid: grant.carrier_buff_uid,
            buff_id: grant.carrier_buff_id,
            key: grant.act_key,
        },
        crate::engine::runtime::record::FrameTrigger::Active,
    );
    let changes = crate::engine::manager::card::CardChanges::use_card_queued(
        crate::engine::manager::card::QueuedUseCard {
            card_index,
            card: sonettobuf::CardInfo {
                uid: Some(grant.skill.source_uid),
                skill_id: Some(grant.skill.skill_id),
                hero_id: Some(hero_id),
                temp_card: Some(false),
                card_type: Some(0),
                status: Some(0),
                target_uid: Some(0),
                energy: Some(0),
                area_red_or_blue: Some(0),
                heat_id: Some(0),
                ..Default::default()
            },
            team_type: 1,
            source_skill_id: 0,
            reserve_id: 0,
            action: None,
        },
    );
    crate::engine::runtime::record::push_change(
        &mut result.frames,
        &carrier,
        crate::engine::runtime::change::BattleChange::Card(Box::new(changes.clone())),
    );
    result.outcomes.push(RuleOutcome::Card(Box::new(changes)));
    Some(card_index)
}

pub(super) fn run_player_card_ops(
    battle: BattleAccess<'_>,
    ops: impl IntoIterator<Item = PlayerCardOp>,
    team: i32,
    emitter_uid: i64,
    fight: Option<&sonettobuf::Fight>,
    device_operations: &[sonettobuf::FightDeviceOper],
    extra_grant: Option<crate::engine::mechanic::extra_round::ExtraRoundGrant>,
) -> Result<PlayerPhaseResult, DrainError> {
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
    let mut assist_queued = false;
    let mut spent_action_points = 0_i32;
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
            let skill = managers
                .assist_cooldown
                .info()
                .or(team.assist_boss_info.as_ref())
                .and_then(|info| {
                    info.skills
                        .iter()
                        .find(|skill| skill.skill_id == Some(skill_id))
                })
                .ok_or(DrainError::InvalidAssistBossSkill(skill_id))?;
            if !managers.assist_cooldown.can_queue(assist_queued) {
                return Err(DrainError::AssistBossCoolingDown(skill_id));
            }
            assist_queued = true;
            let cost = skill.need_power.unwrap_or_default().max(0);
            let power = managers.eureka.get(source_uid, PowerType::AssistBoss.id());
            if power.current < cost {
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
            let model_id = team
                .assist_boss
                .as_ref()
                .and_then(|boss| boss.model_id)
                .ok_or(DrainError::MissingAssistBoss)?;
            let assist_card = sonettobuf::CardInfo {
                uid: Some(source_uid),
                skill_id: Some(skill_id),
                hero_id: Some(model_id),
                target_uid,
                ..Default::default()
            };
            let queued = drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::Card(
                    CardCommand::QueueAssistAction {
                        origin: CARD_PLAY_ORIGIN,
                        card: assist_card,
                    },
                ))],
            )?;
            let card_index = queued
                .outcomes
                .iter()
                .find_map(|outcome| match outcome {
                    RuleOutcome::Card(changes) => changes
                        .assist_action
                        .as_ref()
                        .map(|action| action.card_index),
                    _ => None,
                })
                .ok_or(DrainError::MissingAssistBoss)?;
            invocation.card_index = card_index;
            append(&mut result, queued);
            let skill_pays = crate::engine::skill::behavior::resource::assist_payment::spends_all(
                catalog, skill_id, power.max,
            );
            let assist_payment = (cost > 0 && !skill_pays).then(|| {
                EurekaCommand::Change(EurekaChange {
                    origin: CARD_PLAY_ORIGIN,
                    source_uid,
                    target_uid: source_uid,
                    power_id: PowerType::AssistBoss.id(),
                    delta: -cost,
                    effect_type: sonettobuf::effect_type_enum::EffectType::Powerchange as i32,
                })
            });
            skills.push(QueuedPlayerAction {
                skill: invocation,
                source: PlayerActionSource::AssistBoss,
                grants_ex_point: false,
                composed_owners: Vec::new(),
                composed_outcomes: Vec::new(),
                before_rewards: std::mem::take(&mut pending_rewards),
                assist_payment,
                prelude: Vec::new(),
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
                .check_play_permission(play.hand_index, play.choice.as_deref())
                .map_err(|error| DrainError::Command(error.into()))?;
            crate::engine::manager::card::CardPlay::check_choice(
                card,
                play.chosen_skill_id,
                managers.catalog(),
            )
            .map_err(|error| DrainError::Command(error.into()))?;
        }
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
        let command = match op {
            PlayerCardOp::Move {
                from_index,
                to_index,
            } => {
                spent_action_points = spent_action_points.saturating_add(1);
                CardCommand::Move {
                    origin: CARD_PLAY_ORIGIN,
                    from_index,
                    to_index,
                }
            }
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
            if crate::engine::mechanic::card::CardMechanic.uses_action_point(
                &played.card,
                played.caster_uid,
                played.skill_id,
                managers,
                catalog,
            ) {
                spent_action_points = spent_action_points.saturating_add(1);
            }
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
                composed_owners: Vec::new(),
                composed_outcomes: Vec::new(),
                before_rewards: Vec::new(),
                assist_payment: None,
                prelude: Vec::new(),
            })
        }));
        append(&mut result, played);
        if let Some((owner_uid, delta)) = moved_ex_point {
            pending_rewards.push((owner_uid, delta));
        }
        if !composes_adjacent {
            continue;
        }
        let mut composed = drain::run(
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
        if skills.len() > skill_count {
            let queued = skills.last_mut().expect("a played card records its skill");
            queued.before_rewards.append(&mut pending_rewards);
            queued
                .composed_owners
                .extend(composed_owners.into_iter().map(|owner_uid| (owner_uid, 1)));
            let mut remaining = Vec::with_capacity(composed.outcomes.len());
            for outcome in std::mem::take(&mut composed.outcomes) {
                if matches!(
                    &outcome,
                    RuleOutcome::Card(changes)
                        if changes.kind == crate::engine::manager::card::CardChangeKind::Composed
                ) {
                    queued.composed_outcomes.push(outcome);
                } else {
                    remaining.push(outcome);
                }
            }
            composed.outcomes = remaining;
        } else {
            pending_rewards.extend(composed_owners.into_iter().map(|owner_uid| (owner_uid, 1)));
        }
        append(&mut result, composed);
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
    let refill_slots = if has_submission || managers.card.dealt_hand_limit_bonus() != 0 {
        RefillSlots::capture(managers, pool)
    } else {
        RefillSlots::default()
    };
    let mut queued_actions = managers
        .card
        .played()
        .iter()
        .map(|played| {
            let mut card = played.card.clone();
            card.skill_id = Some(played.skill_id);
            (
                played.card_index,
                crate::engine::round::command::PlayerQueuedAction::Card(Box::new(card)),
            )
        })
        .chain(managers.card.assist_actions().iter().map(|assist| {
            (
                assist.card_index,
                crate::engine::round::command::PlayerQueuedAction::AssistBoss(Box::new(
                    assist.card.clone(),
                )),
            )
        }))
        .collect::<Vec<_>>();
    queued_actions.sort_by_key(|(card_index, _)| *card_index);
    let actions = queued_actions
        .into_iter()
        .map(|(_, action)| action)
        .collect::<Vec<_>>();
    let (committed, mut extra_round_card_index) = if has_submission {
        super::queue::run_action_queue_committed_with_extra_round(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::round::command::PlayerActionQueue {
                team,
                emitter_uid,
                actions,
            },
            &selections,
            &skills,
            extra_grant,
        )?
    } else {
        (
            drain::run_event(
                managers,
                pool,
                catalog,
                determinism,
                context,
                BattleEvent::EmptyActionAreaResolving {
                    current_round: context.current_round,
                    team,
                    emitter_uid,
                },
            )?,
            None,
        )
    };
    skills.extend(committed.outcomes.iter().filter_map(|outcome| {
        let RuleOutcome::Card(changes) = outcome else {
            return None;
        };
        let action = changes.queued_use_card.as_ref()?.action.clone()?;
        Some(QueuedPlayerAction {
            skill: action,
            source: PlayerActionSource::Queued,
            grants_ex_point: false,
            composed_owners: Vec::new(),
            composed_outcomes: Vec::new(),
            before_rewards: Vec::new(),
            assist_payment: None,
            prelude: Vec::new(),
        })
    }));
    append(&mut result, committed);
    if !has_submission && skills.is_empty() {
        let extra_round_card_index =
            push_extra_round_use_card(managers, pool, extra_grant, 1, &mut result);
        return Ok(PlayerPhaseResult {
            drain: result,
            refill_slots,
            next_action_index: 1,
            extra_round_card_index,
            canceled_plays: Vec::new(),
            spent_action_points,
        });
    }
    let reserved_slots = (skills.len() + usize::from(!selections.is_empty())) as i32;
    let next_action_index = managers
        .card
        .queued_use_cards()
        .iter()
        .map(|queued| queued.card_index)
        .fold(reserved_slots, i32::max)
        .saturating_add(1);
    if !has_submission {
        extra_round_card_index =
            push_extra_round_use_card(managers, pool, extra_grant, next_action_index, &mut result);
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
    let mut canceled_plays = Vec::new();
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
            canceled_plays.extend(
                std::iter::once(queued)
                    .chain(skills)
                    .filter(|action| {
                        matches!(
                            action.source,
                            PlayerActionSource::Card
                                | PlayerActionSource::AssistBoss
                                | PlayerActionSource::Queued
                        )
                    })
                    .map(|action| action.skill.card_index),
            );
            return Ok(PlayerPhaseResult {
                drain: result,
                refill_slots,
                next_action_index,
                extra_round_card_index,
                canceled_plays,
                spent_action_points,
            });
        }
        let current_pool = pool
            .roster_changed(managers)
            .then(|| pool.runtime_view(managers));
        let pool = current_pool.as_ref().unwrap_or(pool);
        let QueuedPlayerAction {
            mut skill,
            source,
            grants_ex_point,
            composed_owners,
            composed_outcomes,
            before_rewards,
            assist_payment,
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
        let logic_target = match skill.target {
            crate::engine::skill::action::SkillTarget::LogicRule(code) => code,
            _ => catalog.logic_target(skill.plan.skill_id),
        };
        if source_alive
            && let crate::engine::skill::action::SkillTarget::Explicit(target_uid) = skill.target
            && managers.hp.current(target_uid) <= 0
        {
            if crate::engine::skill::target::uses_explicit_target(logic_target) {
                if let Some(replacement_uid) =
                    crate::engine::skill::target::TargetResolver::retarget_stale_explicit(
                        source_uid, target_uid, pool, managers,
                    )
                {
                    skill.target =
                        crate::engine::skill::action::SkillTarget::Explicit(replacement_uid);
                }
            } else if pool.team_type(target_uid).is_some() {
                skill.frame_target = Some(target_uid);
            }
        }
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
        result.outcomes.extend(composed_outcomes);
        let source_blocked = is_card_action
            && card_skill_is_blocked(managers, catalog, source_uid, skill.plan.skill_id);
        if !source_alive
            || source_blocked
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
            if let Some(delta) =
                card_play_resource_delta(managers, source_uid, grants_ex_point, is_ultimate)
            {
                rewards.push((source_uid, delta));
            }
            if is_card_action {
                canceled_plays.push(skill.card_index);
                let restore = source_alive && !source_blocked && is_ultimate;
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
        let composition_rewards =
            super::super::card_rewards::changes(CARD_PLAY_ORIGIN, composed_owners);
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
                    composition_rewards,
                    assist_payment,
                    prelude,
                },
            )?,
        );
    }
    Ok(PlayerPhaseResult {
        drain: result,
        refill_slots,
        next_action_index,
        extra_round_card_index,
        canceled_plays,
        spent_action_points,
    })
}

pub(in super::super) fn card_play_resource_delta(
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

pub(in super::super) fn run_card_composition_rewards(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    origin: CommandOrigin,
    rewards: impl IntoIterator<Item = (i64, i32)>,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for change in super::super::card_rewards::changes(origin, rewards) {
        append(
            &mut result,
            drain::run_command_group(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::ExPoint(
                    ExPointCommand::Change(change),
                ))],
            )?,
        );
    }
    Ok(result)
}
