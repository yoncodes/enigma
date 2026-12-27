use crate::{
    error::AppError,
    reward::{self, AppliedRewards, RewardManager, RewardSet},
};
use database::{
    db::game::{dungeons, open_infos, stories},
    models::game::dungeons::UserDungeon,
};
use sonettobuf::{
    GetMapElementRecordReply, GetPointRewardReply, MapElementRecordInfo, MapElementReply, OpenInfo,
};
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const SHARED_REWARD_POINT_CHAPTER_ID: i32 = 0;
const PERMANENT_RETRO_TYPE: i32 = 2;
const MAX_MAP_ELEMENT_RECORD_BYTES: usize = 64 * 1024;
const MAX_MAP_ELEMENT_DIALOGS: usize = 1024;

#[derive(Default)]
pub struct DungeonUnlock {
    pub changed: bool,
    pub episodes: Vec<EpisodeCompletion>,
    pub trails: TrailCompletion,
}

#[derive(Default)]
pub struct TrailCompletion {
    pub finished_element_ids: Vec<i32>,
    pub reward_points: BTreeMap<i32, i32>,
    pub rewards: AppliedRewards,
    pub material_changes: BTreeMap<i32, Vec<(u32, u32, i32)>>,
}

#[derive(Clone, Copy, Debug)]
pub struct DungeonManager {
    player_id: i64,
}

impl DungeonManager {
    pub fn new(player_id: i64) -> Self {
        Self { player_id }
    }

    pub async fn unlock_stage(
        self,
        db: &SqlitePool,
        episode_id: i32,
    ) -> Result<DungeonUnlock, AppError> {
        let tables = config::configs::get();
        let targets = tables
            .episode_family_ids(episode_id)
            .ok_or(AppError::InvalidRequest)?;
        self.unlock(db, targets).await
    }

    pub async fn unlock_chapter(
        self,
        db: &SqlitePool,
        chapter_id: i32,
    ) -> Result<DungeonUnlock, AppError> {
        let tables = config::configs::get();
        let chapter_ids = tables
            .chapter_family_ids(chapter_id)
            .ok_or(AppError::InvalidRequest)?;
        let missing_heroes = chapter_missing_reward_heroes(chapter_id);
        if !missing_heroes.is_empty() {
            return Err(AppError::Custom(format!(
                "chapter {chapter_id} rewards unavailable heroes {missing_heroes:?}"
            )));
        }
        let targets = tables
            .episode
            .iter()
            .filter(|episode| chapter_ids.contains(&episode.chapter_id))
            .map(|episode| episode.id)
            .collect::<Vec<_>>();
        if targets.is_empty() {
            return Err(AppError::InvalidRequest);
        }
        self.unlock(db, targets).await
    }

    pub async fn claim_point_rewards(
        self,
        db: &SqlitePool,
        reward_ids: Vec<i32>,
    ) -> Result<PointRewardClaim, AppError> {
        if reward_ids.is_empty() {
            return Ok(PointRewardClaim::default());
        }
        let mut unique = HashSet::with_capacity(reward_ids.len());
        if reward_ids
            .iter()
            .any(|reward_id| *reward_id <= 0 || !unique.insert(*reward_id))
        {
            return Err(AppError::InvalidRequest);
        }

        let tables = config::configs::get();
        let mut tx = db.begin().await?;
        let points = dungeons::reward_point_in_transaction(
            &mut tx,
            self.player_id,
            SHARED_REWARD_POINT_CHAPTER_ID,
        )
        .await?;
        let mut reward_set = RewardSet::default();
        for reward_id in &reward_ids {
            let row = tables
                .chapter_point_reward
                .get(*reward_id)
                .filter(|row| row.reward_point_num > 0 && row.reward_point_num <= points)
                .ok_or(AppError::InvalidRequest)?;
            if !dungeons::claim_point_reward_in_transaction(
                &mut tx,
                self.player_id,
                SHARED_REWARD_POINT_CHAPTER_ID,
                *reward_id,
            )
            .await?
            {
                return Err(AppError::InvalidRequest);
            }
            reward_set.extend(reward::parse(&row.reward));
        }

        let material_changes = reward_set.material_changes();
        let rewards = RewardManager::new(self.player_id)
            .apply_in_transaction(&mut tx, db, reward_set)
            .await?;
        tx.commit().await?;
        Ok(PointRewardClaim {
            reply: GetPointRewardReply { id: reward_ids },
            rewards,
            material_changes,
        })
    }

