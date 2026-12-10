use anyhow::{Context, ensure};
use battle::{catalog::BattleCatalog, tooling::entity::build_aid};
use sonettobuf::FightEntityInfo;

pub(super) fn configured(
    battle_id: Option<i32>,
    entity: &FightEntityInfo,
) -> anyhow::Result<Option<FightEntityInfo>> {
    let Some(uid) = entity.uid.filter(|uid| *uid < 0) else {
        return Ok(None);
    };
    if entity.entity_type != Some(2) {
        return Ok(None);
    }
    let battle_id = battle_id.context("configured aid is missing battle id")?;
    let position = entity
        .position
        .context("configured aid is missing position")?;
    let aid = build_aid(
        BattleCatalog::new(config::configs::get()),
        battle_id,
        uid,
        position,
    )?
    .context("configured aid is missing from the battle")?;
    ensure!(
        (aid.model_id, aid.team_type, aid.level)
            == (entity.model_id, entity.team_type, entity.level),
        "configured aid {uid} identity mismatch for battle {battle_id}"
    );
    Ok(Some(aid))
}
