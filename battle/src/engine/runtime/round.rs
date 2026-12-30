use crate::engine::fight::rules::Side;
use crate::engine::fight::versions::{FightVersion, WireProfile};
use crate::engine::runtime::drain::BattleAccess;
use sonettobuf::{BeginRoundRequest, Fight, FightRound, FightStep};

use crate::engine::{
    manager::card::CardCommand,
    round::{
        command::{RoundCommand, commands_from_opers},
        outcome::{
            BattleOutcome, battle_ended, battle_outcome, finish_if_battle_ended,
            round_end_win_target_defeated, round_limit_reached, round_limit_reached_at,
            should_advance_wave, survival_round_reached, survival_round_reached_at,
        },
        state::{
            RoundCardSnapshotPolicy, continuation_round_shell, next_action_points, next_round_shell,
        },
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

use super::{
    BattleRuntime, determinism::RoundDeterminism, drain, executor, project_result, schedule,
};

struct WaveTransition {
    pool: crate::engine::skill::target::TargetPool,
    entering_uids: Vec<i64>,
    steps: Vec<FightStep>,
}

struct WaveState<'a> {
    fight: &'a mut Fight,
    managers: &'a mut crate::engine::manager::BattleManagers,
    catalog: &'a mut crate::engine::skill::effect::SkillEffectCatalog,
}

fn advance_wave_transition(
    wave: WaveState<'_>,

    battle_catalog: crate::catalog::BattleCatalog,
    pool: &crate::engine::skill::target::TargetPool,
    round: i32,
    wire: WireProfile,
) -> Result<Option<WaveTransition>, String> {
    let WaveState {
        fight,
        catalog,
        managers,
    } = wave;
    if !should_advance_wave(fight, pool, managers) {
        return Ok(None);
    }
    sync_attacker_team_state(fight, managers.card.deck_num(), managers.player.power());
    let Some(change) = managers
        .advance_wave(fight, round)
        .map_err(|error| error.to_string())?
    else {
        return Ok(None);
    };
    let entering_uids = change.entering_uids.clone();
    battle_catalog.extend_skill_entities(
        catalog,
        crate::engine::manager::wave::entering_entities(&change),
    );
    let pool =
        crate::engine::skill::target::TargetPool::from_fight_with_catalog(battle_catalog, fight);
    let steps = project_result(
        schedule::run_wave_entry(change).map_err(|error| format!("{error:?}"))?,
        wire,
    )?;
    Ok(Some(WaveTransition {
        pool,
        entering_uids,
        steps,
    }))
}

impl BattleRuntime {
    pub fn build_player_action_steps(
        &mut self,
        plays: Vec<crate::engine::manager::card::CardPlay>,
        determinism: &mut RoundDeterminism,
        team: i32,
        emitter_uid: i64,
    ) -> Result<Vec<FightStep>, String> {
        let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
            self.catalog_data
                .expect("battle runtime was not constructed with a catalog"),
            &self.fight,
        );
        let result = schedule::run_player_action_queue(
            BattleAccess::new(
                &mut self.managers,
                &pool,
                &self.catalog,
                determinism,
                crate::engine::skill::target::TargetContext::default(),
            ),
            plays,
            team,
            emitter_uid,
        )
        .map_err(|error| format!("{error:?}"))?;
        crate::engine::packet::timeline::project(&result.frames, self.wire)
            .map_err(|error| format!("{error:?}"))
    }

    pub(super) fn build_begin_round_from_schedule(
        &mut self,
        request: &BeginRoundRequest,
    ) -> Result<FightRound, String> {
        let battle_catalog = self
            .catalog_data
            .expect("battle runtime was not constructed with a catalog");
        let active_round = self.round_state.cur_round;
        let action_round = self.round_state.begin_round();
        self.cloth_redealt = false;
        self.fight.cur_round = Some(self.round_state.cur_round);
        self.managers.cloth_skill.begin_round();
        if let Some(attacker) = self.fight.attacker.as_mut() {
            self.managers.cloth_skill.project(&mut attacker.skill_infos);
        }
        // Next-round start mechanics ran at the end of the preceding command and already own
        // this round's reaction quotas. Reset the remaining per-action manager state here.
        self.managers.begin_action_round();
        let current_card_skills = self
            .managers
            .card
            .hand()
            .iter()
            .chain(self.managers.card.draw_pile())
            .chain(self.managers.card.team_cards())
            .filter_map(|card| card.skill_id)
            .filter(|skill_id| *skill_id > 0)
            .chain(self.determinism.card_play_skill_ids())
            .chain(match action_round {
                crate::engine::round::state::ActionRound::AlliedExtra(grant) => {
                    Some(grant.skill.skill_id)
                }
                crate::engine::round::state::ActionRound::Standard => None,
            })
            .collect::<Vec<_>>();
        battle_catalog.extend_skill_roots(
            &mut self.catalog,
            current_card_skills,
            std::iter::empty(),
        );
        let captured_ai_choices = self.determinism.take_ai_skills();
        if let Some(choices) = &captured_ai_choices {
            battle_catalog.extend_skill_roots(
                &mut self.catalog,
                choices.iter().map(|choice| choice.skill_id),
                std::iter::empty(),
            );
        }
        let mut ai_turn = schedule::AiTurnPlan::new(
            action_round,
            captured_ai_choices,
            self.managers.card.ai_queue(),
        )?;
        let catalog = &mut self.catalog;
        let mut pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
            self.catalog_data
                .expect("battle runtime was not constructed with a catalog"),
            &self.fight,
        );
        let mut context = crate::engine::skill::target::TargetContext {
            battle_id: self.fight.battle_id.unwrap_or_default(),
            current_round: self.round_state.cur_round,
            ..Default::default()
        };
        let settlement_context = crate::engine::skill::target::TargetContext {
            current_round: active_round,
            ..context
        };
        let commands = commands_from_opers(&request.opers);
        let fight_version = self.wire.version;
        let wire = self.wire;

        let device_operations = &request.devices_opers;

        let schedule::PlayerPhaseResult {
            drain: player,
            refill_slots,
            next_action_index,
            extra_round_card_index,
            canceled_plays,
            spent_action_points,
        } = match action_round {
            crate::engine::round::state::ActionRound::AlliedExtra(grant) => {
                schedule::run_extra_round_player_phase(
                    &self.fight,
                    BattleAccess::new(
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        settlement_context,
                    ),
                    commands.iter().cloned(),
                    device_operations,
                    1,
                    crate::engine::manager::emitter::UID,
                    grant,
                )
            }
            crate::engine::round::state::ActionRound::Standard => schedule::run_player_phase(
                &self.fight,
                BattleAccess::new(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    settlement_context,
                ),
                commands.iter().cloned(),
                device_operations,
                1,
                crate::engine::manager::emitter::UID,
            ),
        }
        .map_err(|error| format!("{error:?}"))?;
        schedule::sync_cycle_roster(&mut self.fight, &mut self.managers, &mut pool, &player);
        let ended_by_player = battle_ended(&self.fight, &pool, &self.managers);
        let conduit_context = selected_enemy_target(&commands, &pool)
            .map(
                |runtime_target_uid| crate::engine::skill::target::TargetContext {
                    runtime_target_uid,
                    ..settlement_context
                },
            )
            .unwrap_or(settlement_context);
        let conduit = if ended_by_player {
            Default::default()
        } else {
            schedule::run_conduit_phase(
                battle_catalog,
                crate::engine::runtime::schedule::ConduitPhase {
                    fight: &self.fight,
                    operations: device_operations,
                },
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                conduit_context,
            )
            .map_err(|error| format!("{error:?}"))?
        };
        schedule::sync_cycle_roster(&mut self.fight, &mut self.managers, &mut pool, &conduit);
        let ended_before_impromptu = battle_ended(&self.fight, &pool, &self.managers);
        let impromptu = schedule::run_impromptu(
            &mut self.managers,
            &pool,
            catalog,
            &mut self.determinism,
            settlement_context,
            1,
            crate::engine::manager::emitter::UID,
        )
        .map_err(|error| format!("{error:?}"))?;
        let card_energy_finalized = impromptu.card_energy_finalized;
        let impromptu = impromptu.drain;
        schedule::sync_cycle_roster(&mut self.fight, &mut self.managers, &mut pool, &impromptu);
        let ended_by_impromptu =
            !ended_before_impromptu && battle_ended(&self.fight, &pool, &self.managers);
        let extra_round_skill = schedule::run_extra_round_skill(
            &self.fight,
            BattleAccess::new(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
            ),
            action_round,
            next_action_index,
        )
        .map_err(|error| format!("{error:?}"))?;
        let mut player_canceled = match fight_version {
            FightVersion::V7 => canceled_plays,
            FightVersion::V6 => Vec::new(),
        };
        if fight_version == FightVersion::V7
            && let Some(card_index) = extra_round_card_index
            && extra_round_skill.outcomes.is_empty()
        {
            player_canceled.push(card_index);
        }
        apply_cloth_power(&mut self.managers, &player, &player_canceled);
        apply_cloth_power(&mut self.managers, &impromptu, &[]);
        let ended_by_extra_action = !extra_round_skill.outcomes.is_empty()
            && battle_ended(&self.fight, &pool, &self.managers);
        self.objectives.record_player_round(
            &commands,
            catalog,
            [&player, &impromptu, &extra_round_skill],
            ended_by_player || ended_by_impromptu || ended_by_extra_action,
        );
        let action_phase_end = schedule::run_action_phase_end(
            &mut self.managers,
            &pool,
            catalog,
            &mut self.determinism,
            conduit_context,
            1,
        )
        .map_err(|error| format!("{error:?}"))?;
        let card_energy_clear = schedule::run_pending_card_energy_clear(
            &mut self.managers,
            &pool,
            catalog,
            &mut self.determinism,
            context,
            card_energy_finalized,
        )
        .map_err(|error| format!("{error:?}"))?;
        let refill_limit = crate::engine::mechanic::card::CardMechanic.refill_limit(
            crate::engine::manager::card::start::hand_size(&self.fight, fight_version),
            &self.managers,
            &pool,
        );
        let ended_during_attacker_actions = battle_ended(&self.fight, &pool, &self.managers);
        let mut defender_reserve_entered_before_ai = false;
        let record_defender_reserve_entry =
            |entered: &mut bool,
             drain: &crate::engine::runtime::drain::DrainResult,
             entity: &crate::engine::manager::entity::EntityManager| {
                if !*entered {
                    *entered = drain.events.iter().any(|event| {
                        matches!(
                            event,
                            crate::engine::event::payload::BattleEvent::EntityEntered {
                                target_uid,
                                entry: crate::engine::event::payload::EntityEntry::Reserve,
                            } if entity.team_type(*target_uid)
                                == Some(Side::Defender.team_type())
                        )
                    });
                }
            };
        for drain in [
            &player,
            &conduit,
            &impromptu,
            &extra_round_skill,
            &action_phase_end,
            &card_energy_clear,
        ] {
            record_defender_reserve_entry(
                &mut defender_reserve_entered_before_ai,
                drain,
                &self.managers.entity,
            );
        }
        ai_turn.observe(&player);
        let mut fight_steps = project_result(player, wire)?;
        ai_turn.observe(&conduit);
        fight_steps.extend(project_result(conduit, wire)?);
        ai_turn.observe(&impromptu);
        fight_steps.extend(project_result(impromptu, wire)?);
        fight_steps.extend(project_result(extra_round_skill, wire)?);
        fight_steps.extend(project_result(action_phase_end, wire)?);
        ai_turn.observe(&card_energy_clear);
        fight_steps.extend(project_result(card_energy_clear, wire)?);
        let attacker_settlement = if ended_during_attacker_actions {
            schedule::run_finished_attacker_settlement(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                settlement_context,
            )
        } else {
            schedule::run_attacker_round_end(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                settlement_context,
            )
        }
        .map_err(|error| format!("{error:?}"))?;
        record_defender_reserve_entry(
            &mut defender_reserve_entered_before_ai,
            &attacker_settlement,
            &self.managers.entity,
        );
        ai_turn.observe(&attacker_settlement);
        fight_steps.extend(project_result(attacker_settlement, wire)?);
        let expiration = schedule::run_temporary_card_expiration(
            &mut self.managers,
            &pool,
            catalog,
            &mut self.determinism,
            context,
        )
        .map_err(|error| format!("{error:?}"))?;
        record_defender_reserve_entry(
            &mut defender_reserve_entered_before_ai,
            &expiration,
            &self.managers.entity,
        );
        ai_turn.observe(&expiration);
        fight_steps.extend(project_result(expiration, wire)?);
        let ended_after_attacker_settlement = battle_ended(&self.fight, &pool, &self.managers);
        if ended_after_attacker_settlement {
            let transition = schedule::run_terminal_attacker_transition(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                settlement_context,
            )
            .map_err(|error| format!("{error:?}"))?;
            fight_steps.extend(project_result(transition, wire)?);
        }
        let wave_defeated_after_attacker_settlement =
            crate::engine::round::outcome::defenders_defeated(&pool, &self.managers);
        let runs_phase_two = !ended_after_attacker_settlement;
        let post_action_refill =
            refill_slots.plan(&self.fight, &self.managers, &pool, &refill_limit);
        let needs_refill = post_action_refill.needs_deal;
        let phase_two_refill_deferred = needs_refill && !runs_phase_two;
        if runs_phase_two {
            let refill_settlement = schedule::run_post_action_refill_settlement(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
            )
            .map_err(|error| format!("{error:?}"))?;
            record_defender_reserve_entry(
                &mut defender_reserve_entered_before_ai,
                &refill_settlement,
                &self.managers.entity,
            );
            ai_turn.observe(&refill_settlement);
            fight_steps.extend(project_result(refill_settlement, wire)?);
        }
        if needs_refill && runs_phase_two {
            fight_steps.extend(project_result(
                schedule::run_round_deal(Side::Defender.team_type()),
                wire,
            )?);
        }
        let defeated_defender_slots = self
            .managers
            .entity
            .defeated_main_uids(Side::Defender.team_type(), &self.managers.hp);
        let promotions = if ended_during_attacker_actions {
            Default::default()
        } else {
            self.managers.promote_reserves(&mut self.fight)
        };
        let defender_reserve_entry =
            !ended_after_attacker_settlement && promotions.is_regular_defender_entry();
        self.objectives.record_promotions(promotions.promotions());
        if !promotions.is_empty() {
            self.managers.sync_roster(&self.fight);
            pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
                self.catalog_data
                    .expect("battle runtime was not constructed with a catalog"),
                &self.fight,
            );
            let promotion = if defender_reserve_entry {
                schedule::run_defender_reserve_entries(
                    BattleAccess::new(
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        settlement_context,
                    ),
                    &promotions,
                    &defeated_defender_slots,
                )
            } else {
                schedule::run_promotions(
                    &pool,
                    &mut self.managers,
                    catalog,
                    &mut self.determinism,
                    settlement_context,
                    &promotions,
                )
            }
            .map_err(|error| format!("{error:?}"))?;
            record_defender_reserve_entry(
                &mut defender_reserve_entered_before_ai,
                &promotion,
                &self.managers.entity,
            );
            ai_turn.observe(&promotion);
            fight_steps.extend(project_result(promotion, wire)?);
        }
        if !ended_after_attacker_settlement {
            let defeated_owners = pool
                .attacker_all
                .iter()
                .filter(|entity| self.managers.hp.current(entity.uid) <= 0)
                .map(|entity| entity.uid)
                .chain(
                    pool.defender_all
                        .iter()
                        .filter(|entity| self.managers.hp.current(entity.uid) <= 0)
                        .filter(|entity| {
                            !defender_reserve_entry
                                || !defeated_defender_slots.contains(&entity.uid)
                        })
                        .map(|entity| entity.uid),
                )
                .collect::<Vec<_>>();
            let card_cleanup = schedule::run_entity_card_cleanup(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
                defeated_owners,
            )
            .map_err(|error| format!("{error:?}"))?;
            record_defender_reserve_entry(
                &mut defender_reserve_entered_before_ai,
                &card_cleanup,
                &self.managers.entity,
            );
            ai_turn.observe(&card_cleanup);
            fight_steps.extend(project_result(card_cleanup, wire)?);
        }
        if runs_phase_two {
            let persistence = schedule::run_device_card_persistence(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
            )
            .map_err(|error| format!("{error:?}"))?;
            fight_steps.extend(project_result(persistence, wire)?);
        }
        let draws_phase_two_refill = needs_refill
            && runs_phase_two
            && schedule::runs_post_action_refill(self.managers.catalog(), &self.fight);
        if draws_phase_two_refill {
            let refill = schedule::run_post_action_refill(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
                post_action_refill.hand_size,
                1,
            )
            .map_err(|error| format!("{error:?}"))?;
            apply_cloth_power(&mut self.managers, &refill, &[]);
            ai_turn.observe(&refill);
            fight_steps.extend(project_result(refill, wire)?);
        }
        let borrowed_refill = if runs_phase_two {
            post_action_refill.borrowed_after_deal(&self.managers, &pool)
        } else {
            Default::default()
        };
        if runs_phase_two {
            let after_deal = schedule::run_round_end_after_deal(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                settlement_context,
            )
            .map_err(|error| format!("{error:?}"))?;
            record_defender_reserve_entry(
                &mut defender_reserve_entered_before_ai,
                &after_deal,
                &self.managers.entity,
            );
            ai_turn.observe(&after_deal);
            fight_steps.extend(project_result(after_deal, wire)?);
        }
        if runs_phase_two {
            let wave_entry_condition_uids = std::mem::take(&mut self.wave_entry_condition_uids);
            self.managers
                .entity
                .advance_defender_rounds(&self.managers.hp);
            let defender_context = crate::engine::skill::target::TargetContext {
                defender_start_round: Some(self.round_state.start_defender_round()),
                ..context
            };
            let before_ai = schedule::run_before_ai_round_start(
                BattleAccess::new(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    defender_context,
                ),
                Side::Attacker.team_type(),
                &wave_entry_condition_uids,
                Some(Side::Defender.team_type()),
            )
            .map_err(|error| format!("{error:?}"))?;
            record_defender_reserve_entry(
                &mut defender_reserve_entered_before_ai,
                &before_ai,
                &self.managers.entity,
            );
            ai_turn.observe(&before_ai);
            fight_steps.extend(project_result(before_ai, wire)?);
            if !wave_defeated_after_attacker_settlement {
                let entered = schedule::activate_defenders(BattleAccess::new(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    defender_context,
                ))
                .map_err(|error| format!("{error:?}"))?;
                record_defender_reserve_entry(
                    &mut defender_reserve_entered_before_ai,
                    &entered,
                    &self.managers.entity,
                );
                ai_turn.observe(&entered);
                fight_steps.extend(project_result(entered, wire)?);
                if !defender_reserve_entered_before_ai {
                    let pre_ai_refill = schedule::run_ai_hand_refill(
                        &self.fight,
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        defender_context,
                    )
                    .map_err(|error| format!("{error:?}"))?;
                    ai_turn.observe(&pre_ai_refill);
                    fight_steps.extend(project_result(pre_ai_refill, wire)?);
                }
            }
            if let Some(choices) = ai_turn.into_choices() {
                let ai = schedule::run_ai_actions_for_round(
                    &self.fight,
                    BattleAccess::new(
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        settlement_context,
                    ),
                    action_round,
                    choices,
                    promotions.promotions(),
                )
                .map_err(|error| format!("{error:?}"))?;
                schedule::sync_cycle_roster(&mut self.fight, &mut self.managers, &mut pool, &ai);
                fight_steps.extend(project_result(ai, wire)?);
            }
            let defender_settlement_context = crate::engine::skill::target::TargetContext {
                defender_start_round: defender_context.defender_start_round,
                ..settlement_context
            };
            let after_ai_round_end = if defender_reserve_entered_before_ai {
                schedule::run_after_ai_round_end_with_ai_refill(
                    &self.fight,
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    defender_settlement_context,
                )
            } else {
                schedule::run_after_ai_round_end(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    defender_settlement_context,
                )
            }
            .map_err(|error| format!("{error:?}"))?;
            fight_steps.extend(project_result(after_ai_round_end, wire)?);
            if !battle_ended(&self.fight, &pool, &self.managers) {
                let defeated_defender_slots = self
                    .managers
                    .entity
                    .defeated_main_uids(Side::Defender.team_type(), &self.managers.hp);
                let round_end_promotions = self.managers.promote_reserves(&mut self.fight);
                self.objectives
                    .record_promotions(round_end_promotions.promotions());
                if !round_end_promotions.is_empty() {
                    self.managers.sync_roster(&self.fight);
                    pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
                        self.catalog_data
                            .expect("battle runtime was not constructed with a catalog"),
                        &self.fight,
                    );
                    let promotion = if round_end_promotions.is_regular_defender_entry() {
                        schedule::run_defender_reserve_entries(
                            BattleAccess::new(
                                &mut self.managers,
                                &pool,
                                catalog,
                                &mut self.determinism,
                                settlement_context,
                            ),
                            &round_end_promotions,
                            &defeated_defender_slots,
                        )
                    } else {
                        schedule::run_promotions(
                            &pool,
                            &mut self.managers,
                            catalog,
                            &mut self.determinism,
                            settlement_context,
                            &round_end_promotions,
                        )
                    }
                    .map_err(|error| format!("{error:?}"))?;
                    fight_steps.extend(project_result(promotion, wire)?);
                }
            }
        }
        let mut wave_entering_uids = Vec::new();
        let mut wave_changed = false;
        if let Some(transition) = advance_wave_transition(
            WaveState {
                fight: &mut self.fight,
                catalog,
                managers: &mut self.managers,
            },
            battle_catalog,
            &pool,
            self.round_state.cur_round,
            wire,
        )? {
            wave_changed = true;
            pool = transition.pool;
            wave_entering_uids = transition.entering_uids;
            fight_steps.extend(transition.steps);
            let extra_ai_actions = crate::engine::round::modifier::ai_action_bonus(
                &pool,
                &self.managers,
                catalog,
                &mut self.determinism,
                context,
            );
            let next_ai = crate::engine::manager::card::start::configured_start_decks(
                &self.fight,
                &self.managers,
                catalog,
                &self.determinism,
                extra_ai_actions,
                self.fight.battle_id.unwrap_or_default(),
                None,
            )?
            .ai;
            battle_catalog.extend_skill_roots(
                catalog,
                next_ai.iter().filter_map(|card| card.skill_id),
                std::iter::empty(),
            );
            self.managers
                .execute_card(CardCommand::SetAiQueue(
                    crate::engine::manager::card::CardSetAiQueue {
                        origin: CommandOrigin {
                            domain: RuleDomain::Lifecycle,
                            key: DefinitionKey::new(0, "WaveAiQueue"),
                        },
                        cards: next_ai,
                    },
                ))
                .map_err(|error| format!("{error:?}"))?;
        }

        let mut survival_victory = !battle_ended(&self.fight, &pool, &self.managers)
            && survival_round_reached(&self.fight, &self.managers);
        let round_end_target_victory = !battle_ended(&self.fight, &pool, &self.managers)
            && round_end_win_target_defeated(&self.fight, &self.managers);
        if finish_if_battle_ended(&mut self.round_state, &self.fight, &pool, &self.managers) {
            self.round_state.act_point = self
                .round_state
                .act_point
                .saturating_sub(spent_action_points)
                .max(0);
        }
        let (
            round_start,
            next_round,
            next_round_hand_snapshot,
            next_round_dealt_cards,
            next_round_prepared,
        ) = if self.round_state.is_finish {
            let outcome = battle_outcome(&self.fight, &pool, &self.managers);
            let round_end_victory = if round_end_target_victory {
                schedule::RoundEndVictoryKind::RoundEndTarget
            } else if survival_victory {
                schedule::RoundEndVictoryKind::Survival
            } else {
                schedule::RoundEndVictoryKind::None
            };
            let (round_start, next_round) = schedule::run_finished_round_transition(
                &mut self.managers,
                outcome,
                self.round_state.cur_round,
                round_end_victory,
            );
            (round_start, next_round, Vec::new(), Vec::new(), false)
        } else {
            let mut prep_refill_limit = refill_limit;
            let prepared = loop {
                self.managers.entity.advance_elapsed_round();
                self.round_state.act_point = next_action_points(
                    &self.fight,
                    &pool,
                    &self.managers,
                    catalog,
                    &mut self.determinism,
                    context,
                );
                self.managers
                    .player
                    .recover_power(self.round_state.cur_round);
                let round_start_refill = prep_refill_limit.round_start(&self.fight, &self.managers);
                let started = match action_round {
                    crate::engine::round::state::ActionRound::AlliedExtra(_) => {
                        self.round_state.record_extra_round_flag_increment();
                        schedule::settle_extra_round_start(
                            &mut self.managers,
                            &pool,
                            catalog,
                            &mut self.determinism,
                            context,
                            &wave_entering_uids,
                        )
                    }
                    crate::engine::round::state::ActionRound::Standard => {
                        if let Some(delta) = self.round_state.take_extra_round_flag_clear() {
                            schedule::settle_standard_round_start_after_extra_round(
                                &mut self.managers,
                                &pool,
                                catalog,
                                &mut self.determinism,
                                context,
                                &wave_entering_uids,
                                delta,
                            )
                        } else {
                            schedule::settle_round_start(
                                &mut self.managers,
                                &pool,
                                catalog,
                                &mut self.determinism,
                                context,
                                &wave_entering_uids,
                            )
                        }
                    }
                }
                .map_err(|error| format!("{error:?}"))?;
                let next_deal_limit = round_start_refill.after_expiry(&started.steps.events);
                schedule::sync_cycle_roster(
                    &mut self.fight,
                    &mut self.managers,
                    &mut pool,
                    &started.steps,
                );
                if !wave_entering_uids.is_empty() {
                    self.wave_entry_condition_uids = wave_entering_uids;
                }
                if !self.managers.wave.has_next_wave()
                    || !should_advance_wave(&self.fight, &pool, &self.managers)
                {
                    break Some((started, next_deal_limit));
                }

                // A wave defeated during setup consumes that round. Prepare the replacement
                // wave after advancing the clock, leaving the hand to deal once on the active wave.
                let next = self.round_state.cur_round.saturating_add(1);
                let survival_reached = survival_round_reached_at(
                    self.fight.battle_id.unwrap_or_default(),
                    next,
                    &self.managers,
                );
                if survival_reached || round_limit_reached_at(next, &self.managers) {
                    survival_victory = survival_reached;
                    self.round_state.cur_round = next;
                    self.fight.cur_round = Some(next);
                    self.round_state.act_point = 0;
                    self.round_state.is_finish = true;
                    fight_steps.extend(project_result(started.steps, wire)?);
                    break None;
                }
                let Some(transition) = advance_wave_transition(
                    WaveState {
                        fight: &mut self.fight,
                        catalog,
                        managers: &mut self.managers,
                    },
                    battle_catalog,
                    &pool,
                    next,
                    wire,
                )?
                else {
                    break Some((started, next_deal_limit));
                };
                wave_changed = true;
                self.round_state.cur_round = next;
                context.current_round = next;
                pool = transition.pool;
                wave_entering_uids = transition.entering_uids;
                prep_refill_limit = crate::engine::mechanic::card::CardMechanic.refill_limit(
                    crate::engine::manager::card::start::hand_size(&self.fight, fight_version),
                    &self.managers,
                    &pool,
                );
                fight_steps.extend(project_result(started.steps, wire)?);
                fight_steps.extend(transition.steps);
            };
            if let Some((started, mut next_deal_limit)) = prepared {
                next_deal_limit.borrowed = borrowed_refill;
                let (round_start, next_round, hand_snapshot, dealt_cards) =
                    schedule::deal_round_start(
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        context,
                        started,
                        next_deal_limit,
                    )
                    .map_err(|error| format!("{error:?}"))?;
                (round_start, next_round, hand_snapshot, dealt_cards, true)
            } else {
                let next_round = schedule::finished_round_cards(&self.managers);
                (
                    Default::default(),
                    next_round,
                    Vec::new(),
                    Vec::new(),
                    false,
                )
            }
        };
        fight_steps.extend(project_result(round_start, wire)?);
        if !self.round_state.is_finish
            && let Some(transition) = advance_wave_transition(
                WaveState {
                    fight: &mut self.fight,
                    catalog,
                    managers: &mut self.managers,
                },
                battle_catalog,
                &pool,
                self.round_state.cur_round,
                wire,
            )?
        {
            wave_changed = true;
            let entering_uids = transition.entering_uids;
            pool = transition.pool;
            fight_steps.extend(transition.steps);
            fight_steps.extend(project_result(
                schedule::run_wave_entry_setup(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    context,
                    &entering_uids,
                )
                .map_err(|error| format!("{error:?}"))?,
                wire,
            )?);
            self.wave_entry_condition_uids = entering_uids;
        }
        finish_if_battle_ended(&mut self.round_state, &self.fight, &pool, &self.managers);
        let terminal_during_next_round_preparation =
            next_round_prepared && self.round_state.is_finish;
        if !self.round_state.is_finish {
            if !wave_changed {
                fight_steps.extend(project_result(
                    schedule::run_ai_hand_refill(
                        &self.fight,
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        context,
                    )
                    .map_err(|error| format!("{error:?}"))?,
                    wire,
                )?);
            }
            let extra_ai_actions = crate::engine::round::modifier::ai_action_bonus(
                &pool,
                &self.managers,
                catalog,
                &mut self.determinism,
                context,
            );
            if wave_changed {
                self.managers.card.clear_next_round_defender_action_floor();
            }
            let captured = self.determinism.take_next_ai_card_snapshot();
            let cards = crate::engine::manager::card::start::configured_next_round_ai_deck(
                &self.fight,
                &self.managers,
                catalog,
                &self.determinism,
                extra_ai_actions,
                self.round_state.cur_round,
                captured,
            )?;
            self.managers.card.clear_next_round_defender_action_floor();
            battle_catalog.extend_skill_roots(
                catalog,
                cards.iter().filter_map(|card| card.skill_id),
                std::iter::empty(),
            );
            if wave_changed {
                let mut current_fight = self.fight.clone();
                self.managers.sync_entities(&mut current_fight);
                let wave_ai_hand = crate::engine::manager::card::ai::deal_opening_ai_hand(
                    &current_fight,
                    &self.managers,
                    &cards,
                    &mut self.determinism,
                );
                if !wave_ai_hand.is_empty() {
                    self.managers
                        .execute_card(CardCommand::DealAiHand(
                            crate::engine::manager::card::CardDealAiHand {
                                origin: CommandOrigin {
                                    domain: RuleDomain::Lifecycle,
                                    key: DefinitionKey::new(0, "WaveAiHand"),
                                },
                                cards: wave_ai_hand,
                            },
                        ))
                        .map_err(|error| format!("{error:?}"))?;
                }
            }
            fight_steps.extend(project_result(
                schedule::run_ai_queue_refresh(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    context,
                    cards,
                )
                .map_err(|error| format!("{error:?}"))?,
                wire,
            )?);
        }
        let mut terminal = drain::DrainResult::default();
        if self.round_state.is_finish
            && battle_outcome(&self.fight, &pool, &self.managers) == BattleOutcome::Victory
        {
            let round = if terminal_during_next_round_preparation {
                self.round_state.cur_round
            } else {
                active_round
            };
            drain::settle_fight_tasks(&mut terminal, &mut self.managers, round);
        }
        fight_steps.extend(project_result(terminal, wire)?);
        if self.managers.assist_cooldown.remaining() > 0 {
            let cooldown = drain::run_command_group(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
                [crate::engine::skill::rule::output::RuleOp::Command(
                    crate::engine::skill::rule::output::BattleCommand::AssistCooldown(
                        crate::engine::manager::assist_cooldown::AssistCooldownCommand::Tick,
                    ),
                )],
            )
            .map_err(|error| format!("{error:?}"))?;
            fight_steps.extend(project_result(cooldown, wire)?);
        }
        let next_round_begin_step = project_result(next_round, wire)?;

        self.managers.sync_entities(&mut self.fight);
        self.managers.sync_roster(&self.fight);
        if fight_version == FightVersion::V7
            && self.round_state.is_finish
            && !terminal_during_next_round_preparation
            && !survival_victory
            && !round_limit_reached(&self.fight, &self.managers)
        {
            self.round_state.cur_round = active_round;
        }
        self.round_state.hero_sp_attributes = self
            .managers
            .hero_sp_attributes(&self.fight, self.wire.schema);
        self.round_state.last_change_hero_uid = self.fight.last_change_hero_uid;
        self.fight.cur_round = Some(self.round_state.cur_round);
        self.fight.is_finish = Some(self.round_state.is_finish);
        let (next_round_hand_snapshot, next_round_dealt_cards, deferred_phase_two_cards) =
            if terminal_during_next_round_preparation && phase_two_refill_deferred {
                let team_cards = self.managers.card.team_cards().to_vec();
                let dealt_cards = next_round_dealt_cards
                    .strip_suffix(team_cards.as_slice())
                    .ok_or_else(|| "prepared team cards are not the dealt-card suffix".to_owned())?
                    .to_vec();
                (
                    self.managers.card.hand().to_vec(),
                    team_cards,
                    Some((next_round_hand_snapshot, dealt_cards)),
                )
            } else {
                (next_round_hand_snapshot, next_round_dealt_cards, None)
            };
        let deferred_phase_two_cards = deferred_phase_two_cards
            .as_ref()
            .map(|(before, dealt)| (before.as_slice(), dealt.as_slice()));
        let phase_two_cards = self
            .managers
            .card
            .post_action_refill()
            .or(deferred_phase_two_cards);
        let mut round = next_round_shell(
            continuation_round_shell(
                &self.fight,
                &self.round_state,
                self.managers.card.ai_queue(),
                self.managers.player.power(),
            ),
            if next_round_prepared {
                RoundCardSnapshotPolicy::All
            } else {
                RoundCardSnapshotPolicy::CurrentOnly
            },
            &next_round_hand_snapshot,
            &next_round_dealt_cards,
            phase_two_cards,
        );
        if self.round_state.is_finish {
            self.managers
                .execute_card(CardCommand::SetTeamCards(
                    crate::engine::manager::card::CardSetTeamCards {
                        origin: CommandOrigin {
                            domain: RuleDomain::Lifecycle,
                            key: DefinitionKey::new(0, "BattleFinishTeamCards"),
                        },
                        cards: Vec::new(),
                    },
                ))
                .map_err(|error| format!("{error:?}"))?;
        }
        round.fight_step = fight_steps;
        round.next_round_begin_step = next_round_begin_step;
        round.ex_point_info = self.managers.ex_point_info(&self.fight);
        Ok(round)
    }

    pub fn build_begin_round_with_determinism(
        &mut self,
        request: &BeginRoundRequest,
        determinism: RoundDeterminism,
    ) -> Result<FightRound, String> {
        let mut next = self.clone();
        next.determinism = determinism;
        let round = next.build_begin_round_from_schedule(request)?;
        *self = next;
        Ok(round)
    }

    pub fn advance_round(&mut self, request: BeginRoundRequest) -> Result<FightRound, String> {
        let mut next = self.clone();
        let round = next.advance_round_candidate(request)?;
        *self = next;
        Ok(round)
    }

    pub(crate) fn advance_round_candidate(
        &mut self,
        request: BeginRoundRequest,
    ) -> Result<FightRound, String> {
        let round = self.build_begin_round_from_schedule(&request)?;
        self.round = Some(round.clone());
        Ok(round)
    }
}

