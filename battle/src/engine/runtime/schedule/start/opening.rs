use super::policy::RoundStartVersionPolicy;
use super::*;

pub(super) struct OpeningState {
    pub(super) owner_uids: Vec<i64>,
    pub(super) setup_owner_uids: Vec<i64>,
    pub(super) condition_owner_uids: Vec<i64>,
    existing_duration_snapshot: Vec<(i64, i64)>,
    pub(super) opening_ultimate_cards: Vec<sonettobuf::CardInfo>,
    pub(super) opening_fields: drain::OpeningFields,
    pub(super) opening_late_ran: bool,
    pub(super) opening_condition_timers: Vec<(i64, i64)>,
}

impl OpeningState {
    pub(super) fn new(
        managers: &BattleManagers,
        pool: &TargetPool,
        policy: RoundStartVersionPolicy,
    ) -> Self {
        let owner_uids = living_attacker_uids(managers, pool);
        let setup_owner_uids = round_start_setup_owner_uids(&owner_uids, 1);
        let existing_duration_snapshot = duration_snapshot(managers, &owner_uids);
        let mut condition_owner_uids = setup_owner_uids.clone();
        if policy.include_assist_boss_in_opening_conditions {
            condition_owner_uids
                .extend(pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID));
        }
        Self {
            owner_uids,
            setup_owner_uids,
            condition_owner_uids,
            existing_duration_snapshot,
            opening_ultimate_cards: Vec::new(),
            opening_fields: drain::OpeningFields::default(),
            opening_late_ran: false,
            opening_condition_timers: Vec::new(),
        }
    }

    pub(super) fn capture_opening_duration_snapshot(
        &self,
        managers: &BattleManagers,
    ) -> Vec<(i64, i64)> {
        duration_snapshot(managers, &self.owner_uids)
            .into_iter()
            .filter(|entry| !self.existing_duration_snapshot.contains(entry))
            .collect()
    }

    fn refresh_opening_ultimates(&mut self, managers: &BattleManagers, pool: &TargetPool) {
        let card_mechanic = crate::engine::mechanic::card::CardMechanic;
        let normal = card_mechanic.normal_ultimate_cards(pool, managers);
        let special = card_mechanic.special_team_cards(pool, managers, &[]);
        self.opening_ultimate_cards = pool
            .attacker_main
            .iter()
            .filter_map(|entity| {
                self.opening_ultimate_cards
                    .iter()
                    .chain(&normal)
                    .chain(&special)
                    .find(|card| card.uid == Some(entity.uid))
                    .cloned()
            })
            .collect();
    }
}

pub(super) struct OpeningCardDeal {
    hand_limit: crate::engine::mechanic::card::DealLimit,
    dealt_cards: Vec<sonettobuf::CardInfo>,
    opening_draws: Vec<sonettobuf::CardInfo>,
}

pub(super) fn living_attacker_uids(managers: &BattleManagers, pool: &TargetPool) -> Vec<i64> {
    pool.attacker_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect()
}

pub(super) fn run_conduit_initializations(
    battle: BattleAccess<'_>,
    result: &mut DrainResult,
) -> Result<(), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let conduit_initializations = managers
        .conduit
        .initialization_commands()
        .into_iter()
        .map(|command| RuleOp::Command(BattleCommand::Conduit(command)))
        .collect::<Vec<_>>();
    if !conduit_initializations.is_empty() {
        append(
            result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                conduit_initializations,
            )?,
        );
    }
    Ok(())
}

pub(super) fn run_prelude_stages(
    battle_catalog: crate::catalog::BattleCatalog,
    battle: BattleAccess<'_>,
    state: &mut OpeningState,
    result: &mut DrainResult,
) -> Result<(), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    for stage in [SetupStage::BattleStart, SetupStage::EnterFight] {
        append(
            result,
            drain::run_setup_stage(
                managers,
                pool,
                catalog,
                determinism,
                context,
                stage,
                setup_priority::DEFAULT,
            )?,
        );
        state.refresh_opening_ultimates(managers, pool);
        if stage == SetupStage::EnterFight {
            append(
                result,
                run_wave_start_triggers(
                    battle_catalog,
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    1,
                )?,
            );
            append(
                result,
                run_round_start_triggers(
                    battle_catalog,
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    1,
                )?,
            );
        }
    }
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::Unconditional,
            setup_priority::DEFAULT,
        )?,
    );
    Ok(())
}

pub(super) fn append_v6_conduit_reset(
    battle: BattleAccess<'_>,
    settlement: &mut DrainResult,
) -> Result<(), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let reset = managers
        .conduit
        .opening_reset_commands()
        .into_iter()
        .map(|command| RuleOp::Command(BattleCommand::Conduit(command)))
        .collect::<Vec<_>>();
    if !reset.is_empty() {
        append_round_phase(
            settlement,
            drain::run(managers, pool, catalog, determinism, context, reset)?,
        );
    }
    Ok(())
}

