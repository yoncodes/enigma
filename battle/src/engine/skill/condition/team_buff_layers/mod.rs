use crate::engine::{manager::BattleManagers, skill::target::TargetPool};

use super::parse::{ParsedConditionKind, parse_fixed};

pub(super) fn parse(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [team, divisor, buff_id] = parse_fixed(args)?;
    (team == 2 && divisor > 0 && buff_id > 0)
        .then_some(ParsedConditionKind::PerEnemyBuffLayers { buff_id, divisor })
}

pub(super) fn count(
    source_uid: i64,
    buff_id: i32,
    divisor: i32,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> i32 {
    pool.field_enemies(source_uid)
        .iter()
        .filter(|enemy| managers.hp.current(enemy.uid) > 0)
        .map(|enemy| managers.buff.buff_id_amount(enemy.uid, buff_id))
        .sum::<i32>()
        / divisor
}

#[cfg(test)]
mod tests;
