use super::policy::RoundStartVersionPolicy;
use super::*;
use crate::engine::{
    mechanic::card::{CardMechanic, DealLimit},
    round::outcome::BattleOutcome,
};
use sonettobuf::CardInfo;

pub enum OpeningSource {
    Standard(CardSetup),
    Configured(CardSetup),
}

impl From<CardSetup> for OpeningSource {
    fn from(setup: CardSetup) -> Self {
        Self::Standard(setup)
    }
}

pub(super) fn v7_opening_ultimates(
    managers: &BattleManagers,
    pool: &TargetPool,
    early: &[CardInfo],
) -> Vec<CardInfo> {
    let exempt = CardMechanic.special_team_cards(pool, managers, early);
    let waives_draw = CardMechanic.round_draw_waiver(managers, pool);
    pool.attacker_main
        .iter()
        .filter_map(|entity| {
            early
                .iter()
                .chain(exempt.iter().filter(|card| waives_draw(card)))
                .find(|card| card.uid == Some(entity.uid))
                .cloned()
        })
        .collect()
}

pub(crate) fn deal_round_start(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    started: RoundStart,
    limit: DealLimit,
) -> Result<
    (
        DrainResult,
        DrainResult,
        Vec<sonettobuf::CardInfo>,
        Vec<sonettobuf::CardInfo>,
    ),
    DrainError,