    pub async fn complete_map_element(
        self,
        db: &SqlitePool,
        element_id: i32,
        dialog_ids: Vec<i32>,
        record: String,
    ) -> Result<MapElementCompletion, AppError> {
        if element_id <= 0
            || dialog_ids.len() > MAX_MAP_ELEMENT_DIALOGS
            || record.len() > MAX_MAP_ELEMENT_RECORD_BYTES
        {
            return Err(AppError::InvalidRequest);
        }
        let tables = config::configs::get();
        let element = tables
            .chapter_map_element
            .get(element_id)
            .ok_or(AppError::InvalidRequest)?;
        let reward_set = reward::parse(map_element_reward(tables, element)?);
        let material_changes = reward_set.material_changes();
        let mut tx = db.begin().await?;
        if !dungeons::complete_map_element_in_transaction(
            &mut tx,
            self.player_id,
            element_id,
            &record,
        )
        .await?
        {
            return Err(AppError::InvalidRequest);
        }
        let reward_point = if element.reward_point > 0 {
            Some((
                SHARED_REWARD_POINT_CHAPTER_ID,
                dungeons::add_reward_points_in_transaction(
                    &mut tx,
                    self.player_id,
                    SHARED_REWARD_POINT_CHAPTER_ID,
                    element.reward_point,
                )
                .await?,
            ))
        } else {
            None
        };
        let rewards = RewardManager::new(self.player_id)
            .apply_in_transaction(&mut tx, db, reward_set)
            .await?;
        tx.commit().await?;

        Ok(MapElementCompletion {
            reply: MapElementReply {
                element_id: Some(element_id),
                dialog_ids,
                record: Some(record),
            },
            rewards,
            material_changes,
            reward_point,
        })
    }

    pub async fn map_element_records(
        self,
        db: &SqlitePool,
        element_ids: Vec<i32>,
    ) -> Result<GetMapElementRecordReply, AppError> {
        let mut unique = HashSet::with_capacity(element_ids.len());
        if element_ids.len() > MAX_MAP_ELEMENT_DIALOGS
            || element_ids.iter().any(|id| *id <= 0 || !unique.insert(*id))
        {
            return Err(AppError::InvalidRequest);
        }
        Ok(GetMapElementRecordReply {
            record_infos: dungeons::get_map_element_records(db, self.player_id, &element_ids)
                .await?
                .into_iter()
                .map(|(element_id, record)| MapElementRecordInfo {
                    element_id: Some(element_id),
                    record: Some(record),
                })
                .collect(),
        })
    }

    async fn unlock(
        self,
        db: &SqlitePool,
        targets: impl IntoIterator<Item = i32>,
    ) -> Result<DungeonUnlock, AppError> {
        let targets = targets.into_iter().collect::<Vec<_>>();
        let prerequisites = dungeons::prerequisite_episode_ids(targets.iter().copied())?;
        let mut episodes = config::configs::get()
            .tutorial_episodes()
            .map(|episode| episode.id)
            .chain(prerequisites)
            .collect::<Vec<_>>();
        let mut included = episodes.iter().copied().collect::<HashSet<_>>();
        episodes.extend(
            targets
                .into_iter()
                .filter(|episode_id| included.insert(*episode_id)),
        );
        self.complete(db, episodes).await
    }

