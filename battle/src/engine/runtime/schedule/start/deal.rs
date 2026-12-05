use super::*;
use crate::engine::{
    mechanic::card::{CardMechanic, DealLimit},
    round::outcome::BattleOutcome,
};
use sonettobuf::CardInfo;

pub(super) fn v7_opening_ultimates(
    managers: &BattleManagers,
    pool: &TargetPool,
    early: &[CardInfo],
) -> Vec<CardInfo> {
    let exempt = CardMechanic.special_team_cards(pool, managers, early);
    let waives_draw = CardMechanic.round_draw_waiver(managers);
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
    let after_round_start = drain::run_setup_stage(
        managers,
        pool,
        catalog,
        determinism,
        context,
        SetupStage::AfterRoundStart,
        0,
    )?;
    let tracks_borrowed = limit.skill_slots != 0 && managers.fight_version() == FightVersion::V7;
    let ordinary = tracks_borrowed.then(|| limit.borrowed.ordinary_before_deal(managers, pool));
    // Captured hands place the round-start refill ahead of cards generated at round start.
    let refill_start = managers.card.refilled().len();
    let mut round_start_refill = run_round_start_refill(
        managers,
        pool,
        catalog,
        determinism,
        context,
        limit.hand_size,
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
    let setup_layout = managers.fight_version();
    let mut next_round_begin_steps = DrainResult::default();
    push_cue(&mut next_round_begin_steps.frames, RoundCue::DealCard1);
    let mut dealt_cards = managers.card.refilled()[refill_start..].to_vec();
    let buff_threshold_setup = if setup_layout == FightVersion::V7 {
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
    let round_start_cards = drain::run_round_start_card_event(
        managers,
        pool,
        catalog,
        determinism,
        context,
        &owner_uids,
    )?;
    let card_energy = run_card_energy_allocation(managers, pool, catalog, determinism, context, 1)?;
    let card_setup = drain::run_setup_stage(
        managers,
        pool,
        catalog,
        determinism,
        context,
        SetupStage::CardSetup,
        0,
    )?;
    let finished = crate::engine::round::outcome::battle_ended_for_battle_id(
        context.battle_id,
        pool,
        managers,
    );
    if setup_layout == FightVersion::V7 && !finished {
        let mut total = DrainResult::default();
        push_cue(&mut total.frames, deck_count);
        append_round_phase(&mut round_start_refill, total);
        append(&mut fight_steps, std::mem::take(&mut round_start_refill));
    } else {
        push_cue(&mut fight_steps.frames, deck_count);
    }
    append(
        &mut fight_steps,
        super::super::hidden_enemy_moxie::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            crate::engine::runtime::determinism::HiddenMoxieBoundary::Refill,
        )?,
    );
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

pub fn run_finished_round_transition(
    managers: &BattleManagers,
    outcome: BattleOutcome,
    round: i32,
) -> (DrainResult, DrainResult) {
    let mut fight_steps = DrainResult::default();
    let advance = match (managers.fight_version(), outcome) {
        (FightVersion::V6, _) => Some(0),
        (FightVersion::V7, BattleOutcome::OutOfRounds) => Some(round),
        (FightVersion::V7, _) => None,
    };
    if let Some(round) = advance {
        push_cue(&mut fight_steps.frames, RoundCue::ChangeRound { round });
    }
    let mut snapshot = DrainResult::default();
    if managers.fight_version() == FightVersion::V7 && outcome == BattleOutcome::Victory {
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