pub(crate) fn selected_enemy_target(
    commands: &[RoundCommand],
    pool: &crate::engine::skill::target::TargetPool,
) -> Option<i64> {
    commands.iter().rev().find_map(|command| match command {
        RoundCommand::PlayCard {
            target_uid: Some(target_uid),
            ..
        }
        | RoundCommand::UseAssistBoss {
            target_uid: Some(target_uid),
            ..
        } if Side::Defender.is(pool.team_type(*target_uid)) => Some(*target_uid),
        _ => None,
    })
}

pub(super) fn apply_cloth_power(
    managers: &mut crate::engine::manager::BattleManagers,
    result: &drain::DrainResult,
    canceled_plays: &[i32],
) {
    for outcome in &result.outcomes {
        if let executor::RuleOutcome::Card(changes) = outcome {
            if changes
                .assist_action
                .as_ref()
                .is_some_and(|assist| canceled_plays.contains(&assist.card_index))
            {
                continue;
            }
            if changes.kind == crate::engine::manager::card::CardChangeKind::UseCardQueued {
                let Some(queued) = &changes.queued_use_card else {
                    continue;
                };
                if !Side::Attacker.is(queued.team_type)
                    || queued.card.uid == Some(crate::engine::manager::emitter::UID)
                    || canceled_plays.contains(&queued.card_index)
                {
                    continue;
                }
            }
            let device = match &changes.played {
                Some(played) if canceled_plays.contains(&played.card_index) => continue,
                Some(played) => crate::engine::mechanic::card::CardMechanic
                    .is_device_card(managers, &played.card),
                None => changes.queued_use_card.as_ref().is_some_and(|queued| {
                    crate::engine::mechanic::card::CardMechanic
                        .is_device_card(managers, &queued.card)
                }),
            };
            let composed = eligible_composition_count(managers, &changes.composed_owners);
            managers
                .player
                .settle_card_power(changes.kind, device, composed);
        }
    }
}

pub(super) fn eligible_composition_count(
    managers: &crate::engine::manager::BattleManagers,
    owners: &[i64],
) -> usize {
    owners
        .iter()
        .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(**owner_uid))
        .count()
}

fn sync_attacker_team_state(fight: &mut Fight, deck_num: i32, power: i32) {
    let Some(attacker) = fight.attacker.as_mut() else {
        return;
    };
    attacker.card_deck_size = Some(deck_num);
    attacker.power = Some(power);
}
