use super::{
    ActiveBattle, AppError, Sqlite, SqlitePool, Transaction, battle_db, configs, dungeons, reward,
};
use config::episode::Episode;

pub(crate) fn analysis_chapter_type(chapter_id: i32) -> Option<i32> {
    let chapter = configs::get().chapter.get(chapter_id)?;
    (chapter.enter_after_free_limit > 0).then_some(chapter.r#type)
}

pub(crate) async fn cost(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
    episode: &Episode,
    runs: i32,
) -> Result<reward::RewardSet, AppError> {
    let paid_runs = if let Some(chapter_type) = analysis_chapter_type(episode.chapter_id) {
        let allowance = dungeons::chapter_type_daily_allowance(chapter_type)?;
        let passes =
            dungeons::chapter_type_passes_in_transaction(tx, player_id, chapter_type).await?;
        let free = allowance.saturating_sub(passes).clamp(0, runs);
        runs - free
    } else {
        runs
    };
    super::episode_cost(episode, paid_runs)
}

pub(super) async fn active_refund(
    db: &SqlitePool,
    player_id: i64,
    active: &ActiveBattle,
    fight_id: i64,
) -> Result<reward::RewardSet, AppError> {
    let episode = configs::get()
        .episode
        .get(active.episode_id)
        .ok_or(AppError::InvalidRequest)?;
    if active.tower_context.is_none() && active.act229_context.is_none() {
        let record = battle_db::load_active_fight(db, player_id)
            .await?
            .filter(|record| record.id == fight_id)
            .ok_or(AppError::InvalidRequest)?;
        if record.entry_cost == "{}" {
            return Ok(reward::RewardSet::default());
        }
        if !record.entry_cost.is_empty() {
            let paid = serde_json::from_str(&record.entry_cost)?;
            return Ok(super::progression::refund_entry_cost(episode, paid));
        }
    }
    super::failure_refund(episode, active.multiplication.unwrap_or(1).max(1))
}
