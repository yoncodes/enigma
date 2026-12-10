use sonettobuf::CardInfo;

use super::*;
use crate::engine::manager::card::CardOpeningDraw;

pub(in super::super) const OPENING_DRAW_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "OpeningDraw"),
};

pub(in super::super) fn settle_opening_deal(
    battle: BattleAccess<'_>,
    supplemental: Option<CardOpeningDraw>,
) -> Result<(DrainResult, Vec<CardInfo>), DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    managers.card.begin_opening_deal(FightVersion::V7);
    let mut dealt = managers.card.hand().to_vec();
    let mut result = begin_round_phase(RoundPhase::OpeningDeal);

    settle_opening_pairs(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut result,
    )?;
    let initial_count = managers.card.deck_num();
    if initial_count > 0 {
        result.frames[0]
            .items
            .push(FrameItem::Cue(RoundCue::DeckCount {
                count: initial_count,
                team_type: 1,
            }));
    }

    if let Some(draw) = supplemental {
        dealt.extend(draw.cards.iter().cloned());
        let draw_result = drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::DealOpening(draw),
            ))],
        )?;
        append_round_phase(&mut result, draw_result);
        settle_opening_pairs(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &mut result,
        )?;
    }
    result.frames[0]
        .items
        .push(FrameItem::Cue(RoundCue::DeckCount {
            count: managers.card.deck_num(),
            team_type: 1,
        }));
    Ok((result, dealt))
}

fn settle_opening_pairs(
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
    loop {
        let composition = drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::ComposeOpeningPair {
                    origin: OPENING_DRAW_ORIGIN,
                },
            ))],
        )?;
        let owner = composition
            .outcomes
            .iter()
            .find_map(|outcome| match outcome {
                RuleOutcome::Card(changes) => changes.composed_owners.first().copied(),
                _ => None,
            });
        let Some(owner) = owner else {
            return Ok(());
        };
        if managers.ex_point.gains_composition_ex_point(owner) {
            append_round_phase(
                result,
                run_card_composition_rewards(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    OPENING_DRAW_ORIGIN,
                    [(owner, 1)],
                )?,
            );
        }
        append_round_phase(result, composition);
    }
}
