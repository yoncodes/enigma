use crate::error::AppError;
use database::db::game::explore;
use sonettobuf::{GetExploreSimpleInfoReply, WeekwalkVer2GetInfoReply};
use sqlx::SqlitePool;

mod entry;
mod interaction;
mod items;
mod movement;
mod snapshot;
mod weekwalk_v2;

pub use interaction::{InteractAction, InteractOutcome};
pub use items::UseItemOutcome;
pub use movement::{MoveOutcome, RoleMove};
pub use weekwalk_v2::{
    WeekwalkV2BattleContext, WeekwalkV2BattleSettlement,
    evaluate_cups as evaluate_weekwalk_v2_cups, is_weekwalk_v2_episode,
};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug)]
pub struct ExplorationManager {
    player_id: i64,
}

impl ExplorationManager {
    pub fn new(player_id: i64) -> Self {
        Self { player_id }
    }

    pub async fn simple_info(self, db: &SqlitePool) -> Result<GetExploreSimpleInfoReply, AppError> {
        explore_simple_info(db, self.player_id).await
    }

    pub async fn weekwalk_v2_info(
        self,
        db: &SqlitePool,
    ) -> Result<WeekwalkVer2GetInfoReply, AppError> {
        weekwalk_v2::info(db, self.player_id).await
    }

    pub async fn mark_weekwalk_v2_previous_settlement_shown(
        self,
        db: &SqlitePool,
    ) -> Result<(), AppError> {
        database::db::game::weekwalk_v2::mark_previous_settlement_shown(db, self.player_id).await?;
        Ok(())
    }

    pub async fn mark_weekwalk_v2_finished_shown(
        self,
        db: &SqlitePool,
        layer_id: i32,
    ) -> Result<sonettobuf::WeekwalkVer2MarkShowFinishedReply, AppError> {
        weekwalk_v2::mark_finished_shown(db, self.player_id, layer_id).await
    }

    pub async fn change_weekwalk_v2_group(
        self,
        db: &SqlitePool,
        layer_id: i32,
        battle_id: i32,
        select: i32,
    ) -> Result<sonettobuf::WeekwalkVer2ChangeHeroGroupSelectReply, AppError> {
        weekwalk_v2::change_group(db, self.player_id, layer_id, battle_id, select).await
    }

    pub async fn choose_weekwalk_v2_skill(
        self,
        db: &SqlitePool,
        no: i32,
        skill_ids: Vec<i32>,
    ) -> Result<sonettobuf::WeekwalkVer2ChooseSkillReply, AppError> {
        weekwalk_v2::choose_skill(db, self.player_id, no, skill_ids).await
    }

    pub async fn mark_weekwalk_v2_pop_rule(
        self,
        db: &SqlitePool,
    ) -> Result<sonettobuf::WeekwalkVer2MarkPopRuleReply, AppError> {
        weekwalk_v2::mark_pop_rule(db, self.player_id).await
    }

    pub async fn reset_weekwalk_v2_layer(
        self,
        db: &SqlitePool,
        layer_id: i32,
        battle_id: Option<i32>,
    ) -> Result<sonettobuf::WeekwalkVer2ResetLayerReply, AppError> {
        weekwalk_v2::reset_layer(db, self.player_id, layer_id, battle_id).await
    }

    pub async fn weekwalk_v2_settle_info(
        self,
        db: &SqlitePool,
    ) -> Result<sonettobuf::WeekwalkVer2GetSettleInfoReply, AppError> {
        weekwalk_v2::settle_info(db, self.player_id).await
    }

    pub async fn weekwalk_v2_hero_recommend(
        self,
        db: &SqlitePool,
        layer_id: i32,
    ) -> Result<sonettobuf::WeekwalkVer2HeroRecommendReply, AppError> {
        weekwalk_v2::hero_recommend(db, self.player_id, layer_id).await
    }

    pub async fn prepare_weekwalk_v2_battle(
        self,
        db: &SqlitePool,
        layer_id: i32,
        element_id: i32,
        choose_skill_ids: Vec<i32>,
    ) -> Result<WeekwalkV2BattleContext, AppError> {
        weekwalk_v2::prepare_battle(db, self.player_id, layer_id, element_id, choose_skill_ids)
            .await
    }

    pub async fn validate_weekwalk_v2_heroes(
        self,
        db: &SqlitePool,
        layer_id: i32,
        battle_id: i32,
        hero_ids: &[i32],
    ) -> Result<(), AppError> {
        weekwalk_v2::validate_battle_heroes(db, self.player_id, layer_id, battle_id, hero_ids).await
    }

    pub async fn complete_weekwalk_v2_battle(
        self,
        db: &SqlitePool,
        context: &WeekwalkV2BattleContext,
        fight_id: i64,
        used_hero_ids: &[i32],
        finished_task_ids: &[i32],
        hero_stats: &[database::db::game::weekwalk_v2::WeekwalkV2HeroBattleStat],
    ) -> Result<WeekwalkV2BattleSettlement, AppError> {
        weekwalk_v2::complete_battle(
            db,
            self.player_id,
            context,
            fight_id,
            used_hero_ids,
            finished_task_ids,
            hero_stats,
        )
        .await
    }

    pub async fn move_to(
        self,
        db: &SqlitePool,
        posx: i32,
        posy: i32,
        interact_id: Option<i32>,
    ) -> Result<MoveOutcome, AppError> {
        movement::move_to(db, self.player_id, posx, posy, interact_id).await
    }

    pub async fn use_item(
        self,
        db: &SqlitePool,
        uid: i64,
        posx: i32,
        posy: i32,
        interact_id: Option<i32>,
    ) -> Result<UseItemOutcome, AppError> {
        items::use_item(db, self.player_id, uid, posx, posy, interact_id).await
    }

    pub async fn interact(
        self,
        db: &SqlitePool,
        id: i32,
        params: Option<String>,
    ) -> Result<InteractOutcome, AppError> {
        interaction::interact(db, self.player_id, id, params).await
    }
}

async fn explore_simple_info(
    db: &SqlitePool,
    player_id: i64,
) -> Result<GetExploreSimpleInfoReply, AppError> {
    let (info, chapters, maps, _) = explore::get_explore_info(db, player_id).await?;
    let unlock_map_ids = ExplorationManager::new(player_id)
        .available_maps(db)
        .await?;

    Ok(GetExploreSimpleInfoReply {
        last_map_id: Some(info.last_map_id),
        chapter_simple: chapters.into_iter().map(Into::into).collect(),
        map_simple: maps.into_iter().map(Into::into).collect(),
        unlock_map_ids,
        is_show_bag: Some(info.is_show_bag),
    })
}