    async fn complete(
        self,
        db: &SqlitePool,
        episodes: Vec<i32>,
    ) -> Result<DungeonUnlock, AppError> {
        let mut tx = db.begin().await?;
        let mut completed = Vec::new();
        let mut finished_element_ids = Vec::new();
        let mut reward_points = BTreeMap::new();
        let mut trail_reward_set = RewardSet::default();
        let mut trail_material_changes = BTreeMap::new();
        for episode_id in episodes {
            complete_episode_trails_in_transaction(
                &mut tx,
                self.player_id,
                episode_id,
                &mut finished_element_ids,
                &mut reward_points,
                &mut trail_reward_set,
                &mut trail_material_changes,
            )
            .await?;
            let completion = complete_episode_in_transaction(
                &mut tx,
                self.player_id,
                episode_id,
                &mut reward_points,
            )
            .await?;
            if completion.changed {
                completed.push(completion);
            }
        }
        let rewards = RewardManager::new(self.player_id)
            .apply_in_transaction(&mut tx, db, trail_reward_set)
            .await?;
        tx.commit().await?;
        Ok(DungeonUnlock {
            changed: !completed.is_empty() || !finished_element_ids.is_empty(),
            episodes: completed,
            trails: TrailCompletion {
                finished_element_ids,
                reward_points,
                rewards,
                material_changes: trail_material_changes,
            },
        })
    }
}

pub fn chapter_missing_reward_heroes(chapter_id: i32) -> Vec<i32> {
    let tables = config::configs::get();
    let Some(chapter_ids) = tables.chapter_family_ids(chapter_id) else {
        return Vec::new();
    };
    let mut missing = BTreeSet::new();
    for episode in tables
        .episode
        .iter()
        .filter(|episode| chapter_ids.contains(&episode.chapter_id))
    {
        let rewards =
            completion_rewards(episode, true, 0, configured_clear_star(episode), 1).rewards;
        missing.extend(
            rewards
                .heroes
                .into_iter()
                .map(|(hero_id, _)| hero_id)
                .filter(|hero_id| tables.character.get(*hero_id).is_none()),
        );
        for element_id in episode
            .element_list
            .split('#')
            .filter_map(|id| id.parse::<i32>().ok())
        {
            let Some(element) = tables.chapter_map_element.get(element_id) else {
                continue;
            };
            missing.extend(
                reward::parse(&element.reward)
                    .heroes
                    .into_iter()
                    .map(|(hero_id, _)| hero_id)
                    .filter(|hero_id| tables.character.get(*hero_id).is_none()),
            );
        }
    }
    missing.into_iter().collect()
}

#[derive(Default)]
pub struct PointRewardClaim {
    pub reply: GetPointRewardReply,
    pub rewards: AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub struct MapElementCompletion {
    pub reply: MapElementReply,
    pub rewards: AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
    pub reward_point: Option<(i32, i32)>,
}

fn map_element_reward<'a>(
    tables: &'a config::GameDB,
    element: &'a config::chapter_map_element::ChapterMapElement,
) -> Result<&'a str, AppError> {
    let chapter = tables
        .chapter_map
        .get(element.map_id)
        .and_then(|map| tables.chapter.get(map.chapter_id))
        .ok_or(AppError::InvalidRequest)?;
    if chapter.act_id != 0
        && tables
            .activity
            .get(chapter.act_id)
            .is_some_and(|activity| activity.is_retro_acitivity == PERMANENT_RETRO_TYPE)
        && !element.permanent_reward.is_empty()
    {
        return Ok(&element.permanent_reward);
    }
    Ok(&element.reward)
}

async fn complete_episode_trails_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
    episode_id: i32,
    finished_element_ids: &mut Vec<i32>,
    reward_points: &mut BTreeMap<i32, i32>,
    rewards: &mut RewardSet,
    material_changes: &mut BTreeMap<i32, Vec<(u32, u32, i32)>>,
) -> Result<(), AppError> {
    let tables = config::configs::get();
    let episode = tables
        .episode
        .get(episode_id)
        .ok_or(AppError::InvalidRequest)?;
    for element_id in episode
        .element_list
        .split('#')
        .filter_map(|id| id.parse::<i32>().ok())
    {
        if !dungeons::finish_element_in_transaction(tx, player_id, element_id).await? {
            continue;
        }
        let element = tables
            .chapter_map_element
            .get(element_id)
            .ok_or(AppError::InvalidRequest)?;
        let chapter_id = tables
            .chapter_map
            .get(element.map_id)
            .ok_or(AppError::InvalidRequest)?
            .chapter_id;
        finished_element_ids.push(element_id);
        let element_rewards = reward::parse(&element.reward);
        material_changes
            .entry(chapter_id)
            .or_default()
            .extend(element_rewards.material_changes());
        rewards.extend(element_rewards);
        if element.reward_point > 0 {
            // DungeonMapModel stores every Trail point total in its chapter-0 bucket.
            reward_points.insert(
                SHARED_REWARD_POINT_CHAPTER_ID,
                dungeons::add_reward_points_in_transaction(
                    tx,
                    player_id,
                    SHARED_REWARD_POINT_CHAPTER_ID,
                    element.reward_point,
                )
                .await?,
            );
        }
    }
    Ok(())
}