pub(super) fn run_opening_card_setup(
    battle: BattleAccess<'_>,
    result: &mut DrainResult,
    opening_ultimate_cards: &[sonettobuf::CardInfo],
    card_setup: OpeningSource,
    hand_size: usize,
    policy: RoundStartVersionPolicy,
) -> Result<OpeningCardDeal, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let (mut setup, configured) = match card_setup {
        OpeningSource::Standard(setup) => (setup, false),
        OpeningSource::Configured(setup) => (setup, true),
    };
    let card_mechanic = crate::engine::mechanic::card::CardMechanic;
    let opening_ultimate_cards = if policy.resolve_v7_opening_ultimates {
        deal::v7_opening_ultimates(managers, pool, opening_ultimate_cards)
    } else {
        opening_ultimate_cards.to_vec()
    };
    let (opening_team_cards, opening_dealt_ultimates): (Vec<_>, Vec<_>) =
        opening_ultimate_cards.into_iter().partition(|card| {
            policy.partition_limit_ignoring_ultimates
                && card_mechanic.ultimate_ignores_limit(
                    managers,
                    card.uid.unwrap_or_default(),
                    card.skill_id.unwrap_or_default(),
                )
        });
    let raw_hand_size = hand_size;
    let hand_limit = card_mechanic.opening_deal_limit(raw_hand_size, managers, pool);
    let hand_size = hand_limit.hand_size;
    let mut opening_draws = Vec::new();
    setup.hand.retain(|card| {
        pool.entity(card.uid.unwrap_or_default())
            .is_none_or(|entity| !card_mechanic.is_ultimate(managers, card, entity))
    });
    if !configured {
        let ultimate_slots = opening_dealt_ultimates
            .iter()
            .filter(|card| card_mechanic.counts_toward_hand_limit(card, managers, pool))
            .count();
        let seeded_normal_limit = hand_size.saturating_sub(ultimate_slots);
        let mut normal_cards = 0;
        setup.hand.retain(|card| {
            if !card_mechanic.counts_toward_hand_limit(card, managers, pool) {
                return true;
            }
            normal_cards += 1;
            if normal_cards <= seeded_normal_limit {
                true
            } else {
                if normal_cards > raw_hand_size {
                    opening_draws.push(card.clone());
                }
                false
            }
        });
    }
    setup.hand.splice(0..0, opening_dealt_ultimates);
    let free_deal_count = setup
        .hand
        .iter()
        .filter(|card| card_mechanic.counts_toward_hand_limit(card, managers, pool))
        .count();
    let initial_deck_num = setup.deck_num;
    let supplemental =
        determinism.draw_cards(&setup.draw_pile, hand_size.saturating_sub(free_deal_count));
    let normal_deck_draws = supplemental
        .iter()
        .filter(|card| !card_mechanic.is_device_card(managers, card))
        .count();
    append(
        result,
        drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(CardCommand::Setup(
                setup,
            )))],
        )?,
    );
    let supplemental =
        (!supplemental.is_empty()).then_some(crate::engine::manager::card::CardOpeningDraw {
            origin: super::refill::OPENING_DRAW_ORIGIN,
            cards: supplemental,
            normal_deck_draws,
        });
    let dealt_cards = if policy.settle_opening_deal_phase {
        push_cue(&mut result.frames, RoundCue::EnterFightDeal);
        let (deal, cards) = super::refill::settle_opening_deal(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            supplemental,
        )?;
        if configured {
            let count = card_mechanic.refill_hand_len(managers, pool);
            if count > hand_size {
                return Err(DrainError::ConfiguredOpeningHandTooLarge {
                    count,
                    limit: hand_size,
                });
            }
        }
        append(result, deal);
        cards
    } else {
        if let Some(draw) = supplemental {
            append(
                result,
                drain::run(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    [RuleOp::Command(BattleCommand::Card(
                        CardCommand::DealOpening(draw),
                    ))],
                )?,
            );
        }
        if !opening_team_cards.is_empty() {
            append(
                result,
                drain::run(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    [RuleOp::Command(BattleCommand::Card(
                        CardCommand::SetTeamCards(crate::engine::manager::card::CardSetTeamCards {
                            origin: CommandOrigin {
                                domain: RuleDomain::Lifecycle,
                                key: DefinitionKey::new(0, "OpeningTeamCards"),
                            },
                            cards: opening_team_cards,
                        }),
                    ))],
                )?,
            );
        }
        managers.card.begin_opening_deal(policy.version);
        let cards = managers.card.hand().to_vec();
        push_cue(&mut result.frames, RoundCue::EnterFightDeal);
        let mut deck_counts = Vec::new();
        if initial_deck_num > 0 {
            deck_counts.push(RoundCue::DeckCount {
                count: initial_deck_num,
                team_type: 1,
            });
        }
        deck_counts.push(RoundCue::DeckCount {
            count: managers.card.deck_num(),
            team_type: 1,
        });
        push_cues(&mut result.frames, deck_counts);
        cards
    };
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::AfterRoundStart,
            setup_priority::DEFAULT,
        )?,
    );
    Ok(OpeningCardDeal {
        hand_limit,
        dealt_cards,
        opening_draws,
    })
}

