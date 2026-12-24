use super::*;
use crate::engine::manager::entity::DefenderEntryWindow;

pub(in super::super) fn activate_defenders(
    battle: BattleAccess<'_>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let owners = managers.entity.take_defender_entries(&managers.hp);
    if owners.is_empty() {
        return Ok(DrainResult::default());
    }
    with_defender_entry_window(managers, DefenderEntryWindow::Immediate, |managers| {
        drain::run_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupStage::DefenderEntryActivation,
            0,
            &owners,
        )
    })
}

pub(super) fn with_defender_entry_window<T>(
    managers: &mut BattleManagers,
    window: DefenderEntryWindow,
    run: impl FnOnce(&mut BattleManagers) -> T,
) -> T {
    let previous = managers.entity.set_defender_entry_window(window);
    let output = run(managers);
    managers.entity.set_defender_entry_window(previous);
    output
}
