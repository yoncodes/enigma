use super::{set_snapshot_progress_returning, upsert_zero_row_if_missing};
use crate::{
    db::game::{activity_state::ActivityStateKind, block_packages},
    models::game::achievements::Achievement,
};
use anyhow::Result;
use config::GameDB;
use sqlx::{Sqlite, Transaction};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AchievementSnapshotScope {
    All,
    Dungeon,
    MapElement,
    HeroProgress,
    HeroRoster,
    Equipment,
    Weekwalk,
    WeekwalkV2,
    Act128,
    Act229,
    Tower,
    Room,
    Trade,
    HeroStory,
}

impl AchievementSnapshotScope {
    fn matches(self, listener_type: &str) -> bool {
        match self {
            Self::All => true,
            Self::Dungeon => matches!(
                listener_type,
                "PlayerLv"
                    | "EpisodeFinish"
                    | "ChapterAllStarAdvence"
                    | "DungeonPassCount"
                    | "HeroReachFaithCount"
                    | "HeroCount"
            ),
            Self::MapElement => matches!(
                listener_type,
                "ChapterMapElementCount" | "ChapterMapElementByType"
            ),
            Self::HeroProgress => matches!(
                listener_type,
                "HeroReachLevelCount" | "HeroTalentCount" | "HeroReachFaithCount"
            ),
            Self::HeroRoster => listener_type == "HeroCount",
            Self::Equipment => listener_type == "EquipLvReachCount",
            Self::Weekwalk => listener_type == "WeekwalkStarTotal",
            Self::WeekwalkV2 => listener_type == "WeekwalkVer2SeasonCup",
            Self::Act128 => matches!(
                listener_type,
                "Act128BossTypeHighestPoint"
                    | "AllAct128BossTypeHighestPointCount"
                    | "Act128TargetPointBossNum"
                    | "Act128PlayerLevel"
            ),
            Self::Act229 => listener_type == "Act229Star",
            Self::Tower => matches!(listener_type, "TowerPassLayer" | "TowerDeep"),
            Self::Room => matches!(
                listener_type,
                "BuildingDegree" | "BlockPackageTotal" | "BuildingTotal"
            ),
            Self::Trade => listener_type == "TradeLevel",
            Self::HeroStory => listener_type == "HeroStoryFinish",
        }
    }
}

#[derive(Default)]
struct SnapshotContext {
    player_level: i32,
    total_login_days: i32,
    heroes: Vec<(i32, i32, i32, i32)>,
    equip_levels: Vec<i32>,
    dungeon_stars: HashMap<i32, i32>,
    finished_elements: HashSet<i32>,
    weekwalk_stars: HashMap<i32, i32>,
    weekwalk_v2_cups: Vec<i32>,
    act128_scores: Vec<(i32, i32, i32)>,
    act128_gallery_highest: HashMap<i32, i32>,
    act128_player_level: i32,
    tower_pass_layers: HashMap<(i32, i32), i32>,
    tower_deep_high: i32,
    building_degree: i32,
    block_package_count: i32,
    building_count: i32,
    trade_level: i32,
    finished_hero_stories: HashSet<i32>,
    act229_stars: HashMap<i32, i32>,
    explore_finished_chapters: HashSet<i32>,
    explore_maps: HashMap<i32, (i32, i32, i32, i32, i32, i32)>,
}

