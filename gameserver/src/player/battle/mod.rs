use crate::error::AppError;
use crate::logic::reward::{self, ConsumedRewards, RewardSet};
use common::time::ServerTime;
use database::db::game::{battle, dungeons};
use flate2::{Compression, read::GzEncoder};
use prost::Message;
use serde::{Deserialize, Serialize};
use sonettobuf::{
    Act229HeroNo, BeginRoundReply, BeginRoundRequest, CardInfo, CardInfoPush, EnterQteRoundReply,
    FightEntityInfo, FightReason, FightRoundOperRecord, FightWavePush, ReconnectFightReply,
    RedealCardInfoPush, ResetRoundReply, StartDungeonReply, StartDungeonRequest,
    UseClothSkillOperRecord, UseClothSkillReply, UseClothSkillRequest, UseQteSkillReply,
    UseQteSkillRequest, fight_reason,
};
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::io::Read;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PendingBattlelessDungeon {
    pub chapter_id: i32,
    pub episode_id: i32,
    pub multiplier: i32,
}

#[derive(Clone, Debug, Default)]
pub struct BattleState {
    active: Option<ActiveBattle>,
    pending_record: Option<PendingDungeonRecord>,
    pending_battleless: Option<PendingBattlelessDungeon>,
}

impl BattleState {
    pub fn has_active(&self) -> bool {
        self.active.is_some()
    }

    pub fn saved_start_matches(&self, request: &StartDungeonRequest) -> Option<bool> {
        self.active
            .as_ref()
            .map(|active| crate::dungeon::matches_saved_dungeon_start(active, request))
    }

    pub fn active_snapshot(&self) -> Option<ActiveBattle> {
        self.active.clone()
    }

    pub fn auto_round_planner(&self) -> Result<::battle::AutoRoundPlanner, AppError> {
        let active = self.active.as_ref().ok_or(AppError::InvalidRequest)?;
        Ok(active.runtime.auto_round_planner())
    }

    pub fn restore_active(&mut self, active: ActiveBattle) {
        self.pending_battleless = None;
        self.active = Some(active);
    }

    pub async fn commit_active(
        &mut self,
        pool: &SqlitePool,
        player_id: i64,
        active: ActiveBattle,
    ) -> Result<(), AppError> {
        let fight_id = active.fight_id.ok_or(AppError::InvalidRequest)?;
        let checkpoint = active.checkpoint_json()?;
        battle::update_fight_checkpoint(pool, player_id, fight_id, &checkpoint).await?;
        self.active = Some(active);
        Ok(())
    }

    pub fn start_active(&mut self, active: ActiveBattle) {
        self.pending_record = None;
        self.pending_battleless = None;
        self.active = Some(active);
    }

    pub fn start_battleless(&mut self, pending: PendingBattlelessDungeon) {
        self.pending_record = None;
        self.pending_battleless = Some(pending);
    }

    pub fn take_battleless(&mut self) -> Option<PendingBattlelessDungeon> {
        self.pending_battleless.take()
    }

    pub fn clear_active(&mut self) {
        self.active = None;
    }

    pub fn complete_active(&mut self, pending_record: Option<PendingDungeonRecord>) {
        self.pending_record = pending_record;
        self.active = None;
    }

    pub fn take_pending_record(&mut self) -> Option<PendingDungeonRecord> {
        self.pending_record.take()
    }

    pub async fn ensure_can_start(
        &self,
        pool: &SqlitePool,
        player_id: i64,
    ) -> Result<(), AppError> {
        if self.active.is_some() || battle::load_active_fight(pool, player_id).await?.is_some() {
            return Err(AppError::InvalidRequest);
        }
        Ok(())
    }

    pub fn entity_info(&self, uid: i64) -> Result<FightEntityInfo, AppError> {
        self.active
            .as_ref()
            .and_then(|active| active.runtime.entity_info(uid))
            .ok_or(AppError::InvalidRequest)
    }

    pub fn card_deck(&self, team_type: i32) -> Result<Vec<CardInfo>, AppError> {
        self.active
            .as_ref()
            .and_then(|active| active.runtime.card_deck(team_type))
            .map(<[_]>::to_vec)
            .ok_or(AppError::InvalidRequest)
    }

    pub fn reset_round(&self) -> Result<ResetRoundReply, AppError> {
        self.active
            .as_ref()
            .map(|_| ResetRoundReply::default())
            .ok_or(AppError::InvalidRequest)
    }

