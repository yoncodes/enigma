use crate::{error::AppError, reward};
use database::db::game::command_post;
use sonettobuf::{
    CommandPostBonusAllReply, CommandPostBonusReply, CommandPostCharacterReadReply,
    CommandPostDispatchReply, CommandPostEventReadReply, CommandPostPaperReply,
    FinishCommandPostEventReply, GetCommandPostInfoReply,
};
use sqlx::SqlitePool;

const COMMAND_POST_CURRENT_VERSION_CONST_ID: i32 = 300;
const COMMAND_POST_EVENT_TYPE_DISPATCH: i32 = 4;
const COMMAND_POST_EVENT_STATE_GET_REWARD: i32 = 1;

pub struct CommandPostBonusClaim {
    pub reply: CommandPostBonusReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub struct CommandPostBonusAllClaim {
    pub reply: CommandPostBonusAllReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub struct CommandPostFinishEventClaim {
    pub reply: FinishCommandPostEventReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct CommandPostManager {
    player_id: i64,
}

impl CommandPostManager {
    pub fn new(player_id: i64) -> Self {
        Self { player_id }
    }

    pub async fn info(&self, db: &SqlitePool) -> Result<GetCommandPostInfoReply, AppError> {
        get_command_post_info(db, self.player_id).await
    }

    pub async fn read_character(
        &self,
        db: &SqlitePool,
        id: Option<i32>,
    ) -> Result<CommandPostCharacterReadReply, AppError> {
        command_post_character_read(db, self.player_id, id).await
    }

    pub async fn read_event(
        &self,
        db: &SqlitePool,
        id: Option<i32>,
    ) -> Result<CommandPostEventReadReply, AppError> {
        command_post_event_read(db, self.player_id, id).await
    }

    pub async fn claim_bonus(
        &self,
        db: &SqlitePool,
        bonus_id: Option<i32>,
    ) -> Result<CommandPostBonusClaim, AppError> {
        command_post_bonus(db, self.player_id, bonus_id).await
    }

    pub async fn claim_all_bonuses(
        &self,
        db: &SqlitePool,
    ) -> Result<CommandPostBonusAllClaim, AppError> {
        command_post_bonus_all(db, self.player_id).await
    }

    pub async fn compose_paper(&self, db: &SqlitePool) -> Result<CommandPostPaperReply, AppError> {
        command_post_paper(db, self.player_id).await
    }

    pub async fn dispatch(
        &self,
        db: &SqlitePool,
        event_id: Option<i32>,
        hero_ids: Vec<i32>,
    ) -> Result<CommandPostDispatchReply, AppError> {
        command_post_dispatch(db, self.player_id, event_id, hero_ids).await
    }

    pub async fn finish_event(
        &self,
        db: &SqlitePool,
        id: Option<i32>,
    ) -> Result<CommandPostFinishEventClaim, AppError> {
        finish_command_post_event(db, self.player_id, id).await
    }
}

async fn get_command_post_info(
    db: &SqlitePool,
    player_id: i64,
) -> Result<GetCommandPostInfoReply, AppError> {
    let (info, events, tasks, catch_tasks, gain_bonus, character_state) =
        command_post::get_command_post_info(db, player_id).await?;

    Ok(GetCommandPostInfoReply {
        event_list: events.into_iter().map(Into::into).collect(),
        tasks: tasks.into_iter().map(Into::into).collect(),
        catch_tasks: catch_tasks.into_iter().map(Into::into).collect(),
        gain_bonus,
        paper: Some(info.paper),
        catch_num: Some(info.catch_num),
        character_state,
    })
}

async fn command_post_character_read(
    db: &SqlitePool,
    player_id: i64,
    id: Option<i32>,
) -> Result<CommandPostCharacterReadReply, AppError> {
    if let Some(id) = id {
        command_post::read_command_post_character(db, player_id, id).await?;
    }

    Ok(CommandPostCharacterReadReply { id })
}

async fn command_post_event_read(
    db: &SqlitePool,
    player_id: i64,
    id: Option<i32>,
) -> Result<CommandPostEventReadReply, AppError> {
    if let Some(id) = id {
        command_post::read_command_post_event(db, player_id, id).await?;
    }

    Ok(CommandPostEventReadReply { id })
}

async fn command_post_bonus(
    db: &SqlitePool,
    player_id: i64,
    bonus_id: Option<i32>,
) -> Result<CommandPostBonusClaim, AppError> {
    let mut rewards = reward::RewardSet::default();
    let (info, _, _, _, _, _) = command_post::get_command_post_info(db, player_id).await?;
    let mut tx = db.begin().await?;
    if let Some(id) = bonus_id.and_then(|id| claimable_bonus_id(id, info.catch_num))
        && command_post::claim_command_post_bonus_in_transaction(&mut tx, player_id, id).await?
    {
        rewards = reward::parse(&config::configs::get().copost_bonus.get(id).unwrap().bonus);
    }

    let material_changes = rewards.material_changes();
    let rewards = reward::apply_in_transaction(&mut tx, db, player_id, rewards).await?;
    tx.commit().await?;

    Ok(CommandPostBonusClaim {
        reply: CommandPostBonusReply { bonus_id },
        rewards,
        material_changes,
    })
}

async fn command_post_bonus_all(
    db: &SqlitePool,
    player_id: i64,
) -> Result<CommandPostBonusAllClaim, AppError> {
    let (info, _, _, _, gained, _) = command_post::get_command_post_info(db, player_id).await?;
    let mut bonus_ids = claimable_bonus_ids(info.catch_num, &gained);
    let mut reward_set = reward::RewardSet::default();
    let mut tx = db.begin().await?;

    for id in bonus_ids.iter().copied() {
        if command_post::claim_command_post_bonus_in_transaction(&mut tx, player_id, id).await? {
            reward_set.extend(reward::parse(
                &config::configs::get().copost_bonus.get(id).unwrap().bonus,
            ));
        }
    }

    bonus_ids.sort_unstable();
    let material_changes = reward_set.material_changes();
    let rewards = reward::apply_in_transaction(&mut tx, db, player_id, reward_set).await?;
    tx.commit().await?;

    Ok(CommandPostBonusAllClaim {
        reply: CommandPostBonusAllReply {
            bonus_id: bonus_ids,
        },
        rewards,
        material_changes,
    })
}

async fn command_post_paper(
    db: &SqlitePool,
    player_id: i64,
) -> Result<CommandPostPaperReply, AppError> {
    let paper = command_post::compose_command_post_paper(db, player_id).await?;

    Ok(CommandPostPaperReply { paper: Some(paper) })
}

async fn command_post_dispatch(
    db: &SqlitePool,
    player_id: i64,
    event_id: Option<i32>,
    hero_ids: Vec<i32>,
) -> Result<CommandPostDispatchReply, AppError> {
    let Some(event_id) = event_id else {
        return Ok(CommandPostDispatchReply { event: None });
    };
    let Some(event) = config::configs::get().copost_event.get(event_id) else {
        return Ok(CommandPostDispatchReply { event: None });
    };
    if event.event_type != COMMAND_POST_EVENT_TYPE_DISPATCH {
        return Ok(CommandPostDispatchReply { event: None });
    }

    let start_time = common::time::ServerTime::now_ms();
    let bonus_hero_ids = event
        .cha_id
        .as_ref()
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_i64().and_then(|id| i32::try_from(id).ok()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let duration_secs = dispatch_duration_secs(
        event.all_time,
        event.reduce_time,
        &bonus_hero_ids,
        &hero_ids,
    );
    let end_time = start_time + i64::from(duration_secs) * 1000;
    let event = command_post::dispatch_command_post_event(
        db, player_id, event_id, &hero_ids, start_time, end_time,
    )
    .await?;

    Ok(CommandPostDispatchReply {
        event: Some(event.into()),
    })
}

fn dispatch_duration_secs(
    all_time: i32,
    reduce_time: i32,
    bonus_hero_ids: &[i32],
    dispatched_hero_ids: &[i32],
) -> i32 {
    let has_bonus_hero = bonus_hero_ids
        .iter()
        .any(|hero_id| dispatched_hero_ids.contains(hero_id));
    if has_bonus_hero {
        (all_time - reduce_time).max(0)
    } else {
        all_time.max(0)
    }
}

async fn finish_command_post_event(
    db: &SqlitePool,
    player_id: i64,
    id: Option<i32>,
) -> Result<CommandPostFinishEventClaim, AppError> {
    let mut rewards = reward::RewardSet::default();
    let mut tx = db.begin().await?;
    if let Some(id) = id
        && command_post::finish_command_post_event_in_transaction(
            &mut tx,
            player_id,
            id,
            COMMAND_POST_EVENT_STATE_GET_REWARD,
        )
        .await?
        && let Some(event) = config::configs::get().copost_event.get(id)
        && !event.bonus.trim().is_empty()
    {
        rewards = reward::parse(&event.bonus);
    }

    let material_changes = rewards.material_changes();
    let rewards = reward::apply_in_transaction(&mut tx, db, player_id, rewards).await?;
    tx.commit().await?;

    Ok(CommandPostFinishEventClaim {
        reply: FinishCommandPostEventReply { id },
        rewards,
        material_changes,
    })
}

fn claimable_bonus_id(id: i32, catch_num: i32) -> Option<i32> {
    let tables = config::configs::get();
    let info = tables.copost_bonus.get(id)?;
    let current_version = command_post_current_version();

    (info.version_id <= current_version && info.point_num <= catch_num).then_some(id)
}

fn claimable_bonus_ids(catch_num: i32, gained: &[i32]) -> Vec<i32> {
    let tables = config::configs::get();
    let current_version = command_post_current_version();
    let gained = gained
        .iter()
        .copied()
        .collect::<std::collections::HashSet<_>>();

    tables
        .copost_bonus
        .iter()
        .filter(|bonus| bonus.version_id <= current_version)
        .filter(|bonus| bonus.point_num <= catch_num)
        .filter(|bonus| !gained.contains(&bonus.id))
        .map(|bonus| bonus.id)
        .collect()
}

fn command_post_current_version() -> i32 {
    config::configs::get()
        .copost_const
        .get(COMMAND_POST_CURRENT_VERSION_CONST_ID)
        .map(|row| row.value)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::dispatch_duration_secs;

    #[test]
    fn dispatch_duration_applies_reduce_time_once_when_bonus_hero_matches() {
        assert_eq!(
            dispatch_duration_secs(10, 5, &[3020, 3033, 3055], &[3020, 3033, 3055, 3072]),
            5
        );
        assert_eq!(dispatch_duration_secs(10, 5, &[3023], &[3023, 3072]), 5);
        assert_eq!(dispatch_duration_secs(10, 5, &[3023], &[3072, 3073]), 10);
        assert_eq!(dispatch_duration_secs(10, 5, &[], &[3072, 3073]), 10);
        assert_eq!(dispatch_duration_secs(3, 5, &[3023], &[3023]), 0);
    }
}