pub struct EpisodeCompletion {
    pub chapter_id: i32,
    pub changed: bool,
    pub dungeon: Option<UserDungeon>,
    pub finished_story_ids: Vec<i32>,
    pub open_infos: Vec<OpenInfo>,
    pub rewards: AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub(crate) async fn complete_episode(
    db: &SqlitePool,
    player_id: i64,
    episode_id: i32,
) -> Result<EpisodeCompletion, AppError> {
    let mut tx = db.begin().await?;
    let mut reward_points = BTreeMap::new();
    let completion =
        complete_episode_in_transaction(&mut tx, player_id, episode_id, &mut reward_points).await?;
    tx.commit().await?;
    Ok(completion)
}

async fn complete_episode_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
    episode_id: i32,
    reward_points: &mut BTreeMap<i32, i32>,
) -> Result<EpisodeCompletion, AppError> {
    let episode = config::configs::get()
        .episode
        .get(episode_id)
        .ok_or(AppError::InvalidRequest)?;
    let star = configured_clear_star(episode);
    let previous_star = dungeons::episode_star_in_transaction(tx, player_id, episode_id).await?;
    let repair_star =
        dungeons::claim_reward_repair_in_transaction(tx, player_id, episode_id).await?;
    let mut rewards = AppliedRewards::default();
    let mut material_changes = Vec::new();
    let mut dungeon = None;
    let mut finished_story_ids = Vec::new();
    let mut changed_open_infos = Vec::new();
    let mut changed = repair_star.is_some() || previous_star < star;
    let mut target_star = previous_star;
    if let Some(repair_star) = repair_star {
        let repaired_star = repair_star.max(star);
        target_star = repaired_star.max(previous_star);
        if previous_star < repaired_star {
            dungeon = Some(
                dungeons::update_dungeon_progress_in_transaction(
                    tx,
                    player_id,
                    episode.chapter_id,
                    episode.id,
                    repaired_star,
                    1,
                )
                .await?
                .0,
            );
        }
        let completion = completion_rewards(episode, true, 0, repaired_star, 1);
        material_changes = completion.rewards.material_changes();
        rewards = RewardManager::new(player_id)
            .apply_dungeon_in_transaction(tx, completion.rewards)
            .await?;
    } else if previous_star < star {
        target_star = star;
        dungeon = Some(
            dungeons::update_dungeon_progress_in_transaction(
                tx,
                player_id,
                episode.chapter_id,
                episode.id,
                star,
                1,
            )
            .await?
            .0,
        );
        let first_pass = previous_star == 0;
        let completion = completion_rewards(
            episode,
            first_pass,
            previous_star,
            star,
            i32::from(first_pass),
        );
        material_changes = completion.rewards.material_changes();
        rewards = RewardManager::new(player_id)
            .apply_dungeon_in_transaction(tx, completion.rewards)
            .await?;
    }
    let star_reward_points =
        dungeons::episode_star_reward_point_delta(episode.chapter_id, previous_star, target_star);
    if star_reward_points > 0 {
        let total = dungeons::add_reward_points_in_transaction(
            tx,
            player_id,
            SHARED_REWARD_POINT_CHAPTER_ID,
            star_reward_points,
        )
        .await?;
        reward_points.insert(SHARED_REWARD_POINT_CHAPTER_ID, total);
    }
    if dungeon.is_some() || rewards.player_info_changed {
        changed_open_infos =
            open_infos::reconcile_progression_in_transaction(tx, player_id).await?;
    }
    for story_id in [episode.before_story, episode.after_story]
        .into_iter()
        .filter(|id| *id > 0)
    {
        if stories::finish_story_in_transaction(tx, player_id, story_id).await? {
            changed = true;
            finished_story_ids.push(story_id);
        }
    }
    Ok(EpisodeCompletion {
        chapter_id: episode.chapter_id,
        changed,
        dungeon,
        finished_story_ids,
        open_infos: changed_open_infos,
        rewards,
        material_changes,
    })
}

