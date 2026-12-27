use super::*;

impl ActivityManager {
    pub async fn act220_info(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<GetAct220InfoReply, AppError> {
        act220_info(db, self.player_id, activity_id).await
    }

    pub async fn finish_act220_episode(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
        episode_id: Option<i32>,
        progress: Option<String>,
    ) -> Result<act220::Act220Finish, AppError> {
        finish_act220_episode(db, self.player_id, activity_id, episode_id, progress).await
    }

    pub async fn act107_goods_info(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<Get107GoodsInfoReply, AppError> {
        act107_goods_info(db, self.player_id, activity_id).await
    }

    pub async fn buy_act107_goods(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
        id: Option<i32>,
        num: Option<i32>,
    ) -> Result<Act107Purchase, AppError> {
        buy_act107_goods(db, self.player_id, activity_id, id, num).await
    }

    pub async fn infos(&mut self, db: &SqlitePool) -> Result<GetActivityInfosReply, AppError> {
        let mut infos = catalog_infos();
        apply_bp_activity(&mut infos);
        apply_act125_activity(&mut infos);
        apply_activity_state(db, self.player_id, &mut infos).await?;

        Ok(GetActivityInfosReply {
            activity_infos: infos,
        })
    }

    pub async fn infos_with_param(
        &mut self,
        db: &SqlitePool,
        activity_ids: &[i32],
    ) -> Result<GetActivityInfosWithParamReply, AppError> {
        let requested = activity_ids.iter().copied().collect::<HashSet<_>>();
        let mut infos = catalog_infos();
        apply_bp_activity(&mut infos);
        apply_act125_activity(&mut infos);
        if !requested.is_empty() {
            infos.retain(|info| info.id.is_some_and(|id| requested.contains(&(id as i32))));
        }
        apply_activity_state(db, self.player_id, &mut infos).await?;

        Ok(GetActivityInfosWithParamReply {
            activity_infos: infos,
        })
    }

    pub async fn mark_new_stages_read(
        &mut self,
        db: &SqlitePool,
        mut ids: Vec<u32>,
    ) -> Result<ActivityNewStageReadReply, AppError> {
        ids.sort_unstable();
        ids.dedup();

        for id in &ids {
            activity_state::set_activity_flag(
                db,
                self.player_id,
                *id as i32,
                ActivityStateKind::ActivityNewStage,
                false,
            )
            .await?;
        }

        Ok(ActivityNewStageReadReply { id: ids })
    }

    pub async fn unlock_permanent(
        &mut self,
        db: &SqlitePool,
        id: Option<u32>,
    ) -> Result<UnlockPermanentReply, AppError> {
        if let Some(id) = id {
            activity_state::set_activity_flag(
                db,
                self.player_id,
                id as i32,
                ActivityStateKind::ActivityPermanentUnlock,
                true,
            )
            .await?;
        }

        Ok(UnlockPermanentReply { id })
    }

    pub fn act123_infos(&self, activity_id: Option<i32>) -> Get123InfosReply {
        act123_infos(activity_id)
    }

    pub async fn act153_infos(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<Get153InfosReply, AppError> {
        act153_infos(
            db,
            self.player_id,
            activity_id,
            common::time::ServerTime::now_ms(),
        )
        .await
    }

    pub async fn act217_infos(
        &mut self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<Get217InfosReply, AppError> {
        act217_infos(db, self.player_id, activity_id).await
    }

    pub fn act228_info(&self, activity_id: Option<i32>) -> GetAct228InfoReply {
        act228_info(activity_id)
    }

    pub fn act228_flip_grid(&self, activity_id: Option<i32>) -> Act228FlipGridGridReply {
        act228_flip_grid(activity_id)
    }

    pub fn act228_get_final_bonus(&self, activity_id: Option<i32>) -> Act228GetFinalBonusReply {
        act228_get_final_bonus(activity_id)
    }

    pub async fn act229_info(
        &mut self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<GetAct229InfoReply, AppError> {
        act229_info(db, self.player_id, activity_id).await
    }

    pub async fn act236_info(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<GetAct236InfoReply, AppError> {
        act236_info(db, self.player_id, activity_id).await
    }

    pub async fn act236_get_auto_gain_reward(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
        reward_ids: Vec<i32>,
    ) -> Result<act236::Act236RewardClaim, AppError> {
        act236_get_auto_gain_reward(db, self.player_id, activity_id, reward_ids).await
    }

    pub async fn act239_info(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<GetAct239InfoReply, AppError> {
        act239_info(db, self.player_id, activity_id).await
    }

    pub async fn party_outside_info(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<GetPartyOutSideInfoReply, AppError> {
        party_outside_info(db, self.player_id, activity_id).await
    }

    pub async fn act239_bonus(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
        id: Option<i32>,
    ) -> Result<act239::Act239Claim, AppError> {
        act239_bonus(db, self.player_id, activity_id, id).await
    }

    pub async fn get_gallery_infos(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<sonettobuf::GetGalleryInfosReply, AppError> {
        get_gallery_infos(db, self.player_id, activity_id).await
    }

    pub async fn get_act128_exp(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
        boss_type: Option<i32>,
    ) -> Result<act128::Act128ExpClaim, AppError> {
        get_act128_exp(db, self.player_id, activity_id, boss_type).await
    }

    pub async fn act128_info(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<Get128InfosReply, AppError> {
        act128_info(db, self.player_id, activity_id).await
    }

    pub async fn change_act128_mode(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        open: bool,
    ) -> Result<sonettobuf::Act128ChangeActModeReply, AppError> {
        change_act_mode(db, self.player_id, activity_id, open).await
    }

    pub async fn set_act128_team(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        boss_id: i32,
        front: Vec<sonettobuf::Act128ActModeHeroSlot>,
        back: Vec<sonettobuf::Act128ActModeHeroSlot>,
        add_bond_group_id: i32,
    ) -> Result<sonettobuf::SetAct128TeamReply, AppError> {
        set_act128_team(
            db,
            self.player_id,
            activity_id,
            boss_id,
            front,
            back,
            add_bond_group_id,
        )
        .await
    }

    pub async fn reset_act128_team(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        boss_id: i32,
    ) -> Result<sonettobuf::ResetAct128TeamReply, AppError> {
        reset_act128_team(db, self.player_id, activity_id, boss_id).await
    }

    pub async fn act116_info(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
        tables: &config::GameDB,
    ) -> Result<Get116InfosReply, AppError> {
        act116_info(
            db,
            self.player_id,
            activity_id,
            tables,
            common::time::ServerTime::now_ms(),
        )
        .await
    }

    pub async fn upgrade_act116_element(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        element_id: i32,
        tables: &config::GameDB,
    ) -> Result<act116::Activity116Cost<UpgradeElementReply>, AppError> {
        upgrade_element(db, self.player_id, activity_id, element_id, tables).await
    }

    pub async fn build_act116_trap(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        trap_id: i32,
        tables: &config::GameDB,
    ) -> Result<act116::Activity116Cost<BuildTrapReply>, AppError> {
        build_trap(db, self.player_id, activity_id, trap_id, tables).await
    }

    pub async fn put_act116_trap(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        trap_id: i32,
        tables: &config::GameDB,
    ) -> Result<PutTrapReply, AppError> {
        put_trap(db, self.player_id, activity_id, trap_id, tables).await
    }

    pub async fn get_act128_milestone_bonus(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
    ) -> Result<act128::Act128MilestoneClaim, AppError> {
        get_act128_milestone_bonus(db, self.player_id, activity_id).await
    }

    pub async fn get_act128_total_rewards(
        &self,
        db: &SqlitePool,
        activity_id: Option<i32>,
        boss_id: Option<i32>,
    ) -> Result<act128::Act128TotalRewardsClaim, AppError> {
        get_act128_total_rewards(db, self.player_id, activity_id, boss_id).await
    }

    pub fn act229_battle_episode(&self, activity_id: i32, stage_id: i32) -> Result<i32, AppError> {
        act229_battle_episode(activity_id, stage_id)
    }

    pub async fn ensure_act229_heroes_available(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        stage_id: i32,
        heroes: &[Act229HeroNo],
    ) -> Result<(), AppError> {
        act229_heroes_available(db, self.player_id, activity_id, stage_id, heroes).await
    }

    pub async fn finish_act229_battle(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        stage_id: i32,
        round: i32,
        star: i32,
        heroes: &[Act229HeroNo],
    ) -> Result<Act229BattleFinishPush, AppError> {
        finish_act229_battle(
            db,
            self.player_id,
            activity_id,
            stage_id,
            round,
            star,
            heroes,
        )
        .await
    }

    pub async fn reset_act229_stage(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        stage_id: i32,
    ) -> Result<(Act229ResetStageReply, sonettobuf::Act229StageTeamSubIdPush), AppError> {
        reset_act229_stage(db, self.player_id, activity_id, stage_id).await
    }

    pub async fn modify_act229_skill(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        stage_id: i32,
        skill_ids: Vec<i32>,
    ) -> Result<Act229ModifySkillReply, AppError> {
        modify_act229_skill(db, self.player_id, activity_id, stage_id, skill_ids).await
    }

    pub async fn modify_act229_stage_sub_ids(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        stage_sub_ids: Vec<Act229StageTeamSubIdNo>,
    ) -> Result<Act229ModifyStageSubIdReply, AppError> {
        modify_act229_stage_sub_ids(db, self.player_id, activity_id, stage_sub_ids).await
    }

    pub async fn touch_act229_stage_teams(
        &self,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        snapshot_id: i32,
        sub_ids: &[i32],
    ) -> Result<Option<Act229StageTeamSubIdPush>, AppError> {
        touch_act229_stage_teams(tx, self.player_id, snapshot_id, sub_ids).await
    }

    pub async fn act243_info(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<GetAct243InfoReply, AppError> {
        act243_info(db, self.player_id, activity_id).await
    }

    pub async fn act243_info_push(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<Act243InfoPush, AppError> {
        act243_info_push(db, self.player_id, activity_id).await
    }

    pub async fn report_act243_episode(
        &self,
        db: &SqlitePool,
        report: Act243EpisodeReport,
    ) -> Result<act243::Act243Report, AppError> {
        act243::report_episode(db, self.player_id, report).await
    }

    pub async fn upgrade_act243_gift(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        gift_point: i32,
    ) -> Result<act243::Act243Cost<sonettobuf::Act243UpgradeGiftReply>, AppError> {
        act243::upgrade_gift(db, self.player_id, activity_id, gift_point).await
    }

    pub async fn unlock_act243_racer(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        racer_id: i32,
    ) -> Result<act243::Act243Cost<sonettobuf::Act243UnlockRacerReply>, AppError> {
        act243::unlock_racer(db, self.player_id, activity_id, racer_id).await
    }

    pub async fn act245_info(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<Act245InfoResult, AppError> {
        act245_info(db, self.player_id, activity_id).await
    }

    pub async fn act245_summon(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        count: i32,
    ) -> Result<Act245SummonResult, AppError> {
        act245_summon(db, self.player_id, activity_id, count).await
    }

    pub async fn act246_info(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<GetAct246InfoReply, AppError> {
        act246_info(db, self.player_id, activity_id).await
    }

    pub async fn act246_scratch(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        card_id: i32,
        index: i32,
    ) -> Result<Act246ScratchResult, AppError> {
        act246_scratch(db, self.player_id, activity_id, card_id, index).await
    }

    pub async fn act244_info(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<GetAct244InfoReply, AppError> {
        act244_info(db, self.player_id, activity_id).await
    }

    pub async fn act244_start_episode(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        episode_id: i32,
    ) -> Result<sonettobuf::Act244StartEpisodeReply, AppError> {
        act244_start_episode(db, self.player_id, activity_id, episode_id).await
    }

    pub async fn act244_settle_episode(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        episode_id: i32,
        is_pass: bool,
        stars: Vec<i32>,
        score: Option<i32>,
    ) -> Result<Act244SettleResult, AppError> {
        act244_settle_episode(
            db,
            self.player_id,
            activity_id,
            episode_id,
            is_pass,
            stars,
            score,
        )
        .await
    }

    pub async fn act244_modify_team(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        team_index: i32,
        hero_ids: Vec<i32>,
    ) -> Result<sonettobuf::Act244ModifyTeamReply, AppError> {
        act244_modify_team(db, self.player_id, activity_id, team_index, hero_ids).await
    }

    pub async fn act244_modify_team_index(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        team_index: i32,
    ) -> Result<sonettobuf::Act244ModifyTeamIndexReply, AppError> {
        act244_modify_team_index(db, self.player_id, activity_id, team_index).await
    }

    pub async fn act244_upgrade_hero(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        hero_id: i32,
    ) -> Result<Act244UpgradeHeroResult, AppError> {
        act244_upgrade_hero(db, self.player_id, activity_id, hero_id).await
    }

    pub async fn act244_active_talent(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        talent_id: i32,
    ) -> Result<Act244ActiveTalentResult, AppError> {
        act244_active_talent(db, self.player_id, activity_id, talent_id).await
    }

    pub async fn act244_reset_talent(
        &self,
        db: &SqlitePool,
        activity_id: i32,
        talent_branch: i32,
    ) -> Result<Act244ResetTalentResult, AppError> {
        act244_reset_talent(db, self.player_id, activity_id, talent_branch).await
    }

    pub async fn act244_receive_star_bonus(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<Act244StarBonusResult, AppError> {
        act244_receive_star_bonus(db, self.player_id, activity_id).await
    }

    pub async fn act244_receive_challenge_bonus(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<Act244ChallengeBonusResult, AppError> {
        act244_receive_challenge_bonus(db, self.player_id, activity_id).await
    }
}
