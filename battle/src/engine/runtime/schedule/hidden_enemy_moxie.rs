use super::*;
use crate::engine::runtime::determinism::HiddenMoxieBoundary;

// Replay-only stopgap for unmodelled enemy Moxie gains; remove once that rule has an owner.
const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "HiddenEnemyMoxieSync"),
};

pub(super) fn run(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    boundary: HiddenMoxieBoundary,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    let grants = determinism.take_hidden_enemy_moxie(boundary);
    for (owner_uid, delta) in grants {
        if !pool
            .defender_all
            .iter()
            .any(|entity| entity.uid == owner_uid)
        {
            continue;
        }
        let ops = card_rewards::changes(ORIGIN, [(owner_uid, delta)])
            .into_iter()
            .map(|change| RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Change(change))));
        append(
            &mut result,
            drain::run_command_group(managers, pool, catalog, determinism, context, ops)?,
        );
    }
    Ok(result)
}