fn configured_clear_star(episode: &config::episode::Episode) -> i32 {
    if episode.battle_id == 0 {
        return 1;
    }
    let Some(battle) = config::configs::get().battle.get(episode.battle_id) else {
        return 1;
    };
    if battle.advanced_condition.is_empty() {
        return 2;
    }
    let advanced = battle
        .advanced_condition
        .split('|')
        .filter(|condition| !condition.is_empty())
        .count() as i32;
    1 + advanced
}

pub struct CompletionRewards {
    pub rewards: RewardSet,
    pub player_exp: i32,
    pub first_bonus: Vec<(u32, u32, i32)>,
    pub normal_bonus: Vec<(u32, u32, i32)>,
    pub advanced_bonus: Vec<(u32, u32, i32)>,
}

pub fn double_drop_rewards(
    episode: &config::episode::Episode,
    runs: i32,
    extra_bonus: &str,
) -> (RewardSet, Vec<(u32, u32, i32)>) {
    let tables = config::configs::get();
    let cost = episode_cost_value(episode);
    let sources = tables.episode_rewards(episode);
    let mut rewards = RewardSet::default();
    let mut rng = rand::rng();

    for _ in 0..runs.max(0) {
        roll_normal_run(
            &mut rewards,
            tables,
            episode,
            sources.bonus,
            sources.reward,
            cost,
            &mut rng,
        );
        if !extra_bonus.is_empty() {
            rewards.extend(reward::parse(extra_bonus));
        }
    }

    let changes = rewards.material_changes();
    (rewards, changes)
}

pub fn completion_rewards(
    episode: &config::episode::Episode,
    first_pass: bool,
    previous_star: i32,
    star: i32,
    multiplier: i32,
) -> CompletionRewards {
    completion_rewards_with_free_runs(episode, first_pass, previous_star, star, 0, multiplier)
}

pub fn completion_rewards_with_free_runs(
    episode: &config::episode::Episode,
    first_pass: bool,
    previous_star: i32,
    star: i32,
    free_runs: i32,
    paid_runs: i32,
) -> CompletionRewards {
    let mut rng = rand::rng();
    completion_rewards_with_rng(
        episode,
        first_pass,
        previous_star,
        star,
        free_runs,
        paid_runs,
        &mut rng,
    )
}

pub fn completion_rewards_with_rng(
    episode: &config::episode::Episode,
    first_pass: bool,
    previous_star: i32,
    star: i32,
    free_runs: i32,
    paid_runs: i32,
    rng: &mut impl rand::Rng,
) -> CompletionRewards {
    let tables = config::configs::get();
    let cost = episode_cost_value(episode);
    let sources = tables.episode_rewards(episode);
    let mut normal_rewards = RewardSet::default();

    for _ in 0..free_runs.max(0) {
        roll_analysis_free_run(&mut normal_rewards, episode, rng);
    }
    for _ in 0..paid_runs.max(0) {
        roll_normal_run(
            &mut normal_rewards,
            tables,
            episode,
            sources.bonus,
            sources.reward,
            cost,
            rng,
        );
    }

    let first_rewards = if first_pass {
        reward::roll_bonus_with_cost_with_rng(sources.first_bonus, cost, rng)
    } else {
        Default::default()
    };
    let advanced_rewards = if previous_star < 2 && star >= 2 {
        reward::roll_bonus_with_cost_with_rng(sources.advanced_bonus, cost, rng)
    } else {
        Default::default()
    };
    let normal_bonus = normal_rewards.material_changes();
    let first_bonus = first_rewards.material_changes();
    let advanced_bonus = advanced_rewards.material_changes();
    let mut rewards = normal_rewards;
    rewards.extend(first_rewards);
    rewards.extend(advanced_rewards);
    if first_pass && tables.initial_tutorial_final_episode() == Some(episode.id) {
        let (packages, buildings) = tables.initial_room_rewards();
        rewards
            .block_packages
            .extend(packages.into_iter().map(|id| (id, 1)));
        rewards
            .room_buildings
            .extend(buildings.into_iter().map(|id| (id, 1)));
    }
    CompletionRewards {
        rewards,
        player_exp: 0,
        first_bonus,
        normal_bonus,
        advanced_bonus,
    }
}

