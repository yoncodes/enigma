use super::*;
use crate::engine::fight::versions::FightVersion;
mod conversion;
mod opening;
mod post_action;

pub(super) use opening::{OPENING_DRAW_ORIGIN, settle_opening_deal};
pub use post_action::run_post_action_refill;
pub(crate) use post_action::{RefillSlots, runs_post_action_refill};

pub(super) struct OpeningRefillSeed {
    pub(super) draws: Vec<sonettobuf::CardInfo>,
}

pub fn run_device_card_persistence(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let indices = managers
        .card
        .hand()
        .iter()
        .enumerate()
        .filter_map(|(index, card)| {
            (card.temp_card.unwrap_or_default()
                && crate::engine::mechanic::card::CardMechanic.is_device_card(managers, card))
            .then_some(index)
        })
        .collect::<Vec<_>>();
    if indices.is_empty() {
        return Ok(DrainResult::default());
    }
    drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::PersistTemporary(CardPersistTemporary {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "DeviceCardPersistence"),
                },
                indices,
            }),
        ))],
    )
}

pub fn run_temporary_card_expiration(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::ExpireTemporary {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "TemporaryCardExpiration"),
                },
            },
        ))],
    )
}

#[cfg(test)]
/// Refills the normal hand deficit, then resolves composition and replacement rules.
pub fn run_round_refill(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    hand_size: usize,
    team_type: i32,
) -> Result<DrainResult, DrainError> {
    run_card_refill(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        hand_size,
        team_type,
        CardRefillStage::AfterActions,
        Vec::new(),
    )
}

pub(super) fn run_round_start_refill(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    hand_size: usize,
    team_type: i32,
) -> Result<DrainResult, DrainError> {
    run_card_refill(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        hand_size,
        team_type,
        CardRefillStage::RoundStart,
        Vec::new(),
    )
}

pub(super) fn run_opening_hand_refill(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    hand_size: usize,
    seed: OpeningRefillSeed,
) -> Result<DrainResult, DrainError> {
    run_card_refill(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        hand_size,
        1,
        CardRefillStage::Opening,
        seed.draws,
    )
}

