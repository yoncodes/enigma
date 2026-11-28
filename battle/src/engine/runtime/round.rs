use crate::engine::runtime::drain::BattleAccess;
use sonettobuf::{BeginRoundRequest, Fight, FightRound, FightStep};

use crate::engine::{
    manager::card::CardCommand,
    round::{
        command::{RoundCommand, commands_from_opers},
        outcome::{
            BattleOutcome, battle_ended, battle_outcome, finish_if_battle_ended,
            round_limit_reached, round_limit_reached_at, should_advance_wave,
        },
        power::ClothPower,
        state::{RoundCardSnapshotPolicy, RoundState, next_action_points, next_round_shell},
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

use super::{
    BattleRuntime,
    determinism::{self, RoundDeterminism},
    drain, executor, project_result,
    record::{FrameItem, FrameOwner, FrameTrigger, RoundCue, SemanticFrame},
    schedule,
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
    power: i32,
    round: i32,
    fight_version: i32,
    absorb_hurt_map_layout: crate::engine::fight::versions::AbsorbHurtMapLayout,
) -> Result<Option<WaveTransition>, String> {
    let WaveState {
        fight,
        catalog,
        managers,
    } = wave;
    if !should_advance_wave(fight, pool, managers) {
        return Ok(None);
    }
    sync_attacker_team_state(fight, managers.card.deck_num(), power);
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
        fight_version,
        absorb_hurt_map_layout,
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
        crate::engine::packet::timeline::project_for_version_with_absorb_map_layout(
            &result.frames,
            self.fight.version.unwrap_or_default(),
            self.absorb_hurt_map_layout,
        )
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
        if let Some(attacker) = self.fight.attacker.as_mut() {
            for skill in &mut attacker.skill_infos {
                skill.cd = Some(skill.cd.unwrap_or_default().saturating_sub(1).max(0));
            }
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
                crate::engine::round::state::ActionRound::AlliedExtra(skill) => {
                    Some(skill.skill_id)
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
        let fight_version = self.fight.version.unwrap_or_default();
        let absorb_hurt_map_layout = self.absorb_hurt_map_layout;
        let setup_layout = crate::engine::fight::versions::round_start_setup_layout(fight_version);
        let version_seven =
            setup_layout == Some(crate::engine::fight::versions::RoundStartSetupLayout::Version7);
        let uses_action_phase_power_clear = version_seven;
        let device_operations = &request.devices_opers;

        let player = schedule::run_player_phase(
            &self.fight,
            BattleAccess::new(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
            ),
            commands.iter().cloned(),
            device_operations,
            1,
            crate::engine::manager::emitter::UID,
        )
        .map_err(|error| format!("{error:?}"))?;
        let card_energy_finalized = player.card_energy_finalized;
        let refill_slots = player.refill_slots;
        let next_action_index = player.next_action_index;
        let player = player.drain;
        schedule::sync_cycle_roster(&mut self.fight, &mut self.managers, &mut pool, &player);
        let ended_by_player = battle_ended(&self.fight, &pool, &self.managers);
        apply_cloth_power(&self.fight, &self.managers, &mut self.round_state, &player);
        let conduit_context = selected_enemy_target(&commands, &pool)
            .map(
                |runtime_target_uid| crate::engine::skill::target::TargetContext {
                    runtime_target_uid,
                    ..context
                },
            )
            .unwrap_or(context);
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
        let extra_round_skill = schedule::run_extra_round_skill(
            &self.fight,
            BattleAccess::new(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                conduit_context,
            ),
            action_round,
            next_action_index,
        )
        .map_err(|error| format!("{error:?}"))?;
        let ended_by_extra_action = !extra_round_skill.outcomes.is_empty()
            && battle_ended(&self.fight, &pool, &self.managers);
        self.objectives.record_player_round(
            &commands,
            catalog,
            [&player, &extra_round_skill],
            ended_by_player || ended_by_extra_action,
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
            crate::engine::manager::card::start::hand_size(&self.fight),
            &self.managers,
            &pool,
        );
        let ended_during_attacker_actions = battle_ended(&self.fight, &pool, &self.managers);
        let expiration = (!ended_during_attacker_actions)
            .then(|| {
                schedule::run_temporary_card_expiration(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    context,
                )
            })
            .transpose()
            .map_err(|error| format!("{error:?}"))?;
        ai_turn.observe(&player);
        let mut fight_steps = project_result(player, fight_version, absorb_hurt_map_layout)?;
        ai_turn.observe(&conduit);
        fight_steps.extend(project_result(
            conduit,
            fight_version,
            absorb_hurt_map_layout,
        )?);
        fight_steps.extend(project_result(
            extra_round_skill,
            fight_version,
            absorb_hurt_map_layout,
        )?);
        fight_steps.extend(project_result(
            action_phase_end,
            fight_version,
            absorb_hurt_map_layout,
        )?);
        ai_turn.observe(&card_energy_clear);
        fight_steps.extend(project_result(
            card_energy_clear,
            fight_version,
            absorb_hurt_map_layout,
        )?);
        if let Some(expiration) = expiration {
            fight_steps.extend(project_result(
                expiration,
                fight_version,
                absorb_hurt_map_layout,
            )?);
        }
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
        ai_turn.observe(&attacker_settlement);
        fight_steps.extend(project_result(
            attacker_settlement,
            fight_version,
            absorb_hurt_map_layout,
        )?);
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
            fight_steps.extend(project_result(
                transition,
                fight_version,
                absorb_hurt_map_layout,
            )?);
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
            ai_turn.observe(&refill_settlement);
            fight_steps.extend(project_result(
                refill_settlement,
                fight_version,
                absorb_hurt_map_layout,
            )?);
        }
        if needs_refill && runs_phase_two {
            fight_steps.extend(project_result(
                schedule::run_round_deal(2),
                fight_version,
                absorb_hurt_map_layout,
            )?);
        }
        let promotions = if ended_during_attacker_actions {
            Default::default()
        } else {
            self.managers.promote_reserves(&mut self.fight)
        };
        self.objectives.record_promotions(promotions.promotions());
        if !promotions.is_empty() {
            self.managers.sync_roster(&self.fight);
            pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
                self.catalog_data
                    .expect("battle runtime was not constructed with a catalog"),
                &self.fight,
            );
            let promotion = schedule::run_promotions(
                &pool,
                &mut self.managers,
                catalog,
                &mut self.determinism,
                context,
                &promotions,
            )
            .map_err(|error| format!("{error:?}"))?;
            ai_turn.observe(&promotion);
            fight_steps.extend(project_result(
                promotion,
                fight_version,
                absorb_hurt_map_layout,
            )?);
        }
        if !ended_after_attacker_settlement {
            let defeated_defenders = pool
                .defender_all
                .iter()
                .filter(|entity| self.managers.hp.current(entity.uid) <= 0)
                .map(|entity| entity.uid)
                .collect::<Vec<_>>();
            let card_cleanup = schedule::run_entity_card_cleanup(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                context,
                defeated_defenders,
            )
            .map_err(|error| format!("{error:?}"))?;
            ai_turn.observe(&card_cleanup);
            fight_steps.extend(project_result(
                card_cleanup,
                fight_version,
                absorb_hurt_map_layout,
            )?);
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
            fight_steps.extend(project_result(
                persistence,
                fight_version,
                absorb_hurt_map_layout,
            )?);
        }
        if needs_refill && runs_phase_two {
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
            apply_cloth_power(&self.fight, &self.managers, &mut self.round_state, &refill);
            ai_turn.observe(&refill);
            fight_steps.extend(project_result(
                refill,
                fight_version,
                absorb_hurt_map_layout,
            )?);
        }
        if runs_phase_two {
            let wave_entry_condition_uids = std::mem::take(&mut self.wave_entry_condition_uids);
            let defender_context = crate::engine::skill::target::TargetContext {
                defender_start_round: version_seven
                    .then(|| self.round_state.start_defender_round()),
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
                1,
                &wave_entry_condition_uids,
                (uses_action_phase_power_clear && !wave_defeated_after_attacker_settlement)
                    .then_some(2),
            )
            .map_err(|error| format!("{error:?}"))?;
            ai_turn.observe(&before_ai);
            fight_steps.extend(project_result(
                before_ai,
                fight_version,
                absorb_hurt_map_layout,
            )?);
            if let Some(choices) = ai_turn.into_choices() {
                let ai = schedule::run_ai_actions(
                    &self.fight,
                    BattleAccess::new(
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        context,
                    ),
                    choices,
                    promotions.promotions(),
                )
                .map_err(|error| format!("{error:?}"))?;
                schedule::sync_cycle_roster(&mut self.fight, &mut self.managers, &mut pool, &ai);
                fight_steps.extend(project_result(ai, fight_version, absorb_hurt_map_layout)?);
            }
            let after_ai_round_end = schedule::run_after_ai_round_end(
                &mut self.managers,
                &pool,
                catalog,
                &mut self.determinism,
                settlement_context,
            )
            .map_err(|error| format!("{error:?}"))?;
            fight_steps.extend(project_result(
                after_ai_round_end,
                fight_version,
                absorb_hurt_map_layout,
            )?);
        }
        let mut wave_entering_uids = Vec::new();
        if let Some(transition) = advance_wave_transition(
            WaveState {
                fight: &mut self.fight,
                catalog,
                managers: &mut self.managers,
            },
            battle_catalog,
            &pool,
            self.round_state.power,
            self.round_state.cur_round,
            fight_version,
            absorb_hurt_map_layout,
        )? {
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

        if finish_if_battle_ended(&mut self.round_state, &self.fight, &pool, &self.managers) {
            self.round_state.act_point = 0;
        }
        let (
            round_start,
            next_round,
            next_round_hand_snapshot,
            next_round_dealt_cards,
            next_round_prepared,
        ) = if self.round_state.is_finish {
            if uses_action_phase_power_clear {
                let (_, next_round) = schedule::run_finished_round_transition(&self.managers);
                (
                    Default::default(),
                    next_round,
                    Vec::new(),
                    Vec::new(),
                    false,
                )
            } else {
                let (round_start, next_round) =
                    schedule::run_finished_round_transition(&self.managers);
                (round_start, next_round, Vec::new(), Vec::new(), false)
            }
        } else {
            let mut prep_refill_limit = refill_limit;
            let prepared = loop {
                self.round_state.act_point = next_action_points(
                    &self.fight,
                    &pool,
                    &self.managers,
                    catalog,
                    &mut self.determinism,
                    context,
                );
                if let Some(power) = battle_catalog.cloth_power(&self.fight) {
                    self.round_state.power =
                        power.recover_round(self.round_state.power, self.round_state.cur_round);
                }
                let round_start_refill = prep_refill_limit.round_start(&self.fight, &self.managers);
                let started = schedule::settle_round_start(
                    &mut self.managers,
                    &pool,
                    catalog,
                    &mut self.determinism,
                    context,
                    &wave_entering_uids,
                )
                .map_err(|error| format!("{error:?}"))?;
                let expiry_events = if version_seven {
                    started.steps.events.as_slice()
                } else {
                    &[]
                };
                let next_hand_size = round_start_refill.after_expiry(expiry_events);
                schedule::sync_cycle_roster(
                    &mut self.fight,
                    &mut self.managers,
                    &mut pool,
                    &started.steps,
                );
                if !wave_entering_uids.is_empty() {
                    self.wave_entry_condition_uids = wave_entering_uids;
                }
                if !version_seven
                    || !self.managers.wave.has_next_wave()
                    || !should_advance_wave(&self.fight, &pool, &self.managers)
                {
                    break Some((started, next_hand_size));
                }

                // A wave defeated during setup consumes that round. Prepare the replacement
                // wave after advancing the clock, leaving the hand to deal once on the active wave.
                let next = self.round_state.cur_round.saturating_add(1);
                if round_limit_reached_at(next, &self.managers) {
                    self.round_state.cur_round = next;
                    self.fight.cur_round = Some(next);
                    self.round_state.act_point = 0;
                    self.round_state.is_finish = true;
                    fight_steps.extend(project_result(
                        started.steps,
                        fight_version,
                        absorb_hurt_map_layout,
                    )?);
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
                    self.round_state.power,
                    next,
                    fight_version,
                    absorb_hurt_map_layout,
                )?
                else {
                    break Some((started, next_hand_size));
                };
                self.round_state.cur_round = next;
                context.current_round = next;
                pool = transition.pool;
                wave_entering_uids = transition.entering_uids;
                prep_refill_limit = crate::engine::mechanic::card::CardMechanic.refill_limit(
                    crate::engine::manager::card::start::hand_size(&self.fight),
                    &self.managers,
                    &pool,
                );
                fight_steps.extend(project_result(
                    started.steps,
                    fight_version,
                    absorb_hurt_map_layout,
                )?);
                fight_steps.extend(transition.steps);
            };
            if let Some((started, next_hand_size)) = prepared {
                let (round_start, next_round, hand_snapshot, dealt_cards) =
                    schedule::deal_round_start(
                        &mut self.managers,
                        &pool,
                        catalog,
                        &mut self.determinism,
                        context,
                        started,
                        next_hand_size,
                    )
                    .map_err(|error| format!("{error:?}"))?;
                (round_start, next_round, hand_snapshot, dealt_cards, true)
            } else {
                let (_, next_round) = schedule::run_finished_round_transition(&self.managers);
                (
                    Default::default(),
                    next_round,
                    Vec::new(),
                    Vec::new(),
                    false,
                )
            }
        };
        fight_steps.extend(project_result(
            round_start,
            fight_version,
            absorb_hurt_map_layout,
        )?);
        if !self.round_state.is_finish
            && let Some(transition) = advance_wave_transition(
                WaveState {
                    fight: &mut self.fight,
                    catalog,
                    managers: &mut self.managers,
                },
                battle_catalog,
                &pool,
                self.round_state.power,
                self.round_state.cur_round,
                fight_version,
                absorb_hurt_map_layout,
            )?
        {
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
                fight_version,
                absorb_hurt_map_layout,
            )?);
            self.wave_entry_condition_uids = entering_uids;
        }
        finish_if_battle_ended(&mut self.round_state, &self.fight, &pool, &self.managers);
        let terminal_during_next_round_preparation =
            next_round_prepared && self.round_state.is_finish;
        if !self.round_state.is_finish {
            let extra_ai_actions = crate::engine::round::modifier::ai_action_bonus(
                &pool,
                &self.managers,
                catalog,
                &mut self.determinism,
                context,
            );
            let captured = self
                .determinism
                .take_next_ai_card_snapshot()
                .map(crate::engine::manager::card::start::CapturedDeckSeed::NextAi);
            let cards = crate::engine::manager::card::start::configured_start_decks(
                &self.fight,
                &self.managers,
                catalog,
                &self.determinism,
                extra_ai_actions,
                self.round_state.cur_round,
                captured,
            )?
            .ai;
            battle_catalog.extend_skill_roots(
                catalog,
                cards.iter().filter_map(|card| card.skill_id),
                std::iter::empty(),
            );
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
                fight_version,
                absorb_hurt_map_layout,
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
        fight_steps.extend(project_result(
            terminal,
            fight_version,
            absorb_hurt_map_layout,
        )?);
        let next_round_begin_step =
            project_result(next_round, fight_version, absorb_hurt_map_layout)?;

        self.managers.sync_entities(&mut self.fight);
        self.managers.sync_roster(&self.fight);
        if uses_action_phase_power_clear
            && self.round_state.is_finish
            && !terminal_during_next_round_preparation
            && !round_limit_reached(&self.fight, &self.managers)
        {
            self.round_state.cur_round = active_round;
        }
        self.round_state.hero_sp_attributes = self.managers.hero_sp_attributes(&self.fight);
        self.round_state.last_change_hero_uid = self.fight.last_change_hero_uid;
        self.fight.cur_round = Some(self.round_state.cur_round);
        self.fight.is_finish = Some(self.round_state.is_finish);
        let (next_round_hand_snapshot, next_round_dealt_cards, deferred_phase_two_cards) =
            if terminal_during_next_round_preparation {
                let team_cards = self.managers.card.team_cards().to_vec();
                let deferred_phase_two_cards = if phase_two_refill_deferred {
                    let dealt_cards = next_round_dealt_cards
                        .strip_suffix(team_cards.as_slice())
                        .ok_or_else(|| {
                            "prepared team cards are not the dealt-card suffix".to_owned()
                        })?
                        .to_vec();
                    Some((next_round_hand_snapshot, dealt_cards))
                } else {
                    None
                };
                (
                    self.managers.card.hand().to_vec(),
                    team_cards,
                    deferred_phase_two_cards,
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
            &self.fight,
            &self.round_state,
            if next_round_prepared {
                RoundCardSnapshotPolicy::All
            } else {
                RoundCardSnapshotPolicy::CurrentOnly
            },
            &next_round_hand_snapshot,
            &next_round_dealt_cards,
            phase_two_cards,
            self.managers.card.ai_queue(),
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
        } if pool.team_type(*target_uid) == Some(2) => Some(*target_uid),
        _ => None,
    })
}

pub(super) fn apply_cloth_power(
    fight: &Fight,
    managers: &crate::engine::manager::BattleManagers,
    state: &mut RoundState,
    result: &drain::DrainResult,
) {
    let Some(power) = managers.catalog().cloth_power(fight) else {
        return;
    };
    for outcome in &result.outcomes {
        if let executor::RuleOutcome::Card(changes) = outcome {
            state.power = cloth_power_after_card_change(
                &power,
                state.power,
                changes.kind,
                changes.played.as_ref().is_some_and(|played| {
                    crate::engine::mechanic::card::CardMechanic
                        .is_device_card(managers, &played.card)
                }),
                eligible_composition_count(managers, &changes.composed_owners),
            );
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

pub(super) fn cloth_power_after_card_change(
    power: &ClothPower,
    current: i32,
    kind: crate::engine::manager::card::CardChangeKind,
    device: bool,
    composed_count: usize,
) -> i32 {
    match kind {
        crate::engine::manager::card::CardChangeKind::Played => power.card_used(current, device),
        crate::engine::manager::card::CardChangeKind::Moved => power.card_moved(current),
        crate::engine::manager::card::CardChangeKind::Refilled
        | crate::engine::manager::card::CardChangeKind::Composed
            if composed_count > 0 =>
        {
            power.cards_composed(current, composed_count)
        }
        _ => current,
    }
}

fn sync_attacker_team_state(fight: &mut Fight, deck_num: i32, power: i32) {
    let Some(attacker) = fight.attacker.as_mut() else {
        return;
    };
    attacker.card_deck_size = Some(deck_num);
    attacker.power = Some(power);
}
