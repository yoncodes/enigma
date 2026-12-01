use crate::engine::{manager::BattleManagers, skill::target::TargetPool};

use super::ParsedConditionKind;

pub(super) fn parse(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    matches!(args, [side] if side == "1").then_some(ParsedConditionKind::IdleEnemyCount)
}

pub(super) fn count(source_uid: i64, managers: &BattleManagers, pool: &TargetPool) -> i32 {
    let count = pool
        .field_enemies(source_uid)
        .into_iter()
        .filter(|enemy| {
            managers.hp.current(enemy.uid) > 0
                && !pool.is_assist_boss(enemy.uid)
                && !managers.card.acted_this_round(enemy.uid)
        })
        .count();
    i32::try_from(count).unwrap_or(i32::MAX)
}
