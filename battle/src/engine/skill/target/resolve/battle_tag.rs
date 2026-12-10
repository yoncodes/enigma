use crate::engine::{manager::BattleManagers, skill::target::TargetPool};

pub(super) fn allies(
    pool: &TargetPool,
    source_uid: i64,
    tag: i32,
    managers: Option<&BattleManagers>,
) -> Vec<i64> {
    pool.allies(source_uid)
        .iter()
        .filter(|entity| entity.has_battle_tag(tag, managers))
        .map(|entity| entity.uid)
        .collect()
}