fn run_card_refill(
    battle: BattleAccess<'_>,
    hand_size: usize,
    team_type: i32,
    stage: CardRefillStage,
    opening_draws: Vec<sonettobuf::CardInfo>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut opening_draws = opening_draws.into_iter();
    let mut result = begin_round_phase(RoundPhase::CardRefill);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "RoundRefill"),
    };
    if stage == CardRefillStage::AfterActions {
        append_round_phase(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::Card(
                    CardCommand::BeginPostActionRefill { origin },
                ))],
            )?,
        );
    }
    settle_adjacent_cards(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        origin,
        &mut result,
    )?;
    let card_mechanic = crate::engine::mechanic::card::CardMechanic;
    loop {
        let needs_normal_card = card_mechanic.refill_hand_len(managers, pool) < hand_size;
        let ready_normal = if stage == CardRefillStage::Opening {
            Vec::new()
        } else if needs_normal_card {
            crate::engine::mechanic::card::CardMechanic.normal_ultimate_cards(pool, managers)
        } else {
            Vec::new()
        };
        let ready_special = if matches!(
            stage,
            CardRefillStage::AfterActions | CardRefillStage::RoundStart
        ) {
            let ignores_draw_limit = card_mechanic.round_draw_waiver(managers, pool);
            card_mechanic
                .special_team_cards(pool, managers, managers.card.hand())
                .into_iter()
                .filter(|candidate| {
                    stage == CardRefillStage::AfterActions
                        || needs_normal_card
                        || ignores_draw_limit(candidate)
                })
                .filter(|candidate| {
                    !managers.card.team_cards().iter().any(|existing| {
                        existing.uid == candidate.uid && existing.skill_id == candidate.skill_id
                    })
                })
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        if !needs_normal_card && ready_normal.is_empty() && ready_special.is_empty() {
            break;
        }
        let ready_ultimates = pool
            .attacker_main
            .iter()
            .filter_map(|entity| {
                ready_normal
                    .iter()
                    .chain(&ready_special)
                    .find(|card| card.uid == Some(entity.uid))
                    .cloned()
            })
            .collect::<Vec<_>>();
        if needs_normal_card && ready_ultimates.is_empty() && managers.card.can_recycle_draw_pile()
        {
            let recycled = drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::Card(
                    CardCommand::RecycleDrawPile { origin, team_type },
                ))],
            )?;
            append_round_phase(&mut result, recycled);
            continue;
        }
        let ordered = managers.card.ordered_draw();
        let stock = ordered.map_or_else(|| managers.card.draw_pile(), std::slice::from_ref);
        let mut candidates = stock
            .iter()
            .filter(|card| {
                pool.entity(card.uid.unwrap_or_default())
                    .is_none_or(|entity| {
                        !crate::engine::mechanic::card::CardMechanic
                            .is_ultimate(managers, card, entity)
                    })
            })
            .cloned()
            .collect::<Vec<_>>();
        for ready in &ready_ultimates {
            if !candidates
                .iter()
                .any(|candidate| candidate.uid == ready.uid && candidate.skill_id == ready.skill_id)
            {
                candidates.push(ready.clone());
            }
        }
        let (card, configured_opening) =
            if needs_normal_card && let Some(card) = opening_draws.next() {
                (Some(card), true)
            } else if !needs_normal_card {
                (ready_ultimates.first().cloned(), false)
            } else if ordered.is_some() {
                (
                    determinism
                        .take_card_draw(&candidates)
                        .or_else(|| ready_ultimates.first().cloned())
                        .or_else(|| candidates.first().cloned()),
                    false,
                )
            } else if determinism.has_queued_card_draw() {
                (determinism.draw_cards(&candidates, 1).pop(), false)
            } else {
                (
                    ready_ultimates
                        .first()
                        .cloned()
                        .or_else(|| determinism.draw_cards(&candidates, 1).pop()),
                    false,
                )
            };
        let Some(card) = card else {
            break;
        };
        let is_ultimate = pool
            .entity(card.uid.unwrap_or_default())
            .is_some_and(|entity| {
                crate::engine::mechanic::card::CardMechanic.is_ultimate(managers, &card, entity)
            });
        let is_device = crate::engine::mechanic::card::CardMechanic.is_device_card(managers, &card);
        if is_ultimate
            && !ready_ultimates
                .iter()
                .any(|ready| ready.uid == card.uid && ready.skill_id == card.skill_id)
        {
            continue;
        }
        if !needs_normal_card && !is_ultimate && !configured_opening {
            continue;
        }
        let refill = drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::RefillOne(CardRefillOne {
                    origin,
                    card,
                    stage,
                    consume_draw_pile: !configured_opening && !is_ultimate && !is_device,
                    consume_deck: !configured_opening
                        && !is_ultimate
                        && !is_device
                        && managers.card.refill_consumes_deck(),
                }),
            ))],
        )?;
        let composed_owners = refill
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Card(changes) => Some(changes.composed_owners.as_slice()),
                _ => None,
            })
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        let has_composed = !composed_owners.is_empty();
        append_round_phase(&mut result, refill);
        let reward_owners = composed_owners
            .into_iter()
            .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(*owner_uid))
            .map(|owner_uid| (owner_uid, 1))
            .collect::<Vec<_>>();
        for reward in reward_owners {
            append_round_phase(
                &mut result,
                run_card_composition_rewards(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    origin,
                    [reward],
                )?,
            );
        }
        if has_composed {
            let mut cues = DrainResult::default();
            push_cues(&mut cues.frames, [RoundCue::CardsCompose { team_type }]);
            append_round_phase(&mut result, cues);
        }
    }
    if stage == CardRefillStage::AfterActions {
        let mut summary = DrainResult::default();
        push_cues(
            &mut summary.frames,
            [RoundCue::DeckCount {
                count: managers.card.deck_num(),
                team_type,
            }],
        );
        append_round_phase(&mut result, summary);
        append(
            &mut result,
            conversion::run(BattleAccess::new(
                managers,
                pool,
                catalog,
                determinism,
                context,
            ))?,
        );
    }
    Ok(result)
}

fn settle_adjacent_cards(
    battle: BattleAccess<'_>,
    origin: CommandOrigin,
    result: &mut DrainResult,
) -> Result<(), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let composition = drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::ComposeAdjacent { origin },
        ))],
    )?;
    let initial_composed = composition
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
    append_round_phase(
        result,
        run_card_composition_rewards(
            managers,
            pool,
            catalog,
            determinism,
            context,
            origin,
            initial_composed.into_iter().map(|owner_uid| (owner_uid, 1)),
        )?,
    );
    append_round_phase(result, composition);
    Ok(())
}

pub fn run_post_action_refill_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    drain::run_command_group(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Publish(BattleEvent::Kind(
            EventKind::PostActionRefill,
        ))],
    )
}

/// Emits the semantic round-deal cue without mutating card storage.
pub fn run_round_deal(team_type: i32) -> DrainResult {
    let mut result = DrainResult::default();
    push_cue(&mut result.frames, RoundCue::DealCards { team_type });
    result
}