> {
    let RoundStart {
        steps: mut fight_steps,
        owner_uids,
    } = started;
    let hand_snapshot = managers.card.hand().to_vec();
    let policy = RoundStartVersionPolicy::for_version(managers.fight_version());
    let after_round_start = drain::run_after_round_start_before_deal(BattleAccess::new(
        managers,
        pool,
        catalog,
        determinism,
        context,
    ))?;
    let tracks_borrowed = limit.skill_slots != 0 && policy.track_borrowed_skill_slots;
    let ordinary = tracks_borrowed.then(|| limit.borrowed.ordinary_before_deal(managers, pool));
    // Captured hands place the round-start refill ahead of cards generated at round start.
    let refill_start = managers.card.refilled().len();
    let mut round_start_refill = run_round_start_refill(
        managers,
        pool,
        catalog,
        determinism,
        context,
        limit.round_start_hand_size(),
        1,
    )?;
    let dealt_slots = if let Some(ordinary) = ordinary {
        limit.dealt_skill_slots(
            crate::engine::mechanic::card::CardMechanic.refill_hand_len(managers, pool),
            ordinary.retained(managers, pool),
        )
    } else {
        0
    };
    let deck_count = RoundCue::DeckCount {
        count: managers.card.deck_num(),
        team_type: 1,
    };
    let mut next_round_begin_steps = DrainResult::default();
    push_cue(&mut next_round_begin_steps.frames, RoundCue::DealCard1);
    let mut dealt_cards = managers.card.refilled()[refill_start..].to_vec();
    let buff_threshold_setup = if policy.run_buff_threshold_setup_on_deal {
        drain::run_round_start_buff_setup(
            managers,
            pool,
            catalog,
            determinism,
            context,
            ROUND_START_THRESHOLD_SETUP,
        )?
    } else {
        DrainResult::default()
    };
    let (round_start_cards, settled_card_duration) = drain::run_round_start_card_phase(
        managers,
        pool,
        catalog,
        determinism,
        context,
        &owner_uids,
    )?;
    let card_energy = run_card_energy_allocation(managers, pool, catalog, determinism, context, 1)?;
    let card_setup = drain::run_card_setup_with_settled_duration(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        settled_card_duration,
    )?;
    let finished = crate::engine::round::outcome::battle_ended_for_battle_id(
        context.battle_id,
        pool,
        managers,
    );
    if policy.embed_deck_count_in_refill_phase && !finished {
        let mut total = DrainResult::default();
        push_cue(&mut total.frames, deck_count);
        append_round_phase(&mut round_start_refill, total);
        append(&mut fight_steps, std::mem::take(&mut round_start_refill));
    } else {
        push_cue(&mut fight_steps.frames, deck_count);
    }
    if finished {
        append(&mut fight_steps, after_round_start);
        append(&mut fight_steps, buff_threshold_setup);
        append(&mut fight_steps, round_start_cards);
        append(&mut fight_steps, card_setup);
        append(&mut next_round_begin_steps, round_start_refill);
        append(&mut next_round_begin_steps, card_energy);
    } else {
        append(&mut next_round_begin_steps, after_round_start);
        append(&mut next_round_begin_steps, round_start_refill);
        append(&mut next_round_begin_steps, buff_threshold_setup);
        append(&mut next_round_begin_steps, round_start_cards);
        append(&mut next_round_begin_steps, card_energy);
        append(&mut next_round_begin_steps, card_setup);
        append(
            &mut next_round_begin_steps,
            drain::run_setup_stage(
                managers,
                pool,
                catalog,
                determinism,
                context,
                SetupStage::AfterRoundStart,
                setup_priority::AFTER_ROUND_START_SETTLEMENT,
            )?,
        );
    }
    push_cue(
        &mut next_round_begin_steps.frames,
        RoundCue::LayerHaloSync {
            buffs: managers.buff.layer_halo_sync(),
        },
    );
    let team_cards = crate::engine::mechanic::card::CardMechanic.special_team_cards(
        pool,
        managers,
        managers.card.hand(),
    );
    append(
        &mut next_round_begin_steps,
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
                        key: DefinitionKey::new(0, "RoundStartTeamCards"),
                    },
                    cards: team_cards,
                }),
            ))],
        )?,
    );
    dealt_cards.extend_from_slice(managers.card.team_cards());
    let next_cards = managers
        .card
        .hand()
        .iter()
        .chain(managers.card.team_cards())
        .cloned()
        .collect();
    push_cue(
        &mut next_round_begin_steps.frames,
        RoundCue::NextRoundCards {
            cards: next_cards,
            deck_count: managers.card.deck_num(),
            team_type: 1,
        },
    );
    if managers.card.has_hand_limit_to_settle(dealt_slots) {
        append(
            &mut next_round_begin_steps,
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
    Ok((
        fight_steps,
        next_round_begin_steps,
        hand_snapshot,
        dealt_cards,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundEndVictoryKind {
    None,
    Survival,
    RoundEndTarget,
}

pub fn run_finished_round_transition(
    managers: &mut BattleManagers,
    outcome: BattleOutcome,
    round: i32,
    round_end_victory: RoundEndVictoryKind,
) -> (DrainResult, DrainResult) {
    let policy = RoundStartVersionPolicy::for_version(managers.fight_version());
    let mut fight_steps = DrainResult::default();
    let advance = if round_end_victory == RoundEndVictoryKind::Survival {
        Some(round)
    } else {
        policy.finished_round_advance.change_round(outcome, round)
    };
    if let Some(round) = advance {
        push_cue(&mut fight_steps.frames, RoundCue::ChangeRound { round });
    }
    if matches!(
        round_end_victory,
        RoundEndVictoryKind::Survival | RoundEndVictoryKind::RoundEndTarget
    ) {
        let defeated = managers
            .entity
            .ordered_uids()
            .filter(|uid| {
                managers.entity.team_type(*uid)
                    == Some(crate::engine::fight::rules::Side::Defender.team_type())
                    && managers.entity.roster_lane(*uid)
                        == Some(crate::engine::manager::entity::RosterLane::Main)
                    && managers.hp.current(*uid) > 0
            })
            .collect::<Vec<_>>();
        let cues = defeated
            .into_iter()
            .filter(|uid| managers.hp.clear_for_survival_victory(*uid))
            .map(|target_uid| RoundCue::EntityDead { target_uid })
            .collect::<Vec<_>>();
        if !cues.is_empty() {
            push_cues(&mut fight_steps.frames, cues);
        }
    }
    let mut snapshot = DrainResult::default();
    if policy.emit_victory_layer_halo_sync && outcome == BattleOutcome::Victory {
        let buffs = managers.buff.layer_halo_sync();
        if !buffs.is_empty() {
            push_cue(&mut snapshot.frames, RoundCue::LayerHaloSync { buffs });
        }
    }
    append(&mut snapshot, finished_round_cards(managers));
    (fight_steps, snapshot)
}

pub fn finished_round_cards(managers: &BattleManagers) -> DrainResult {
    let mut next_round_begin_steps = DrainResult::default();
    push_cue(
        &mut next_round_begin_steps.frames,
        RoundCue::NextRoundCards {
            cards: managers.card.hand().to_vec(),
            deck_count: managers.card.deck_num(),
            team_type: 1,
        },
    );
    next_round_begin_steps
}
