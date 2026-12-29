use crate::{error::AppError, reward, task::TaskEvent};
use database::db::game::{necrologist_story, stories, tasks as task_db};
use sonettobuf::{
    GetHeroStoryReply, GetNecrologistStoryReply, GetStoryFinishReply, GetStoryReply,
    HeroStoryCommonTaskReply, HeroStoryPlotFinishReply, HeroStoryWeekTaskGetReply,
    NecrologistStory, NecrologistStoryPlotInfo, NecrologistStorySituationValue,
    UnlocHeroStoryReply, UpdateNecrologistStoryReply, UpdateStoryReply,
};
use sqlx::SqlitePool;
use std::collections::BTreeMap;

mod schedule;

const FINISHED_STEP: i32 = -1;
const HERO_STORY_WEEK_TASK_BONUS_CONST_ID: i32 = 139;

pub struct StoryUpdate {
    pub reply: UpdateStoryReply,
    pub finished_story_id: Option<i32>,
}

#[derive(Clone, Copy, Debug)]
pub struct StoryManager {
    player_id: i64,
}

impl StoryManager {
    pub fn new(player_id: i64) -> Self {
        Self { player_id }
    }

    pub async fn get(&self, db: &SqlitePool) -> Result<GetStoryReply, AppError> {
        Ok(GetStoryReply {
            finish_list: stories::get_finished_stories(db, self.player_id).await?,
            processing_list: stories::get_processing_stories(db, self.player_id)
                .await?
                .into_iter()
                .map(Into::into)
                .collect(),
        })
    }

    pub async fn finish_state(
        &self,
        db: &SqlitePool,
        story_id: i32,
    ) -> Result<GetStoryFinishReply, AppError> {
        Ok(GetStoryFinishReply {
            is_finish: Some(stories::is_story_finished(db, self.player_id, story_id).await?),
        })
    }

    pub async fn update(
        &self,
        db: &SqlitePool,
        story_id: i32,
        step_id: i32,
        favor: i32,
    ) -> Result<StoryUpdate, AppError> {
        if step_id == FINISHED_STEP {
            stories::finish_story(db, self.player_id, story_id).await?;
            return Ok(StoryUpdate {
                reply: UpdateStoryReply {},
                finished_story_id: Some(story_id),
            });
        }

        stories::update_processing_story(db, self.player_id, story_id, step_id, favor).await?;
        Ok(StoryUpdate {
            reply: UpdateStoryReply {},
            finished_story_id: None,
        })
    }

    pub async fn hero_story(&self, db: &SqlitePool) -> Result<GetHeroStoryReply, AppError> {
        stories::sync_hero_story_states(db, self.player_id, config::configs::get()).await?;
        let states = stories::get_hero_story_states(db, self.player_id).await?;
        let (week_progress, week_has_get) =
            stories::get_hero_story_week_state(db, self.player_id).await?;

        Ok(GetHeroStoryReply {
            new_story_list: states
                .iter()
                .filter(|state| state.is_new)
                .map(|state| state.story_id)
                .collect(),
            story_infos: states.into_iter().map(Into::into).collect(),
            times: schedule::times(),
            left_num: Some(0),
            today_exchange: Some(0),
            week_progress: Some(week_progress),
            week_has_get: Some(week_has_get),
        })
    }