const ANALYSIS_FOUR_STAR_EQUIPS: [i32; 6] = [1201, 1202, 1203, 1204, 1205, 1206];
const ANALYSIS_FIVE_STAR_EQUIPS: [i32; 5] = [1306, 1307, 1308, 1309, 1310];
const ANALYSIS_THOUGHT_CURRENCY_ID: i32 = 20;

fn analysis_stage_index(episode_id: i32) -> i32 {
    (episode_id % 100).clamp(1, 7)
}

fn roll_analysis_free_run(
    rewards: &mut RewardSet,
    episode: &config::episode::Episode,
    rng: &mut impl rand::Rng,
) {
    let bonus_id = if episode.free_bonus != 0 {
        episode.free_bonus
    } else {
        episode.bonus
    };
    rewards.extend(reward::roll_bonus_with_cost_with_rng(bonus_id, 0, rng));

    let stage = analysis_stage_index(episode.id);
    let thoughts = match stage {
        1 => 4,
        2 => 5,
        3 => 6,
        4 => 7,
        5 | 6 => 8,
        _ => 9,
    };
    rewards
        .currencies
        .push((ANALYSIS_THOUGHT_CURRENCY_ID, thoughts));

    if stage >= 4 {
        let equip_id =
            ANALYSIS_FIVE_STAR_EQUIPS[rng.random_range(0..ANALYSIS_FIVE_STAR_EQUIPS.len())];
        rewards.equips.push((equip_id, 1));
    }
    let four_star_id =
        ANALYSIS_FOUR_STAR_EQUIPS[rng.random_range(0..ANALYSIS_FOUR_STAR_EQUIPS.len())];
    rewards.equips.push((four_star_id, 1));
}

fn roll_normal_run(
    rewards: &mut RewardSet,
    tables: &config::GameDB,
    episode: &config::episode::Episode,
    bonus_id: i32,
    reward_id: i32,
    cost: i32,
    rng: &mut impl rand::Rng,
) {
    rewards.extend(reward::roll_bonus_with_cost_with_rng(bonus_id, cost, rng));
    rewards.extend(reward::roll_reward_id_with_rng(reward_id, cost, rng));

    if tables.is_analysis_episode(episode) {
        let stage = analysis_stage_index(episode.id);
        let four_star_drops = match stage {
            1..=2 => 1,
            3..=5 => 2,
            _ => 3,
        };
        for _ in 0..four_star_drops {
            let equip_id =
                ANALYSIS_FOUR_STAR_EQUIPS[rng.random_range(0..ANALYSIS_FOUR_STAR_EQUIPS.len())];
            rewards.equips.push((equip_id, 1));
        }
        return;
    }

    if tables.is_breakthrough_episode(episode) {
        roll_breakthrough_reward_list(rewards, episode, rng);
        return;
    }

    let empty_bonus_fix = tables
        .bonus
        .get(bonus_id)
        .is_some_and(|bonus| bonus.fix_bonus.is_empty());
    if !empty_bonus_fix || reward_id != 0 || episode.reward_list.is_empty() {
        return;
    }

    if tables.is_buildings_episode(episode) {
        roll_buildings_reward_list(rewards, &episode.reward_list, rng);
    } else if tables.is_story_or_hard_episode(episode) {
        roll_legacy_story_reward_list(rewards, &episode.reward_list, rng);
    }
}

