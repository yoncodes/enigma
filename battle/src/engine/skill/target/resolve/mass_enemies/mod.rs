use crate::engine::skill::target::TargetPool;

pub(super) fn targets(pool: &TargetPool, source_uid: i64) -> Vec<i64> {
    let main = pool.enemies(source_uid, true);
    let field = pool.field_enemies(source_uid);
    main.iter()
        .chain(field.iter().filter(|enemy| {
            !main.iter().any(|entity| entity.uid == enemy.uid)
                && enemy.can_receive_enemy_aim(pool.catalog())
        }))
        .map(|enemy| enemy.uid)
        .collect()
}

#[cfg(test)]
mod tests;