impl SnapshotContext {
    async fn load(
        tx: &mut Transaction<'_, Sqlite>,
        user_id: i64,
        tables: &GameDB,
        scope: AchievementSnapshotScope,
    ) -> Result<Self> {
        let mut ctx = Self::default();

        if matches!(
            scope,
            AchievementSnapshotScope::All
                | AchievementSnapshotScope::Dungeon
                | AchievementSnapshotScope::Tower
        ) {
            let (player_level, total_login_days, tower_layer_metre): (i32, i32, i32) =
                sqlx::query_as(
                    "SELECT users.level,
                            COALESCE(player_info.total_login_days, 0),
                            COALESCE(player_info.tower_layer_metre, 0)
                     FROM users
                     LEFT JOIN player_info ON player_info.player_id = users.id
                     WHERE users.id = ?",
                )
                .bind(user_id)
                .fetch_optional(&mut **tx)
                .await?
                .unwrap_or_default();
            ctx.player_level = player_level;
            ctx.total_login_days = total_login_days;
            ctx.tower_deep_high = tower_layer_metre;
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All
                | AchievementSnapshotScope::Dungeon
                | AchievementSnapshotScope::HeroProgress
                | AchievementSnapshotScope::HeroRoster
        ) {
            ctx.heroes = sqlx::query_as(
                "SELECT hero_id, MAX(level), MAX(talent), MAX(faith)
                 FROM heroes
                 WHERE user_id = ?
                 GROUP BY hero_id",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Equipment
        ) {
            ctx.equip_levels = sqlx::query_scalar("SELECT level FROM equipment WHERE user_id = ?")
                .bind(user_id)
                .fetch_all(&mut **tx)
                .await?;
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Dungeon
        ) {
            let dungeon_rows: Vec<(i32, i32)> = sqlx::query_as(
                "SELECT episode_id, MAX(star)
                 FROM user_dungeons
                 WHERE user_id = ? AND star > 0
                 GROUP BY episode_id",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;
            ctx.dungeon_stars = dungeon_rows.into_iter().collect();
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::MapElement
        ) {
            ctx.finished_elements = sqlx::query_scalar(
                "SELECT element_id FROM user_dungeon_elements
                 WHERE user_id = ? AND is_finished = 1",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?
            .into_iter()
            .collect();
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Weekwalk
        ) {
            let weekwalk_rows: Vec<(i32, i64)> = sqlx::query_as(
                "SELECT map_id, COALESCE(SUM(MAX(star, max_star)), 0)
                 FROM user_weekwalk_battles
                 WHERE user_id = ?
                 GROUP BY map_id",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;
            ctx.weekwalk_stars = weekwalk_rows
                .into_iter()
                .map(|(map_id, stars)| (map_id, i32::try_from(stars).unwrap_or(i32::MAX)))
                .collect();
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::WeekwalkV2
        ) {
            ctx.weekwalk_v2_cups =
                sqlx::query_scalar("SELECT result FROM user_weekwalk_v2_cups WHERE user_id = ?")
                    .bind(user_id)
                    .fetch_all(&mut **tx)
                    .await?;
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Act128
        ) {
            ctx.act128_scores = sqlx::query_as(
                "SELECT activity_id, entry_id, progress
                 FROM user_activity_state
                 WHERE user_id = ? AND kind = ?",
            )
            .bind(user_id)
            .bind(ActivityStateKind::Act128BossScore.id())
            .fetch_all(&mut **tx)
            .await?;

            let act128_gallery_rows: Vec<(i32, i32)> = sqlx::query_as(
                "SELECT entry_id, progress
                 FROM user_activity_state
                 WHERE user_id = ? AND activity_id = 0 AND kind = ?",
            )
            .bind(user_id)
            .bind(ActivityStateKind::Act128Gallery.id())
            .fetch_all(&mut **tx)
            .await?;
            ctx.act128_gallery_highest = act128_gallery_rows.into_iter().collect();

            ctx.act128_player_level =
                if let Some(currency_id) = tables.activity128_rank_currency_id() {
                    let exp: i32 = sqlx::query_scalar(
                        "SELECT quantity FROM currencies WHERE user_id = ? AND currency_id = ?",
                    )
                    .bind(user_id)
                    .bind(currency_id)
                    .fetch_optional(&mut **tx)
                    .await?
                    .unwrap_or_default();
                    tables.activity128_rank(exp).unwrap_or_default()
                } else {
                    0
                };
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Tower
        ) {
            let tower_rows: Vec<(i32, i32, i32, i32)> = sqlx::query_as(
                "SELECT tower_type, tower_id, pass_layer_id, history_high_score
                 FROM user_towers
                 WHERE user_id = ?",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;
            ctx.tower_pass_layers.reserve(tower_rows.len());
            for (tower_type, tower_id, pass_layer_id, history_high_score) in tower_rows {
                ctx.tower_pass_layers
                    .insert((tower_type, tower_id), pass_layer_id);
                if tower_type == 1 && tower_id == 0 {
                    ctx.tower_deep_high = ctx.tower_deep_high.max(history_high_score);
                }
            }
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Room
        ) {
            let block_packages_rows: Vec<(i32, String)> = sqlx::query_as(
                "SELECT block_package_id, used_block_ids
                 FROM user_block_packages
                 WHERE user_id = ?",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;
            ctx.block_package_count = i32::try_from(block_packages_rows.len()).unwrap_or(i32::MAX);
            let mut block_degrees: HashMap<i32, i32> = HashMap::new();
            for (package_id, used_json) in block_packages_rows {
                let degree = tables
                    .block_package
                    .get(package_id)
                    .map_or(0, |cfg| cfg.block_build_degree);
                if let Ok(used) = serde_json::from_str::<Vec<i32>>(&used_json) {
                    for block_id in used {
                        block_degrees.insert(block_id, degree);
                    }
                }
            }
            let placed_blocks: Vec<i32> =
                sqlx::query_scalar("SELECT block_id FROM user_blocks WHERE user_id = ?")
                    .bind(user_id)
                    .fetch_all(&mut **tx)
                    .await?;
            let block_degree: i32 = placed_blocks
                .into_iter()
                .map(|block_id| {
                    block_degrees
                        .get(&block_id)
                        .copied()
                        .or_else(|| block_packages::initial_block_build_degree(block_id))
                        .unwrap_or_default()
                })
                .sum();

            let building_rows: Vec<(i32, bool)> =
                sqlx::query_as("SELECT define_id, in_use FROM user_buildings WHERE user_id = ?")
                    .bind(user_id)
                    .fetch_all(&mut **tx)
                    .await?;
            ctx.building_count = i32::try_from(
                building_rows
                    .iter()
                    .map(|(define_id, _)| *define_id)
                    .collect::<HashSet<_>>()
                    .len(),
            )
            .unwrap_or(i32::MAX);
            let placed_building_degree: i32 = building_rows
                .iter()
                .filter(|(_, in_use)| *in_use)
                .map(|(define_id, _)| {
                    tables
                        .room_building
                        .get(*define_id)
                        .map_or(0, |cfg| cfg.build_degree)
                })
                .sum();
            ctx.building_degree = block_degree.saturating_add(placed_building_degree);
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Trade
        ) {
            ctx.trade_level = sqlx::query_scalar(
                "SELECT trade_level FROM user_manufacture_state WHERE user_id = ?",
            )
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?
            .unwrap_or_default();
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::HeroStory
        ) {
            ctx.finished_hero_stories = sqlx::query_scalar(
                "SELECT story_id FROM user_hero_story_state
                 WHERE user_id = ? AND (progress > 0 OR get_reward = 1)",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?
            .into_iter()
            .collect();
        }

        if matches!(
            scope,
            AchievementSnapshotScope::All | AchievementSnapshotScope::Act229
        ) {
            let act229_rows: Vec<(i32, i64)> = sqlx::query_as(
                "SELECT activity_id, COALESCE(SUM(max_star), 0)
                 FROM user_activity229_stages
                 WHERE user_id = ?
                 GROUP BY activity_id",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;
            ctx.act229_stars = act229_rows
                .into_iter()
                .map(|(act_id, stars)| (act_id, i32::try_from(stars).unwrap_or(i32::MAX)))
                .collect();
        }

        if matches!(scope, AchievementSnapshotScope::All) {
            ctx.explore_finished_chapters = sqlx::query_scalar(
                "SELECT chapter_id FROM user_explore_chapters
                 WHERE user_id = ? AND is_finish = 1",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?
            .into_iter()
            .collect();

            let explore_map_rows: Vec<(i32, i32, i32, i32, i32, i32, i32)> = sqlx::query_as(
                "SELECT map_id, bonus_num, bonus_num_total, gold_coin, gold_coin_total,
                        purple_coin, purple_coin_total
                 FROM user_explore_maps
                 WHERE user_id = ?",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;
            ctx.explore_maps = explore_map_rows
                .into_iter()
                .map(
                    |(map_id, bonus, bonus_total, gold, gold_total, purple, purple_total)| {
                        (
                            map_id,
                            (bonus, bonus_total, gold, gold_total, purple, purple_total),
                        )
                    },
                )
                .collect();
        }

        Ok(ctx)
    }

    fn evaluate(&self, tables: &GameDB, listener_type: &str, listener_param: &str) -> Option<i32> {
        match listener_type {
            "PlayerLv" => Some(self.player_level),
            "HeroCount" => Some(i32::try_from(self.heroes.len()).unwrap_or(i32::MAX)),
            "TotalLoginDays" => Some(self.total_login_days),
            "HeroReachLevelCount" => {
                let target = parse_key_or_int(listener_param, "level=")?;
                let count = self
                    .heroes
                    .iter()
                    .filter(|(_, level, _, _)| *level >= target)
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "HeroTalentCount" => {
                let target = parse_key_or_int(listener_param, "talent=")?;
                let count = self
                    .heroes
                    .iter()
                    .filter(|(_, _, talent, _)| *talent >= target)
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "HeroReachFaithCount" => {
                let target_percent = listener_param.parse::<i32>().ok()?;
                let count = self
                    .heroes
                    .iter()
                    .filter(|(_, _, _, faith)| tables.faith_percent(*faith) >= target_percent)
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "EquipLvReachCount" => {
                let target = listener_param.parse::<i32>().ok()?;
                let count = self
                    .equip_levels
                    .iter()
                    .filter(|level| **level >= target)
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "EpisodeFinish" => {
                let ids = parse_hash_ints(listener_param)?;
                let count = ids
                    .into_iter()
                    .filter(|id| self.dungeon_stars.get(id).copied().unwrap_or_default() > 0)
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "ChapterAllStarAdvence" => {
                let chapter_id = listener_param.parse::<i32>().ok()?;
                let mut has_episode = false;
                for episode in tables
                    .episode
                    .iter()
                    .filter(|episode| episode.chapter_id == chapter_id)
                {
                    has_episode = true;
                    let required = required_clear_star(tables, episode);
                    let earned = self
                        .dungeon_stars
                        .get(&episode.id)
                        .copied()
                        .unwrap_or_default();
                    if earned < required {
                        return Some(0);
                    }
                }
                Some(i32::from(has_episode))
            }
            "ChapterMapElementCount" => {
                let chapters = parse_hash_ints(listener_param)?;
                let map_ids: HashSet<i32> = tables
                    .chapter_map
                    .iter()
                    .filter(|map| chapters.contains(&map.chapter_id))
                    .map(|map| map.id)
                    .collect();
                let count = self
                    .finished_elements
                    .iter()
                    .filter(|element_id| {
                        tables
                            .chapter_map_element
                            .get(**element_id)
                            .is_some_and(|element| map_ids.contains(&element.map_id))
                    })
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "ChapterMapElementByType" => {
                let element_type = listener_param.parse::<i32>().ok()?;
                let count = self
                    .finished_elements
                    .iter()
                    .filter(|element_id| {
                        tables
                            .chapter_map_element
                            .get(**element_id)
                            .is_some_and(|element| element.r#type == element_type)
                    })
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "DungeonPassCount" => {
                let chapter_type = listener_param.parse::<i32>().ok()?;
                let count = self
                    .dungeon_stars
                    .keys()
                    .filter(|episode_id| {
                        tables
                            .episode
                            .get(**episode_id)
                            .and_then(|episode| tables.chapter.get(episode.chapter_id))
                            .is_some_and(|chapter| chapter.r#type == chapter_type)
                    })
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "WeekwalkStarTotal" => {
                let types = parse_hash_ints(listener_param)?;
                let total: i32 = self
                    .weekwalk_stars
                    .iter()
                    .filter(|(map_id, _)| {
                        tables
                            .weekwalk
                            .get(**map_id)
                            .is_some_and(|map| types.contains(&map.r#type))
                    })
                    .map(|(_, stars)| *stars)
                    .sum();
                Some(total)
            }
            "WeekwalkVer2SeasonCup" => {
                let params = parse_hash_ints(listener_param)?;
                let [min_result, max_result] = params.as_slice() else {
                    return None;
                };
                let upper = if *max_result == 3 { 4 } else { *max_result };
                let count = self
                    .weekwalk_v2_cups
                    .iter()
                    .filter(|result| (*min_result..=upper).contains(result))
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "Act128BossTypeHighestPoint" => {
                let boss_type = listener_param.parse::<i32>().ok()?;
                let mut highest = self
                    .act128_gallery_highest
                    .get(&boss_type)
                    .copied()
                    .unwrap_or_default();
                for &(activity_id, stage_id, score) in &self.act128_scores {
                    if act128_boss_type(tables, activity_id, stage_id) == Some(boss_type) {
                        highest = highest.max(score);
                    }
                }
                Some(highest)
            }
            "AllAct128BossTypeHighestPointCount" => {
                let params = parse_hash_ints(listener_param)?;
                let [boss_type, threshold] = params.as_slice() else {
                    return None;
                };
                let count = self
                    .act128_scores
                    .iter()
                    .filter(|&&(activity_id, stage_id, score)| {
                        score >= *threshold
                            && act128_boss_type(tables, activity_id, stage_id) == Some(*boss_type)
                    })
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "Act128TargetPointBossNum" => {
                let params = parse_hash_ints(listener_param)?;
                let [threshold, activity_id] = params.as_slice() else {
                    return None;
                };
                let count = self
                    .act128_scores
                    .iter()
                    .filter(|&&(act_id, _, score)| act_id == *activity_id && score >= *threshold)
                    .count();
                Some(i32::try_from(count).unwrap_or(i32::MAX))
            }
            "Act128PlayerLevel" => Some(self.act128_player_level),
            "TowerPassLayer" => {
                let params = parse_hash_ints(listener_param)?;
                let [tower_type, tower_id, target_layer] = params.as_slice() else {
                    return None;
                };
                let passed = self
                    .tower_pass_layers
                    .get(&(*tower_type, *tower_id))
                    .copied()
                    .unwrap_or_default();
                Some(i32::from(passed >= *target_layer))
            }
            "TowerDeep" => Some(self.tower_deep_high),
            "BuildingDegree" => Some(self.building_degree),
            "BlockPackageTotal" => Some(self.block_package_count),
            "BuildingTotal" => Some(self.building_count),
            "TradeLevel" => Some(self.trade_level),
            "HeroStoryFinish" => {
                let story_id = listener_param.parse::<i32>().ok()?;
                Some(i32::from(self.finished_hero_stories.contains(&story_id)))
            }
            "Act229Star" => {
                let activity_id = listener_param.parse::<i32>().ok()?;
                Some(
                    self.act229_stars
                        .get(&activity_id)
                        .copied()
                        .unwrap_or_default(),
                )
            }
            "ExploreFinishChapter" => {
                let chapter_id = listener_param.parse::<i32>().ok()?;
                Some(i32::from(
                    self.explore_finished_chapters.contains(&chapter_id),
                ))
            }
            "ExploreCollectAll" => {
                let chapter_id = listener_param.parse::<i32>().ok()?;
                if !self.explore_finished_chapters.contains(&chapter_id) {
                    return Some(0);
                }
                let mut has_map = false;
                for scene in tables
                    .explore_scene
                    .iter()
                    .filter(|scene| scene.chapter_id == chapter_id)
                {
                    has_map = true;
                    let Some(&(bonus, bonus_total, gold, gold_total, purple, purple_total)) =
                        self.explore_maps.get(&scene.id)
                    else {
                        return Some(0);
                    };
                    if bonus < bonus_total || gold < gold_total || purple < purple_total {
                        return Some(0);
                    }
                }
                Some(i32::from(has_map))
            }
            _ => None,
        }
    }
}

pub(super) async fn reconcile_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    scope: AchievementSnapshotScope,
    seed_zero_rows: bool,
) -> Result<Vec<Achievement>> {
    let tables = config::configs::get();
    let context = SnapshotContext::load(tx, user_id, tables, scope).await?;
    let mut updated = Vec::new();
    let mut any_finished = false;

    for task in tables.achievement_task.iter() {
        if task.listener_type == "AchievementTaskFinish" {
            if seed_zero_rows {
                upsert_zero_row_if_missing(tx, user_id, task.id).await?;
            }
            continue;
        }
        if !scope.matches(&task.listener_type) {
            if seed_zero_rows {
                upsert_zero_row_if_missing(tx, user_id, task.id).await?;
            }
            continue;
        }
        let Some(value) = context.evaluate(tables, &task.listener_type, &task.listener_param)
        else {
            if seed_zero_rows {
                upsert_zero_row_if_missing(tx, user_id, task.id).await?;
            }
            continue;
        };
        if value <= 0 {
            if seed_zero_rows {
                upsert_zero_row_if_missing(tx, user_id, task.id).await?;
            }
            continue;
        }
        if let Some(row) =
            set_snapshot_progress_returning(tx, user_id, task.id, value, task.max_progress).await?
        {
            if row.has_finish {
                any_finished = true;
            }
            updated.push(row);
        }
    }

    if any_finished || scope == AchievementSnapshotScope::All {
        let meta = reconcile_meta_achievements_in_transaction(tx, user_id).await?;
        updated.extend(meta);
    }
    Ok(updated)
}

pub(super) async fn reconcile_meta_achievements_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> Result<Vec<Achievement>> {
    let tables = config::configs::get();
    let mut finished_ids: HashSet<i32> = sqlx::query_scalar(
        "SELECT achievement_id FROM user_achievements WHERE user_id = ? AND has_finish = 1",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .collect();

    if finished_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut updated: Vec<Achievement> = Vec::new();
    for _ in 0..8 {
        let mut newly_finished = false;
        for task in tables
            .achievement_task
            .iter()
            .filter(|task| task.listener_type == "AchievementTaskFinish")
        {
            if finished_ids.contains(&task.id) {
                continue;
            }
            let Some(prereqs) = parse_hash_ints(&task.listener_param) else {
                continue;
            };
            let count = prereqs
                .iter()
                .filter(|prereq| finished_ids.contains(prereq))
                .count();
            let count = i32::try_from(count).unwrap_or(i32::MAX);
            if count <= 0 {
                continue;
            }
            if let Some(row) =
                set_snapshot_progress_returning(tx, user_id, task.id, count, task.max_progress)
                    .await?
            {
                if row.has_finish {
                    finished_ids.insert(row.achievement_id);
                    newly_finished = true;
                }
                if let Some(existing) = updated
                    .iter_mut()
                    .find(|entry| entry.achievement_id == row.achievement_id)
                {
                    *existing = row;
                } else {
                    updated.push(row);
                }
            }
        }
        if !newly_finished {
            break;
        }
    }

    Ok(updated)
}

fn parse_key_or_int(raw: &str, prefix: &str) -> Option<i32> {
    raw.strip_prefix(prefix).unwrap_or(raw).parse::<i32>().ok()
}

fn parse_hash_ints(raw: &str) -> Option<Vec<i32>> {
    if raw.is_empty() {
        return None;
    }
    raw.split('#')
        .filter(|part| !part.is_empty())
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|values| !values.is_empty())
}

fn required_clear_star(tables: &GameDB, episode: &config::episode::Episode) -> i32 {
    if episode.battle_id == 0 {
        return 1;
    }
    let Some(battle) = tables.battle.get(episode.battle_id) else {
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

fn act128_boss_type(tables: &GameDB, activity_id: i32, stage_id: i32) -> Option<i32> {
    tables
        .activity128_stage
        .iter()
        .find(|row| row.activity_id == activity_id && row.stage == stage_id)
        .map(|row| row.r#type)
}
