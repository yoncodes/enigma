use crate::models::game::tasks::UserTask;
#[cfg(test)]
use common::time::ServerTime;
#[cfg(test)]
use sqlx::SqlitePool;

pub mod act128;
mod act229;
mod activity;
mod battle_pass;
mod ensure;
mod event;
mod progress;
mod query;
mod reconcile;
mod reset;
mod types;
mod weekwalk;
mod weekwalk_v2;

pub use act229::sync_act229_tasks;
pub use activity::{
    add_activity, add_activity_in_transaction, claim_activity_bonus,
    claim_activity_bonus_in_transaction, list_activity,
};
pub use battle_pass::{current_battle_pass, current_battle_pass_id};
#[cfg(test)]
use battle_pass::{current_battle_pass_id_at, pick_current_battle_pass_id};
pub(crate) use ensure::seed_configured_tasks_in_transaction;
pub use ensure::{
    ensure_battle_pass_tasks, ensure_bp_oper_act_tasks, ensure_tasks_for_type,
    ensure_turnback_tasks,
};
use ensure::{ensure_task, ensure_tasks_for_type_in_transaction};
pub use event::{
    ProductionLineAction, TaskEvent, sync_event_tasks, sync_event_tasks_in_transaction,
    sync_hero_invitation_claims_in_transaction,
};
use progress::{add_progress_in_transaction, ensure_min_progress_in_transaction};
pub use progress::{
    finish_all, finish_task, finish_task_in_transaction, finish_tasks_in_transaction, read_task,
    set_progress, sync_login_tasks, sync_progress,
};
use query::get_by_type_and_id;
pub use query::{
    claimable_expiry, claimable_tasks, get_by_id, has_claimable_activity, has_claimable_type,
    list_act_bp, list_battle_pass, list_by_types, list_turnback,
};
use reconcile::reconcile_necrologist_story_tasks_in_transaction;
pub use reconcile::{reconcile_necrologist_story_tasks, reconcile_store_link_package_tasks};
pub use reset::{reset_daily_tasks, reset_turnback_return_daily_tasks, reset_weekly_tasks};
use reset::{set_activity_expiry, set_task_loop_expiry, set_type_expiry};
use types::{ConfigTask, NewTask, max_finish_count, parse_time};
pub use types::{TaskLoopType, TaskType};
pub use weekwalk::sync_weekwalk_tasks;
pub(crate) use weekwalk::sync_weekwalk_tasks_in_transaction;
pub use weekwalk_v2::sync_weekwalk_v2_tasks;
pub(crate) use weekwalk_v2::{
    reset_weekwalk_v2_tasks_in_transaction, sync_weekwalk_v2_tasks_in_transaction,
};

#[cfg(test)]
mod tests;