pub fn run_ai_hand_refill(
    fight: &sonettobuf::Fight,
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    if !managers.card.ai_hand_managed() {
        return Ok(DrainResult::default());
    }
    let mut current_fight = fight.clone();
    managers.sync_entities(&mut current_fight);
    let candidates =
        crate::engine::manager::card::ai::living_enemy_normal_cards(&current_fight, &managers.hp);
    if candidates.is_empty() {
        return Ok(DrainResult::default());
    }
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "AiHandRefill"),
    };
    let mut defeated_uids: Vec<i64> = pool
        .defender_all
        .iter()
        .map(|entity| entity.uid)
        .chain(managers.entity.ordered_uids().filter(|uid| {
            managers.entity.team_type(*uid)
                == Some(crate::engine::fight::rules::Side::Defender.team_type())
        }))
        .filter(|&uid| managers.hp.current(uid) <= 0)
        .collect();
    defeated_uids.sort_unstable();
    defeated_uids.dedup();
    let defeated: std::sync::Arc<[i64]> = defeated_uids.into();
    let mut result = DrainResult::default();
    let mut merged_owners = Vec::new();
    let max_draws = crate::engine::manager::card::DEFENDER_HAND_SIZE * 4;
    for _ in 0..max_draws {
        if managers.card.ai_hand_len() >= crate::engine::manager::card::DEFENDER_HAND_SIZE {
            break;
        }
        let Some(card) = determinism
            .take_ai_card_draw(&candidates)
            .or_else(|| determinism.draw_random_ai_card(&candidates))
        else {
            break;
        };
        let draw = drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::RefillAiHandOne(crate::engine::manager::card::CardRefillAiHandOne {
                    origin,
                    card,
                    defeated: defeated.clone(),
                }),
            ))],
        )?;
        merged_owners.extend(
            draw.outcomes
                .iter()
                .filter_map(|outcome| match outcome {
                    RuleOutcome::Card(changes) => Some(changes.composed_owners.as_slice()),
                    _ => None,
                })
                .flatten()
                .copied(),
        );
        append(&mut result, draw);
    }
    let composed_owners = merged_owners
        .into_iter()
        .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(*owner_uid))
        .map(|owner_uid| (owner_uid, 1))
        .collect::<Vec<_>>();
    for rewards in composed_owners.chunk_by(|left, right| left.0 == right.0) {
        let ops = rewards.iter().copied().flat_map(|reward| {
            super::card_rewards::changes(origin, [reward])
                .into_iter()
                .map(|change| {
                    RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Change(change)))
                })
        });
        append(
            &mut result,
            drain::run_command_group(managers, pool, catalog, determinism, context, ops)?,
        );
    }
    Ok(result)
}

pub fn run_ai_queue_refresh(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    cards: Vec<sonettobuf::CardInfo>,
) -> Result<DrainResult, DrainError> {
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "AiQueueRefresh"),
    };
    let mut ops = vec![RuleOp::Command(BattleCommand::Card(
        CardCommand::RefreshAiQueue(CardRefreshAiQueue { origin, cards }),
    ))];
    if let Some(indices) = determinism.take_ai_play_indices() {
        ops.push(RuleOp::Command(BattleCommand::Card(
            CardCommand::CommitAiQueueSlots(crate::engine::manager::card::CardCommitAiQueueSlots {
                origin,
                indices,
            }),
        )));
    }
    drain::run(managers, pool, catalog, determinism, context, ops)
}

pub fn run_entity_card_cleanup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: impl IntoIterator<Item = i64>,
) -> Result<DrainResult, DrainError> {
    let mut result = begin_round_phase(RoundPhase::EntityCardCleanup);
    append_entity_card_cleanup(
        &mut result,
        BattleAccess::new(managers, pool, catalog, determinism, context),
        owner_uids,
        CardCommand::remove_owner,
    )?;
    Ok(result)
}

pub(super) fn append_entity_card_cleanup(
    result: &mut DrainResult,
    battle: BattleAccess<'_>,
    owner_uids: impl IntoIterator<Item = i64>,
    removal: impl Fn(crate::engine::manager::card::CardRemoveOwner) -> CardCommand,
) -> Result<(), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut composed_owners = Vec::new();
    for owner_uid in owner_uids {
        if managers.hp.current(owner_uid) > 0 {
            continue;
        }
        let Some(team_type) = pool
            .team_type(owner_uid)
            .or_else(|| managers.buff.team_type(owner_uid))
        else {
            continue;
        };
        let cleanup = drain::run_command_group(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(removal(
                crate::engine::manager::card::CardRemoveOwner {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "EntityCardCleanup"),
                    },
                    owner_uid,
                    team_type,
                },
            )))],
        )?;
        composed_owners.extend(
            cleanup
                .outcomes
                .iter()
                .filter_map(|outcome| match outcome {
                    RuleOutcome::Card(changes) => Some(changes.composed_owners.as_slice()),
                    _ => None,
                })
                .flatten()
                .copied(),
        );
        result.outcomes.extend(cleanup.outcomes);
        result.events.extend(cleanup.events);
        result
            .frames
            .first_mut()
            .expect("card-cleanup phase has a root")
            .items
            .extend(
                cleanup
                    .frames
                    .into_iter()
                    .map(|frame| FrameItem::Child(Box::new(frame))),
            );
    }
    if !composed_owners.is_empty() {
        let reward_owners = composed_owners
            .into_iter()
            .filter(|uid| managers.ex_point.gains_composition_ex_point(*uid))
            .map(|uid| (uid, 1))
            .collect::<Vec<_>>();
        append_round_phase(
            result,
            run_card_composition_rewards(
                managers,
                pool,
                catalog,
                determinism,
                context,
                CARD_PLAY_ORIGIN,
                reward_owners,
            )?,
        );
    }
    Ok(())
}
