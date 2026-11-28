use super::*;

pub(super) fn run(battle: BattleAccess<'_>) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    if managers.card.refilled_hand().next().is_none() {
        return Ok(DrainResult::default());
    }
    let conversions = drain::run_command_group(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Publish(BattleEvent::Kind(
            EventKind::PostActionCardsDealt,
        ))],
    )?;
    if !conversions.outcomes.iter().any(|outcome| {
        matches!(outcome, RuleOutcome::Card(change) if
            change.kind == crate::engine::manager::card::CardChangeKind::RefilledConverted)
    }) {
        return Ok(conversions);
    }
    let mut result = begin_round_phase(RoundPhase::DealtCardConversion);
    append_round_phase(&mut result, conversions);
    super::settle_adjacent_cards(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        CommandOrigin {
            domain: RuleDomain::Lifecycle,
            key: DefinitionKey::new(0, "DealtCardComposition"),
        },
        &mut result,
    )?;
    Ok(result)
}