    pub fn start_payload(&self) -> Result<(StartDungeonReply, CardInfoPush), AppError> {
        self.active
            .as_ref()
            .map(|active| (active.start_reply(), active.card_info_push()))
            .ok_or(AppError::InvalidRequest)
    }

    pub fn reconnect_reply(&self) -> ReconnectFightReply {
        self.active
            .as_ref()
            .map(ActiveBattle::reconnect_reply)
            .unwrap_or_default()
    }

    pub fn reconnect_card_info_push(&self) -> Option<CardInfoPush> {
        self.active
            .as_ref()
            .map(ActiveBattle::reconnect_card_info_push)
    }

    pub fn replay_episode_id(&self) -> Result<i32, AppError> {
        self.active
            .as_ref()
            .filter(|active| active.is_replay.unwrap_or(false))
            .map(|active| active.episode_id)
            .ok_or(AppError::InvalidRequest)
    }
}

#[derive(Debug, Clone)]
pub struct PendingDungeonRecord {
    pub episode_id: i32,
    pub round: i32,
    pub record: database::db::game::dungeons::PreparedDungeonRecord,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub(crate) enum PendingQteOper {
    Enter,
    UseSkill { from_id: i64, to_id: i64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CommittedRound {
    request: BeginRoundRequest,
    cloth_skill_opers: Vec<UseClothSkillRequest>,
    #[serde(default)]
    qte_opers: Vec<PendingQteOper>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BattleCheckpoint {
    chapter_id: i32,
    start_request: StartDungeonRequest,
    seed: u64,
    tower_context: Option<crate::logic::battle_setup::tower::BattleContext>,
    act229_context: Option<Act229BattleContext>,
    #[serde(default)]
    weekwalk_context: Option<logic::weekwalk::WeekwalkBattleContext>,
    #[serde(default)]
    weekwalk_v2_context: Option<logic::exploration::WeekwalkV2BattleContext>,
    #[serde(default)]
    rounds: Vec<CommittedRound>,
    #[serde(default)]
    pending_cloth_skill_opers: Vec<UseClothSkillRequest>,
    #[serde(default)]
    pending_qte_opers: Vec<PendingQteOper>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Act229BattleContext {
    pub activity_id: i32,
    pub stage_id: i32,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
/// Session and persistence wrapper around the authoritative battle simulation.
/// Gameplay semantics stay in `battle`; this type supplies inputs and records server metadata.
pub struct ActiveBattle {
    pub tower_type: Option<i32>,
    pub tower_id: Option<i32>,
    pub layer_id: Option<i32>,
    pub episode_id: i32,
    pub chapter_id: i32,
    pub difficulty: Option<i32>,
    pub talent_plan_id: Option<i32>,
    pub team_level: Option<i32>,
    pub assist_boss_level: Option<i32>,
    pub battle_id: i32,
    pub runtime: ::battle::Battle,
    pub fight_group: Option<sonettobuf::FightGroup>,
    pub fight_id: Option<i64>,
    pub is_replay: Option<bool>,
    pub replay_episode_id: Option<i32>,
    pub multiplication: Option<i32>,
    pub params: Option<String>,
    pub ai_deck: Vec<sonettobuf::CardInfo>,
    pub(crate) seed: u64,
    pub(crate) start_request: Option<StartDungeonRequest>,
    pub(crate) tower_context: Option<crate::logic::battle_setup::tower::BattleContext>,
    pub(crate) act229_context: Option<Act229BattleContext>,
    pub(crate) weekwalk_context: Option<logic::weekwalk::WeekwalkBattleContext>,
    pub(crate) weekwalk_v2_context: Option<logic::exploration::WeekwalkV2BattleContext>,
    pub(crate) rounds: Vec<CommittedRound>,
    pub(crate) pending_cloth_skill_opers: Vec<UseClothSkillRequest>,
    pub(crate) pending_qte_opers: Vec<PendingQteOper>,
}

#[cfg(test)]
impl Default for ActiveBattle {
    fn default() -> Self {
        Self {
            tower_type: None,
            tower_id: None,
            layer_id: None,
            episode_id: 0,
            chapter_id: 0,
            difficulty: None,
            talent_plan_id: None,
            team_level: None,
            assist_boss_level: None,
            battle_id: 0,
            runtime: ::battle::tooling::into_battle(Default::default()),
            fight_group: None,
            fight_id: None,
            is_replay: None,
            replay_episode_id: None,
            multiplication: None,
            params: None,
            ai_deck: Vec::new(),
            seed: 0,
            start_request: None,
            tower_context: None,
            act229_context: None,
            weekwalk_context: None,
            weekwalk_v2_context: None,
            rounds: Vec::new(),
            pending_cloth_skill_opers: Vec::new(),
            pending_qte_opers: Vec::new(),
        }
    }
}

impl ActiveBattle {
    pub fn is_victory(&self) -> bool {
        self.runtime.outcome() == ::battle::BattleOutcome::Victory
    }

    pub fn current_round(&self) -> i32 {
        self.runtime.current_round()
    }

    pub fn star(&self) -> Result<i32, AppError> {
        crate::dungeon::battle_star(&self.runtime, self.battle_id)
    }

    pub fn use_cloth_skill(
        &mut self,
        request: UseClothSkillRequest,
    ) -> Result<(UseClothSkillReply, Option<RedealCardInfoPush>), AppError> {
        let mut next = self.clone();
        let reply = next
            .runtime
            .use_cloth_skill(request)
            .ok_or(AppError::InvalidRequest)?;
        next.pending_cloth_skill_opers.push(request);
        let redeal = next.runtime.take_redeal_card_push();
        *self = next;
        Ok((reply, redeal))
    }

    pub fn enter_qte_round(&mut self) -> Result<EnterQteRoundReply, AppError> {
        let mut next = self.clone();
        let round = next.runtime.enter_qte_round().map_err(AppError::Custom)?;
        next.pending_qte_opers.push(PendingQteOper::Enter);
        *self = next;
        Ok(EnterQteRoundReply { round: Some(round) })
    }

    pub fn use_qte_skill(
        &mut self,
        request: UseQteSkillRequest,
    ) -> Result<UseQteSkillReply, AppError> {
        let from_id = request.from_id.ok_or(AppError::InvalidRequest)?;
        let to_id = request.to_id.unwrap_or_default();
        let mut next = self.clone();
        let round = next
            .runtime
            .use_qte_skill(from_id, to_id)
            .map_err(AppError::Custom)?;
        next.pending_qte_opers
            .push(PendingQteOper::UseSkill { from_id, to_id });
        *self = next;
        Ok(UseQteSkillReply { round: Some(round) })
    }

    pub async fn prepare(
        pool: &SqlitePool,
        player_id: i64,
        episode_id: i32,
        battle_id: i32,
        request: StartDungeonRequest,
    ) -> Result<Self, AppError> {
        let use_record = request.use_record.unwrap_or(false);
        let fight_group = request
            .fight_group
            .as_ref()
            .ok_or(AppError::InvalidRequest)?;
        let built = crate::logic::battle_setup::dungeon::build_fight(
            pool,
            player_id,
            episode_id,
            battle_id,
            fight_group,
            ::battle::dungeon::FightOptions {
                is_balance: request.is_balance.unwrap_or(false),
                use_record,
            },
            request.params.as_deref(),
        )
        .await?;
        let seed = initial_battle_seed(pool, player_id, episode_id, use_record).await?;
        Self::prepare_from_built(request, built, None, None, Some(seed))
    }

    pub async fn prepare_weekwalk_v2(
        pool: &SqlitePool,
        player_id: i64,
        episode_id: i32,
        request: StartDungeonRequest,
        context: logic::exploration::WeekwalkV2BattleContext,
    ) -> Result<Self, AppError> {
        let use_record = request.use_record.unwrap_or(false);
        let fight_group = request
            .fight_group
            .as_ref()
            .ok_or(AppError::InvalidRequest)?;
        let mut built = crate::logic::battle_setup::dungeon::build_fight(
            pool,
            player_id,
            episode_id,
            context.battle_id,
            fight_group,
            ::battle::dungeon::FightOptions {
                is_balance: request.is_balance.unwrap_or(false),
                use_record,
            },
            request.params.as_deref(),
        )
        .await?;
        ::battle::dungeon::apply_weekwalk_v2(
            ::battle::catalog::BattleCatalog::new(config::configs::get()),
            &mut built,
            context.layer_id,
            context.fight_type,
            &context.default_rules,
            &context.choose_skill_rules,
        )?;
        let seed = initial_battle_seed(pool, player_id, episode_id, use_record).await?;
        let mut active = Self::prepare_from_built(request, built, None, None, Some(seed))?;
        active.weekwalk_v2_context = Some(context);
        Ok(active)
    }

    pub async fn from_built(
        pool: &SqlitePool,
        player_id: i64,
        request: StartDungeonRequest,
        built: ::battle::dungeon::BuiltFight,
        tower_context: Option<crate::logic::battle_setup::tower::BattleContext>,
    ) -> Result<Self, AppError> {
        let episode_id = request.episode_id.ok_or(AppError::InvalidRequest)?;
        let seed = initial_battle_seed(
            pool,
            player_id,
            episode_id,
            request.use_record.unwrap_or(false),
        )
        .await?;
        Self::persist_built(
            pool,
            player_id,
            request,
            built,
            tower_context,
            None,
            Some(seed),
        )
        .await
    }

    pub fn prepare_act229(
        request: StartDungeonRequest,
        mut built: ::battle::dungeon::BuiltFight,
        context: Act229BattleContext,
    ) -> Result<Self, AppError> {
        let select_skill_ids = parse_act229_choose_skill_ids(request.params.as_deref());
        ::battle::dungeon::apply_act229(
            ::battle::catalog::BattleCatalog::new(config::configs::get()),
            &mut built,
            &select_skill_ids,
        )?;
        Self::prepare_from_built(request, built, None, Some(context), None)
    }

    async fn persist_built(
        pool: &SqlitePool,
        player_id: i64,
        request: StartDungeonRequest,
        built: ::battle::dungeon::BuiltFight,
        tower_context: Option<crate::logic::battle_setup::tower::BattleContext>,
        act229_context: Option<Act229BattleContext>,
        seed: Option<u64>,
    ) -> Result<Self, AppError> {
        let mut active =
            Self::prepare_from_built(request, built, tower_context, act229_context, seed)?;
        let checkpoint = active.checkpoint_json()?;
        active.fight_id = Some(
            battle::create_fight_instance(
                pool,
                battle::NewFightInstance {
                    user_id: player_id,
                    episode_id: active.episode_id,
                    battle_id: active.battle_id,
                    multiplication: active.multiplication.unwrap_or(1).max(1),
                    entry_cost: "{}",
                    checkpoint: &checkpoint,
                    created_at: ServerTime::now_ms(),
                },
            )
            .await?,
        );
        Ok(active)
    }

    fn prepare_from_built(
        request: StartDungeonRequest,
        built: ::battle::dungeon::BuiltFight,
        tower_context: Option<crate::logic::battle_setup::tower::BattleContext>,
        act229_context: Option<Act229BattleContext>,
        seed: Option<u64>,
    ) -> Result<Self, AppError> {
        let episode_id = request.episode_id.ok_or(AppError::InvalidRequest)?;
        let battle_id = built
            .fight
            .battle_id
            .filter(|battle_id| *battle_id > 0)
            .ok_or(AppError::InvalidRequest)?;
        let seed = seed.unwrap_or_else(rand::random);
        Self::from_built_with_seed(
            episode_id,
            battle_id,
            request,
            built,
            tower_context,
            act229_context,
            seed,
        )
    }

    pub async fn activate(
        &mut self,
        pool: &SqlitePool,
        player_id: i64,
        costs: &RewardSet,
    ) -> Result<ConsumedRewards, AppError> {
        self.commit_activation(pool.begin().await?, player_id, costs)
            .await
    }

    pub(crate) async fn activate_dungeon(
        &mut self,
        pool: &SqlitePool,
        player_id: i64,
        episode: &config::episode::Episode,
    ) -> Result<(), AppError> {
        if self.fight_id.is_some() {
            return Err(AppError::InvalidRequest);
        }

        let mut tx = pool.begin().await?;
        let cost = crate::dungeon::entry::cost(
            &mut tx,
            player_id,
            episode,
            self.multiplication.unwrap_or(1).max(1),
        )
        .await?;
        reward::RewardManager::new(player_id)
            .check_affordable(&mut tx, &cost)
            .await?;
        let checkpoint = self.checkpoint_json()?;
        let fight_id = battle::create_fight_instance_in_transaction(
            &mut tx,
            battle::NewFightInstance {
                user_id: player_id,
                episode_id: self.episode_id,
                battle_id: self.battle_id,
                multiplication: self.multiplication.unwrap_or(1).max(1),
                entry_cost: "{}",
                checkpoint: &checkpoint,
                created_at: ServerTime::now_ms(),
            },
        )
        .await?;
        tx.commit().await?;
        self.fight_id = Some(fight_id);
        Ok(())
    }

    async fn commit_activation(
        &mut self,
        mut tx: Transaction<'_, Sqlite>,
        player_id: i64,
        costs: &RewardSet,
    ) -> Result<ConsumedRewards, AppError> {
        if self.fight_id.is_some() {
            return Err(AppError::InvalidRequest);
        }

        let checkpoint = self.checkpoint_json()?;
        let entry_cost = serde_json::to_string(costs)?;
        let consumed = reward::RewardManager::new(player_id)
            .consume(&mut tx, costs)
            .await?;
        let fight_id = battle::create_fight_instance_in_transaction(
            &mut tx,
            battle::NewFightInstance {
                user_id: player_id,
                episode_id: self.episode_id,
                battle_id: self.battle_id,
                multiplication: self.multiplication.unwrap_or(1).max(1),
                entry_cost: &entry_cost,
                checkpoint: &checkpoint,
                created_at: ServerTime::now_ms(),
            },
        )
        .await?;
        tx.commit().await?;
        self.fight_id = Some(fight_id);
        Ok(consumed)
    }

    fn from_built_with_seed(
        episode_id: i32,
        battle_id: i32,
        request: StartDungeonRequest,
        built: ::battle::dungeon::BuiltFight,
        tower_context: Option<crate::logic::battle_setup::tower::BattleContext>,
        act229_context: Option<Act229BattleContext>,
        seed: u64,
    ) -> Result<Self, AppError> {
        let chapter_id = request.chapter_id.unwrap_or_else(|| {
            config::configs::get()
                .episode
                .get(episode_id)
                .map(|episode| episode.chapter_id)
                .unwrap_or_default()
        });
        let use_record = request.use_record.unwrap_or(false);
        let fight_group = request
            .fight_group
            .clone()
            .ok_or(AppError::InvalidRequest)?;
        let attacker = built.fight.attacker.as_ref();
        let team_level = attacker.and_then(average_team_level);
        let assist_boss_level = attacker
            .and_then(|team| team.assist_boss.as_ref())
            .and_then(|boss| boss.level);
        let runtime = ::battle::Battle::start(
            ::battle::catalog::BattleCatalog::new(config::configs::get()),
            built,
            seed,
        )
        .map_err(AppError::Custom)?;

        Ok(Self {
            tower_type: tower_context.map(|context| context.tower_type),
            tower_id: tower_context.map(|context| context.tower_id),
            layer_id: tower_context.map(|context| context.layer_id),
            difficulty: tower_context.map(|context| context.difficulty),
            talent_plan_id: tower_context.map(|context| context.talent_plan_id),
            episode_id,
            chapter_id,
            battle_id,
            runtime,
            fight_group: Some(fight_group),
            fight_id: None,
            is_replay: Some(use_record),
            replay_episode_id: None,
            multiplication: request.multiplication,
            params: request.params.clone(),
            ai_deck: Vec::new(),
            team_level,
            assist_boss_level,
            seed,
            start_request: Some(request),
            tower_context,
            act229_context,
            weekwalk_context: None,
            weekwalk_v2_context: None,
            rounds: Vec::new(),
            pending_cloth_skill_opers: Vec::new(),
            pending_qte_opers: Vec::new(),
        })
    }

    pub async fn restore(
        pool: &SqlitePool,
        player_id: i64,
        record: database::db::game::battle::ActiveFightRecord,
    ) -> Result<Self, AppError> {
        let checkpoint: BattleCheckpoint = serde_json::from_str(&record.checkpoint)
            .map_err(|error| AppError::InvalidBattleCheckpoint(error.to_string()))?;
        let episode_id = checkpoint.start_request.episode_id.ok_or_else(|| {
            AppError::InvalidBattleCheckpoint("start request has no episode".into())
        })?;
        if episode_id != record.episode_id {
            return Err(AppError::InvalidBattleCheckpoint(
                "checkpoint episode does not match fight instance".into(),
            ));
        }
        let fight_group = checkpoint
            .start_request
            .fight_group
            .as_ref()
            .ok_or_else(|| {
                AppError::InvalidBattleCheckpoint("start request has no fight group".into())
            })?;
        let use_record = checkpoint.start_request.use_record.unwrap_or(false);
        let mut built = if let Some(context) = checkpoint.tower_context {
            crate::logic::battle_setup::tower::build_fight(
                pool,
                player_id,
                episode_id,
                record.battle_id,
                fight_group,
                ::battle::dungeon::FightOptions {
                    is_balance: checkpoint.start_request.is_balance.unwrap_or(false),
                    use_record,
                },
                context,
            )
            .await?
        } else {
            crate::logic::battle_setup::dungeon::build_fight(
                pool,
                player_id,
                episode_id,
                record.battle_id,
                fight_group,
                ::battle::dungeon::FightOptions {
                    is_balance: checkpoint.start_request.is_balance.unwrap_or(false),
                    use_record,
                },
                checkpoint.start_request.params.as_deref(),
            )
            .await?
        };
        if let Some(ref context) = checkpoint.weekwalk_v2_context {
            ::battle::dungeon::apply_weekwalk_v2(
                ::battle::catalog::BattleCatalog::new(config::configs::get()),
                &mut built,
                context.layer_id,
                context.fight_type,
                &context.default_rules,
                &context.choose_skill_rules,
            )?;
        }
        if checkpoint.act229_context.is_some() {
            let select_skill_ids =
                parse_act229_choose_skill_ids(checkpoint.start_request.params.as_deref());
            ::battle::dungeon::apply_act229(
                ::battle::catalog::BattleCatalog::new(config::configs::get()),
                &mut built,
                &select_skill_ids,
            )?;
        }
        let mut active = Self::from_built_with_seed(
            episode_id,
            record.battle_id,
            checkpoint.start_request,
            built,
            checkpoint.tower_context,
            checkpoint.act229_context,
            checkpoint.seed,
        )?;
        active.fight_id = Some(record.id);
        active.weekwalk_context = checkpoint.weekwalk_context;
        active.weekwalk_v2_context = checkpoint.weekwalk_v2_context;
        active.replay_committed_progress(
            &checkpoint.rounds,
            &checkpoint.pending_cloth_skill_opers,
            &checkpoint.pending_qte_opers,
        )?;
        Ok(active)
    }

    pub fn checkpoint_json(&self) -> Result<String, AppError> {
        Ok(serde_json::to_string(&BattleCheckpoint {
            chapter_id: self.chapter_id,
            start_request: self.start_request.clone().ok_or(AppError::InvalidRequest)?,
            seed: self.seed,
            tower_context: self.tower_context,
            act229_context: self.act229_context,
            weekwalk_context: self.weekwalk_context,
            weekwalk_v2_context: self.weekwalk_v2_context.clone(),
            rounds: self.rounds.clone(),
            pending_cloth_skill_opers: self.pending_cloth_skill_opers.clone(),
            pending_qte_opers: self.pending_qte_opers.clone(),
        })?)
    }

    pub fn reconnect_reply(&self) -> ReconnectFightReply {
        let (mut fight, last_round) = self.runtime.reconnect_state();
        fight.is_record = self.is_replay;
        let data = self
            .act229_context
            .map(|context| {
                serde_json::json!({
                    "episodeId": self.episode_id,
                    "stageId": context.stage_id,
                })
                .to_string()
            })
            .or_else(|| self.params.clone());
        ReconnectFightReply {
            fight: Some(fight),
            last_round,
            fight_reason: Some(FightReason {
                r#type: Some(if self.is_replay.unwrap_or(false) {
                    fight_reason::FightType::DungeonRecord as i32
                } else {
                    fight_reason::FightType::Dungeon as i32
                }),
                content: Some(self.episode_id.to_string()),
                battle_id: Some(self.battle_id),
                multiplication: self.multiplication,
                data,
            }),
            fight_group: self.fight_group.clone(),
        }
    }

    pub fn attacker_hero_ids(&self) -> Vec<i32> {
        let mut hero_ids = Vec::new();
        if let Some(group) = self.fight_group.as_ref() {
            for uid in group.hero_list.iter().chain(&group.sub_hero_list) {
                if let Some(hero_id) = self
                    .runtime
                    .entity_info(*uid)
                    .and_then(|entity| entity.model_id)
                    .filter(|&id| id > 0)
                    && !hero_ids.contains(&hero_id)
                {
                    hero_ids.push(hero_id);
                }
            }
            if !hero_ids.is_empty() {
                return hero_ids;
            }
        }
        let (fight, _) = self.runtime.reconnect_state();
        if let Some(team) = fight.attacker {
            for entity in team.entitys.into_iter().chain(team.sub_entitys) {
                if let Some(hero_id) = entity.model_id.filter(|&id| id > 0)
                    && !hero_ids.contains(&hero_id)
                {
                    hero_ids.push(hero_id);
                }
            }
        }
        hero_ids
    }

    pub fn finished_fight_task_ids(&self) -> Vec<i32> {
        let (fight, _) = self.runtime.reconnect_state();
        fight
            .fight_task_box
            .map(|task_box| {
                task_box
                    .tasks
                    .into_iter()
                    .filter(|task| {
                        task.status == Some(3)
                            || (!task.values.is_empty()
                                && task.values.iter().all(|value| value.finished == Some(true)))
                    })
                    .filter_map(|task| task.task_id)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn weekwalk_v2_hero_stats(
        &self,
    ) -> Vec<database::db::game::weekwalk_v2::WeekwalkV2HeroBattleStat> {
        let mut stats: Vec<database::db::game::weekwalk_v2::WeekwalkV2HeroBattleStat> = Vec::new();
        for entry in self.runtime.attack_statistics() {
            let Some(uid) = entry.hero_uid.filter(|&uid| uid > 0) else {
                continue;
            };
            let Some(hero_id) = self
                .runtime
                .entity_info(uid)
                .and_then(|entity| entity.model_id)
                .filter(|&id| id > 0)
            else {
                continue;
            };
            let harm = entry.harm.unwrap_or_default().max(0);
            let hurt = entry.hurt.unwrap_or_default().max(0);
            let heal = entry.heal.unwrap_or_default().max(0);
            if let Some(existing) = stats.iter_mut().find(|item| item.hero_id == hero_id) {
                existing.harm += harm;
                existing.single_high_harm = existing.single_high_harm.max(harm);
                existing.hurt += hurt;
                existing.heal += heal;
            } else {
                stats.push(database::db::game::weekwalk_v2::WeekwalkV2HeroBattleStat {
                    hero_id,
                    harm,
                    single_high_harm: harm,
                    hurt,
                    heal,
                    healed: 0,
                });
            }
        }
        if stats.is_empty() {
            for hero_id in self.attacker_hero_ids() {
                stats.push(database::db::game::weekwalk_v2::WeekwalkV2HeroBattleStat {
                    hero_id,
                    ..Default::default()
                });
            }
        }
        stats
    }

    pub fn act229_heroes(&self) -> Vec<Act229HeroNo> {
        let Some(group) = self.fight_group.as_ref() else {
            return Vec::new();
        };
        group
            .hero_list
            .iter()
            .filter_map(|uid| {
                let hero_id = self.runtime.entity_info(*uid)?.model_id;
                let equip_uids = group
                    .equips
                    .iter()
                    .find(|equip| equip.hero_uid == Some(*uid))
                    .map(|equip| equip.equip_uid.clone())
                    .unwrap_or_default();
                Some(Act229HeroNo {
                    hero_id,
                    equip_uids,
                    skin_id: None,
                })
            })
            .collect()
    }

    pub fn oper_records(&self) -> Vec<FightRoundOperRecord> {
        self.rounds
            .iter()
            .map(|round| FightRoundOperRecord {
                cloth_skill_opers: round
                    .cloth_skill_opers
                    .iter()
                    .map(cloth_skill_oper_record)
                    .collect(),
                opers: round.request.opers.clone(),
                qte_skill_opers: Vec::new(),
            })
            .collect()
    }

    pub fn start_reply(&self) -> StartDungeonReply {
        let mut reply = ::battle::dungeon::start_reply(&self.runtime);
        if let Some(fight) = reply.fight.as_mut() {
            fight.is_record = self.is_replay;
        }
        reply
    }

    pub fn card_info_push(&self) -> CardInfoPush {
        self.runtime.card_info_push()
    }

    pub fn reconnect_card_info_push(&self) -> CardInfoPush {
        self.runtime.reconnect_card_info_push()
    }

    pub fn begin_round(&mut self, request: BeginRoundRequest) -> Result<BeginRoundReply, AppError> {
        let (next, reply, _) = self.clone().advance_round_candidate(request)?;
        *self = next;
        Ok(reply)
    }

    pub fn advance_round_candidate(
        mut self,
        request: BeginRoundRequest,
    ) -> Result<(Self, BeginRoundReply, Option<FightWavePush>), AppError> {
        let prev_wave = self.runtime.current_wave();
        let reply = ::battle::dungeon::begin_round_candidate(&mut self.runtime, request.clone())
            .map_err(AppError::Custom)?;
        let wave_push = (self.runtime.current_wave() > prev_wave).then(|| {
            let (mut fight, _) = self.runtime.reconnect_state();
            fight.is_record = self.is_replay;
            FightWavePush { fight: Some(fight) }
        });
        self.record_round(request);
        let reply = compress_round_steps(reply)?;
        Ok((self, reply, wave_push))
    }

    fn record_round(&mut self, request: BeginRoundRequest) {
        self.rounds.push(CommittedRound {
            request,
            cloth_skill_opers: std::mem::take(&mut self.pending_cloth_skill_opers),
            qte_opers: std::mem::take(&mut self.pending_qte_opers),
        });
    }

    fn replay_committed_progress(
        &mut self,
        rounds: &[CommittedRound],
        pending_cloth_skill_opers: &[UseClothSkillRequest],
        pending_qte_opers: &[PendingQteOper],
    ) -> Result<(), AppError> {
        let replay_cloth = |active: &mut Self, request: &UseClothSkillRequest| {
            active
                .use_cloth_skill(*request)
                .map(|_| ())
                .map_err(|error| {
                    AppError::InvalidBattleCheckpoint(format!(
                        "committed cloth-skill replay failed: {error}"
                    ))
                })
        };
        let replay_qte = |active: &mut Self, oper: &PendingQteOper| {
            let result = match *oper {
                PendingQteOper::Enter => active.enter_qte_round().map(|_| ()),
                PendingQteOper::UseSkill { from_id, to_id } => active
                    .use_qte_skill(UseQteSkillRequest {
                        from_id: Some(from_id),
                        to_id: Some(to_id),
                    })
                    .map(|_| ()),
            };
            result.map_err(|error| {
                AppError::InvalidBattleCheckpoint(format!("committed qte replay failed: {error}"))
            })
        };
        for round in rounds {
            for request in &round.cloth_skill_opers {
                replay_cloth(self, request)?;
            }
            for oper in &round.qte_opers {
                replay_qte(self, oper)?;
            }
            self.begin_round(round.request.clone()).map_err(|error| {
                AppError::InvalidBattleCheckpoint(format!(
                    "committed begin-round replay failed: {error}"
                ))
            })?;
        }
        for request in pending_cloth_skill_opers {
            replay_cloth(self, request)?;
        }
        for oper in pending_qte_opers {
            replay_qte(self, oper)?;
        }
        Ok(())
    }
}

fn cloth_skill_oper_record(request: &UseClothSkillRequest) -> UseClothSkillOperRecord {
    UseClothSkillOperRecord {
        skill_id: request.skill_id,
        from_id: request.from_id,
        to_id: request.to_id,
        r#type: request.r#type,
    }
}

async fn initial_battle_seed(
    pool: &SqlitePool,
    player_id: i64,
    episode_id: i32,
    use_record: bool,
) -> Result<u64, AppError> {
    if use_record {
        return dungeons::load_dungeon_record_seed(pool, player_id, episode_id)
            .await?
            .ok_or(AppError::InvalidRequest);
    }
    Ok(rand::random())
}

fn average_team_level(team: &sonettobuf::FightTeam) -> Option<i32> {
    let (sum, count) = team
        .entitys
        .iter()
        .filter_map(|entity| entity.level)
        .fold((0, 0), |(sum, count), level| (sum + level, count + 1));
    (count > 0).then(|| sum / count)
}

/// Applies client transport framing after the battle reply is complete.
/// Framing may encode and compress steps but never filter, reorder, or synthesize them.
fn compress_round_steps(mut reply: BeginRoundReply) -> Result<BeginRoundReply, AppError> {
    let Some(round) = reply.round.as_mut() else {
        return Ok(reply);
    };
    let step_count = i32::try_from(round.fight_step.len())
        .map_err(|_| AppError::Custom("fight step count exceeds i32".to_owned()))?;
    let mut framed = Vec::new();
    framed.extend_from_slice(&step_count.to_be_bytes());
    for step in &round.fight_step {
        let bytes = step.encode_to_vec();
        let len = i32::try_from(bytes.len())
            .map_err(|_| AppError::Custom("encoded fight step exceeds i32".to_owned()))?;
        framed.extend_from_slice(&len.to_be_bytes());
        framed.extend_from_slice(&bytes);
    }

    let mut encoder = GzEncoder::new(framed.as_slice(), Compression::default());
    let mut compressed = Vec::new();
    encoder.read_to_end(&mut compressed)?;
    round.total_step = Some(step_count);
    round.fight_step_bytes = Some(compressed);
    round.fight_step.clear();
    Ok(reply)
}

fn parse_act229_choose_skill_ids(params: Option<&str>) -> Vec<i32> {
    #[derive(serde::Deserialize)]
    struct Act229Params {
        #[serde(rename = "chooseSkillIds", default)]
        choose_skill_ids: Vec<i32>,
    }
    params
        .and_then(|raw| serde_json::from_str::<Act229Params>(raw).ok())
        .map(|parsed| parsed.choose_skill_ids)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
