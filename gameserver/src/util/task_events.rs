use crate::{error::AppError, net::context::ConnectionContext};
use database::{
    db::game::achievements::{self, AchievementSnapshotScope},
    models::game::achievements::Achievement,
};
use logic::task::{TaskEvent, TaskType, UserTask};
use sonettobuf::{CmdId, RedDotGroup, RedDotInfo, UpdateAchievementPush, UpdateTaskPush};
use std::{collections::BTreeMap, future::Future, pin::Pin};

use super::push;

pub async fn notify_tasks(
    ctx: &mut ConnectionContext,
    tasks: Vec<UserTask>,
) -> Result<(), AppError> {
    if tasks.is_empty() {
        return Ok(());
    }

    let activity_info = ctx.player()?.tasks.activity_info(ctx.state.db).await?;
    for (family, tasks) in task_push_groups(tasks) {
        let red_dot_types = logic::task::recurring_red_dot_types(
            tasks
                .iter()
                .map(|task| (task.type_id, task.has_finished, task.finish_count)),
        );
        ctx.notify(
            CmdId::UpdateTaskPushCmd,
            UpdateTaskPush {
                task_info: tasks.into_iter().map(Into::into).collect(),
                activity_info: activity_info.clone(),
            },
        )
        .await?;
        notify_task_family_red_dots(ctx, family, red_dot_types).await?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum TaskPushFamily {
    ActBp(i32),
    Activity220(i32),
    Activity229,
    VersionActivity,
    BattlePass,
    Other,
}

fn task_push_groups(tasks: Vec<UserTask>) -> Vec<(TaskPushFamily, Vec<UserTask>)> {
    let mut groups = BTreeMap::<TaskPushFamily, Vec<UserTask>>::new();
    for task in tasks {
        let family = match TaskType::from_id(task.type_id) {
            Some(TaskType::ActBp) => TaskPushFamily::ActBp(task.activity_id),
            Some(TaskType::Activity220) => TaskPushFamily::Activity220(task.activity_id),
            Some(TaskType::Activity229) => TaskPushFamily::Activity229,
            Some(TaskType::VersionActivity) => TaskPushFamily::VersionActivity,
            Some(TaskType::BattlePass) => TaskPushFamily::BattlePass,
            _ => TaskPushFamily::Other,
        };
        groups.entry(family).or_default().push(task);
    }
    groups.into_iter().collect()
}

fn notify_task_family_red_dots<'a>(
    ctx: &'a mut ConnectionContext,
    family: TaskPushFamily,
    recurring_types: Vec<i32>,
) -> Pin<Box<dyn Future<Output = Result<(), AppError>> + Send + 'a>> {
    Box::pin(async move {
        let groups = match family {
            TaskPushFamily::ActBp(activity_id) => {
                ctx.player()?
                    .red_dot
                    .act233_groups(ctx.state.db, activity_id)
                    .await?
            }
            TaskPushFamily::Activity220(activity_id) => vec![
                ctx.player()?
                    .red_dot
                    .act220_group(ctx.state.db, activity_id)
                    .await?,
            ],
            TaskPushFamily::Activity229 => {
                vec![ctx.player()?.red_dot.act229_group(ctx.state.db).await?]
            }
            TaskPushFamily::VersionActivity => {
                let red_dot = ctx
                    .player()?
                    .tasks
                    .recurring_red_dot(ctx.state.db, TaskType::VersionActivity.id())
                    .await?
                    .ok_or(AppError::InvalidRequest)?;
                vec![RedDotGroup {
                    define_id: red_dot.define_id,
                    infos: vec![RedDotInfo {
                        id: 0,
                        value: red_dot.value,
                        time: Some(red_dot.expiry),
                        ext: None,
                    }],
                    replace_all: Some(true),
                }]
            }
            TaskPushFamily::BattlePass => {
                ctx.player()?
                    .red_dot
                    .battle_pass_groups(ctx.state.db)
                    .await?
            }
            TaskPushFamily::Other => {
                notify_task_red_dots(ctx, recurring_types).await?;
                return Ok(());
            }
        };
        push::send_red_dot_groups(ctx, groups).await
    })
}

pub async fn notify_task_red_dots(
    ctx: &mut ConnectionContext,
    type_ids: Vec<i32>,
) -> Result<(), AppError> {
    for type_id in type_ids {
        let Some(red_dot) = ctx
            .player()?
            .tasks
            .recurring_red_dot(ctx.state.db, type_id)
            .await?
        else {
            continue;
        };
        push::send_red_dot_value_push(
            ctx,
            red_dot.define_id,
            vec![0],
            false,
            red_dot.value,
            red_dot.expiry,
        )
        .await?;
    }
    Ok(())
}

pub async fn notify_achievements(
    ctx: &mut ConnectionContext,
    player_id: i64,
    updated: Vec<Achievement>,
) -> Result<(), AppError> {
    if updated.is_empty() {
        return Ok(());
    }

    ctx.player_mut()?.collection.track_updates(&updated);
    let any_visible_finish = updated.iter().any(|achievement| {
        achievement.has_finish
            && !achievements::is_hidden_achievement_task(achievement.achievement_id)
    });

    ctx.notify(
        CmdId::UpdateAchievementPushCmd,
        UpdateAchievementPush {
            infos: updated.into_iter().map(Into::into).collect(),
        },
    )
    .await?;

    if any_visible_finish {
        push::send_player_card_info_push(ctx, player_id).await?;
        let red_dot_infos = ctx
            .player()?
            .red_dot
            .infos(
                ctx.state.db,
                vec![crate::types::red_dot_id::RedDotId::AchievementFinish.id()],
            )
            .await?
            .red_dot_infos;
        push::send_red_dot_groups(ctx, red_dot_infos).await?;
    }

    Ok(())
}

pub async fn sync_snapshot_achievements(
    ctx: &mut ConnectionContext,
    player_id: i64,
    scope: AchievementSnapshotScope,
) -> Result<(), AppError> {
    let db = ctx.state.db;
    let updated = ctx
        .player_mut()?
        .collection
        .reconcile_live_achievements(db, scope)
        .await?;
    notify_achievements(ctx, player_id, updated).await
}

pub async fn notify(
    ctx: &mut ConnectionContext,
    player_id: i64,
    event: TaskEvent,
) -> Result<(), AppError> {
    let db = ctx.state.db;
    let updated_tasks = ctx.player_mut()?.tasks.sync_event(db, event).await?;
    let act186_pushes = ctx
        .player_mut()?
        .activity
        .sync_act186_tasks(db, event)
        .await?;
    let updated_achievements = ctx
        .player_mut()?
        .collection
        .sync_task_event(db, event)
        .await?;

    notify_tasks(ctx, updated_tasks).await?;
    for push in act186_pushes {
        ctx.notify(CmdId::Act186TaskPushCmd, push).await?;
    }

    notify_achievements(ctx, player_id, updated_achievements).await?;

    if let Some(count) = event.hero_touch_count() {
        ctx.player()?
            .profile
            .increment_hero_cover_times(ctx.state.db, count)
            .await?;
        crate::util::push::send_player_card_info_push(ctx, player_id).await?;
    }

    Ok(())
}