pub(super) fn run_opening_post_deal_tail(
    battle: BattleAccess<'_>,
    result: &mut DrainResult,
    mut deal: OpeningCardDeal,
    policy: RoundStartVersionPolicy,
) -> Result<Vec<sonettobuf::CardInfo>, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let opening_refill = super::run_opening_hand_refill(
        managers,
        pool,
        catalog,
        determinism,
        context,
        deal.hand_limit.hand_size,
        super::OpeningRefillSeed {
            draws: deal.opening_draws,
        },
    )?;
    let dealt_slots = if deal.hand_limit.skill_slots != 0 && policy.track_borrowed_skill_slots {
        deal.hand_limit.dealt_skill_slots(
            crate::engine::mechanic::card::CardMechanic.refill_hand_len(managers, pool),
            0,
        )
    } else {
        0
    };
    determinism.clear_card_draws();
    append(result, opening_refill);
    let owner_uids = living_attacker_uids(managers, pool);
    let reaction_duration = if policy.track_opening_card_durations {
        drain::opening_round_start_card_duration(managers, &owner_uids)
    } else {
        None
    };
    let card_duration = if policy.track_opening_card_durations {
        buff_act::add_sp_temp_card::opening_duration(managers, &owner_uids)
    } else {
        None
    };
    append(
        result,
        drain::run_group_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::RoundStartCard),
            drain::ReactionLane::BuffActs,
            Some(&owner_uids),
        )?,
    );
    append(
        result,
        drain::run_group_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::RoundStartCard),
            drain::ReactionLane::Skills,
            Some(&owner_uids),
        )?,
    );
    append(
        result,
        super::sovereign::run_unlock(managers, pool, catalog, determinism, context)?,
    );
    append(
        result,
        drain::run_round_start_card_duration(
            managers,
            pool,
            catalog,
            determinism,
            context,
            reaction_duration,
        )?,
    );
    append(
        result,
        run_opening_ai_hand_compose(managers, pool, catalog, determinism, context)?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::RoundStart,
            setup_priority::ROUND_START_THRESHOLD,
        )?,
    );
    append(
        result,
        drain::run_round_start_card_duration(
            managers,
            pool,
            catalog,
            determinism,
            context,
            card_duration,
        )?,
    );
    append(
        result,
        run_card_energy_allocation(managers, pool, catalog, determinism, context, 1)?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::CardSetup,
            setup_priority::DEFAULT,
        )?,
    );
    append(
        result,
        drain::run_setup_stage(
            managers,
            pool,
            catalog,
            determinism,
            context,
            SetupStage::EnterBattleStatic,
            setup_priority::DEFAULT,
        )?,
    );
    push_cue(
        &mut result.frames,
        RoundCue::DeckCount {
            count: managers.card.deck_num(),
            team_type: 1,
        },
    );
    deal.dealt_cards.extend_from_slice(managers.card.refilled());
    if managers.card.has_hand_limit_to_settle(dealt_slots) {
        append(
            result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::Card(
                    CardCommand::ClearHandLimit {
                        origin: HAND_LIMIT_CLEANUP_ORIGIN,
                        dealt_slots,
                    },
                ))],
            )?,
        );
    }
    append(
        result,
        run_ai_preparation(managers, pool, catalog, determinism, context)?,
    );
    Ok(deal.dealt_cards)
}

fn run_opening_ai_hand_compose(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    if !managers.card.ai_hand_managed() {
        return Ok(DrainResult::default());
    }
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "OpeningAiHandCompose"),
    };
    let mut result = drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::ComposeAiHand { origin },
        ))],
    )?;
    let composed_owners = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Card(changes) => Some(changes.composed_owners.as_slice()),
            _ => None,
        })
        .flatten()
        .copied()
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

pub(super) fn start_action_phase(
    battle: BattleAccess<'_>,
    mut settlement: DrainResult,
    setup_owner_uids: &[i64],
    opening_late_ran: &mut bool,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let health = opening_health::settle(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        setup_owner_uids,
        opening_late_ran,
    )?;
    let mut opening = DrainResult::default();
    if let Some(health) = health {
        append(&mut opening, settlement);
        append(&mut opening, health.losses);
        settlement = begin_round_phase(RoundPhase::RoundStartSettlement);
        append_round_phase(&mut settlement, health.capacity);
    }

    append_round_phase(
        &mut settlement,
        run_action_phase_start(managers, pool, catalog, determinism, context, 1)?,
    );
    append(&mut opening, settlement);
    Ok(opening)
}

pub(super) fn append_parent_late_setup(
    battle: BattleAccess<'_>,
    losses: &mut DrainResult,
    setup_owner_uids: &[i64],
    opening_late_ran: &mut bool,
) -> Result<(), DrainError> {
    let late_setup = drain::run_opening_parent_late_setup(
        battle.managers,
        battle.pool,
        battle.catalog,
        battle.determinism,
        battle.context,
        setup_owner_uids,
    )?;
    append_opening_round_phase(losses, late_setup);
    *opening_late_ran = true;
    Ok(())
}
