use super::*;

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
