use super::*;

pub(in super::super) fn activate_defenders(
    battle: BattleAccess<'_>,
) -> Result<DrainResult, DrainError> {
    let owners = battle
        .managers
        .entity
        .take_defender_entries(&battle.managers.hp);
    if owners.is_empty() {
        return Ok(DrainResult::default());
    }
    drain::run_setup_stage_for_owners(battle, SetupStage::DefenderEntryActivation, 0, &owners)
}