fn push_material(rewards: &mut RewardSet, mat_type: i32, mat_id: i32, quantity: i32) {
    if quantity <= 0 {
        return;
    }
    match reward::RewardMaterialType::from_i32(mat_type) {
        Some(reward::RewardMaterialType::Exp) => {
            rewards.player_exp = rewards.player_exp.saturating_add(quantity);
        }
        Some(reward::RewardMaterialType::Item) => rewards.items.push((mat_id as u32, quantity)),
        Some(reward::RewardMaterialType::Currency) => rewards.currencies.push((mat_id, quantity)),
        Some(reward::RewardMaterialType::Equip) => rewards.equips.push((mat_id, quantity)),
        _ => {}
    }
}

fn parse_reward_list_entries(raw: &str) -> Vec<(i32, i32, i32, Option<i32>)> {
    raw.split('|')
        .filter(|part| !part.is_empty())
        .filter_map(|part| {
            let fields = part
                .split('#')
                .map(str::parse::<i32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            match fields.as_slice() {
                [mat_type, mat_id, tag] => Some((*mat_type, *mat_id, *tag, None)),
                [mat_type, mat_id, tag, qty] => Some((*mat_type, *mat_id, *tag, Some(*qty))),
                _ => None,
            }
        })
        .collect()
}

fn roll_breakthrough_reward_list(
    rewards: &mut RewardSet,
    episode: &config::episode::Episode,
    rng: &mut impl rand::Rng,
) {
    let entries = parse_reward_list_entries(&episode.reward_list);
    let is_even_stage = episode.id % 2 == 0;
    for (mat_type, mat_id, _tag, explicit_qty) in entries {
        let qty = explicit_qty.unwrap_or_else(|| {
            if is_even_stage || rng.random_range(0..100) < 50 {
                2
            } else {
                1
            }
        });
        push_material(rewards, mat_type, mat_id, qty);
    }
}

fn roll_buildings_reward_list(
    rewards: &mut RewardSet,
    reward_list: &str,
    rng: &mut impl rand::Rng,
) {
    for (mat_type, mat_id, tag, explicit_qty) in parse_reward_list_entries(reward_list) {
        match tag {
            1 => push_material(rewards, mat_type, mat_id, explicit_qty.unwrap_or(12)),
            2 if rng.random_range(0..100) < 60 => {
                push_material(rewards, mat_type, mat_id, explicit_qty.unwrap_or(1));
            }
            3 if rng.random_range(0..100) < 35 => {
                push_material(rewards, mat_type, mat_id, explicit_qty.unwrap_or(1));
            }
            _ => {}
        }
    }
}

fn roll_legacy_story_reward_list(
    rewards: &mut RewardSet,
    reward_list: &str,
    rng: &mut impl rand::Rng,
) {
    let mut secondary = Vec::new();
    for (mat_type, mat_id, tag, explicit_qty) in parse_reward_list_entries(reward_list) {
        let qty = explicit_qty.unwrap_or(1);
        match tag {
            1 => push_material(rewards, mat_type, mat_id, qty),
            2 => {
                if rng.random_range(0..100) < 55 {
                    push_material(rewards, mat_type, mat_id, qty);
                }
            }
            _ => secondary.push((mat_type, mat_id, qty)),
        }
    }
    if !secondary.is_empty() && rng.random_range(0..100) < 40 {
        let (mat_type, mat_id, qty) = secondary[rng.random_range(0..secondary.len())];
        push_material(rewards, mat_type, mat_id, qty);
    }
    match rng.random_range(0..100) {
        0..10 => rewards.currencies.push((5, 1000)),
        10..18 => rewards.currencies.push((3, 500)),
        18..25 => rewards.equips.push((1002, 1)),
        _ => {}
    }
}

pub fn episode_cost_value(episode: &config::episode::Episode) -> i32 {
    episode
        .cost
        .split('|')
        .find_map(|part| part.rsplit('#').next()?.parse::<i32>().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