    pub async fn sync_week_task_progress(&self, db: &SqlitePool) -> Result<(i32, bool), AppError> {
        let max_weekly_define_id = config::configs::get()
            .task_activity_bonus
            .iter()
            .filter(|bonus| bonus.r#type == task_db::TaskType::Weekly.id())
            .map(|bonus| bonus.id)
            .max()
            .unwrap_or(0);
        let reached = if max_weekly_define_id > 0 {
            task_db::list_activity(db, self.player_id, vec![task_db::TaskType::Weekly.id()])
                .await?
                .into_iter()
                .any(|activity| activity.define_id >= max_weekly_define_id)
        } else {
            false
        };
        Ok(stories::sync_hero_story_week_progress(db, self.player_id, reached).await?)
    }

    pub async fn claim_week_task(
        &self,
        db: &SqlitePool,
    ) -> Result<
        (
            HeroStoryWeekTaskGetReply,
            reward::AppliedRewards,
            Vec<(u32, u32, i32)>,
        ),
        AppError,
    > {
        let bonus = config::configs::get()
            .r#const
            .get(HERO_STORY_WEEK_TASK_BONUS_CONST_ID)
            .map(|row| reward::parse(&row.value))
            .unwrap_or_default();
        let mut tx = db.begin().await?;
        if !stories::claim_hero_story_week_task_in_transaction(&mut tx, self.player_id).await? {
            return Err(AppError::InvalidRequest);
        }
        let material_changes = bonus.material_changes();
        let applied = reward::apply_in_transaction(&mut tx, db, self.player_id, bonus).await?;
        tx.commit().await?;
        Ok((HeroStoryWeekTaskGetReply {}, applied, material_changes))
    }

    pub async fn unlock_hero_story(
        &self,
        db: &SqlitePool,
        story_id: i32,
    ) -> Result<(UnlocHeroStoryReply, reward::ConsumedRewards), AppError> {
        let story = config::configs::get()
            .hero_story
            .get(story_id)
            .ok_or(AppError::InvalidRequest)?;
        let cost = if schedule::is_active(story_id, common::time::ServerTime::now_sec_i32()) {
            &story.unlock
        } else {
            &story.permanent_unlock
        };
        let cost = reward::parse_strict(cost)?;

        stories::sync_hero_story_states(db, self.player_id, config::configs::get()).await?;
        let mut tx = db.begin().await?;
        let state = stories::unlock_hero_story(&mut tx, self.player_id, story_id)
            .await?
            .ok_or(AppError::InvalidRequest)?;
        let consumed = reward::RewardManager::new(self.player_id)
            .consume(&mut tx, &cost)
            .await?;
        tx.commit().await?;

        Ok((
            UnlocHeroStoryReply {
                info: Some(state.into()),
            },
            consumed,
        ))
    }

    pub async fn necrologist_story(
        &self,
        db: &SqlitePool,
        story_id: i32,
        tables: &config::GameDB,
    ) -> Result<GetNecrologistStoryReply, AppError> {
        necrologist_story::sync_stories(db, self.player_id, story_id, tables).await?;
        let states = necrologist_story::get_stories(db, self.player_id, story_id, tables).await?;
        let mut story = Vec::with_capacity(states.len());

        for state in states {
            let plot_infos = necrologist_story::get_plots(db, self.player_id, state.story_id)
                .await?
                .into_iter()
                .map(|plot| {
                    let values = serde_json::from_str::<BTreeMap<String, i32>>(&plot.values_json)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(key, value)| NecrologistStorySituationValue {
                            key: Some(key),
                            value: Some(value),
                        })
                        .collect();

                    NecrologistStoryPlotInfo {
                        id: Some(plot.plot_id),
                        state: Some(plot.state),
                        values,
                        selected_options: serde_json::from_str(&plot.selected_options_json)
                            .unwrap_or_default(),
                        unlock_end_ids: serde_json::from_str(&plot.unlock_end_ids_json)
                            .unwrap_or_default(),
                        last_selected_options: serde_json::from_str(
                            &plot.last_selected_options_json,
                        )
                        .unwrap_or_default(),
                        last_end_id: Some(plot.last_end_id),
                    }
                })
                .collect();

            story.push(NecrologistStory {
                story_id: Some(state.story_id),
                info: Some(state.info),
                plot_infos,
            });
        }

        Ok(GetNecrologistStoryReply { story })
    }

    pub async fn finish_hero_story_plot(
        &self,
        db: &SqlitePool,
        plot_id: i32,
        tables: &config::GameDB,
    ) -> Result<(HeroStoryPlotFinishReply, TaskEvent), AppError> {
        let group = tables
            .hero_story_plot_group
            .get(plot_id)
            .ok_or(AppError::InvalidRequest)?;
        let story = tables
            .hero_story
            .get(group.story_id)
            .ok_or(AppError::InvalidRequest)?;
        if !stories::is_hero_story_unlocked(db, self.player_id, story.id).await? {
            return Err(AppError::InvalidRequest);
        }

        Ok((
            HeroStoryPlotFinishReply {
                plot: Some(plot_id),
            },
            TaskEvent::HeroStoryPlotFinish {
                activity_id: story.activity_id,
                plot_group_id: group.id,
            },
        ))
    }

    pub fn hero_story_common_task(
        &self,
        id: i32,
        num: i32,
    ) -> Result<(HeroStoryCommonTaskReply, TaskEvent), AppError> {
        if id <= 0 || num <= 0 {
            return Err(AppError::InvalidRequest);
        }
        Ok((
            HeroStoryCommonTaskReply {
                id: Some(id),
                num: Some(num),
            },
            TaskEvent::HeroStoryCommonTask { id, num },
        ))
    }

    pub async fn update_necrologist_story(
        &self,
        db: &SqlitePool,
        story_id: i32,
        info: String,
        plot_infos: Vec<NecrologistStoryPlotInfo>,
    ) -> Result<UpdateNecrologistStoryReply, AppError> {
        necrologist_story::update_story(
            db,
            self.player_id,
            story_id,
            info.clone(),
            plot_infos.clone(),
        )
        .await?;

        Ok(UpdateNecrologistStoryReply {
            story_id: Some(story_id),
            info: Some(info),
            plot_infos,
        })
    }
}

#[cfg(test)]
mod tests;
