use common::time::ServerTime;

pub fn current_battle_pass_id() -> Option<i32> {
    current_battle_pass_id_at(ServerTime::now_sec_i32())
}

pub(super) fn current_battle_pass_id_at(now_sec: i32) -> Option<i32> {
    let tables = config::configs::get();
    pick_current_battle_pass_id(tables.bp.iter().map(|bp| {
        (
            bp.bp_id,
            bp.activity_id,
            tables.battle_pass_bonuses(bp.bp_id).next().is_some(),
            tables
                .battle_pass_tasks(bp.bp_id)
                .filter(|task| task.is_online != 0)
                .any(|task| {
                    let Some(start) = ServerTime::config_datetime_sec(&task.start_time) else {
                        return false;
                    };
                    let Some(end) = ServerTime::config_datetime_sec(&task.end_time) else {
                        return false;
                    };
                    start <= now_sec && now_sec <= end
                }),
        )
    }))
}

pub(super) fn pick_current_battle_pass_id(
    candidates: impl IntoIterator<Item = (i32, i32, bool, bool)>,
) -> Option<i32> {
    candidates
        .into_iter()
        .filter(|(_, _, has_bonus, is_active)| *has_bonus && *is_active)
        .max_by_key(|(bp_id, activity_id, _, _)| (*activity_id > 0, *activity_id, *bp_id))
        .map(|(bp_id, _, _, _)| bp_id)
}

pub fn current_battle_pass() -> Option<&'static config::bp::Bp> {
    let bp_id = current_battle_pass_id()?;
    config::configs::get().battle_pass(bp_id)
}
