use super::*;

pub(in super::super) fn activate_defenders(
    battle: BattleAccess<'_>,
    opening_owners: &[i64],
) -> Result<DrainResult, DrainError> {
    let owners = opening_owners
        .iter()
        .copied()
        .filter(|&uid| battle.managers.hp.current(uid) > 0)
        .collect::<Vec<_>>();
    drain::run_setup_stage_for_owners(battle, SetupStage::DefenderEntryActivation, 0, &owners)
}
