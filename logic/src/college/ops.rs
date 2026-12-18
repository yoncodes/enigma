use super::state::{
    BUILDING_ASHMERE, BUILDING_COMMONS, CollegeCharacterState, CollegePushType,
    CollegeRefinedState, CollegeState, ITEM_AP, ITEM_LOOKING_GLASS, ITEM_SILVER_SPROUT,
    ITEM_SLEEPLESS_LAMP, STATUS_LOOKING_GLASS_UP, STATUS_RECRUIT_COST_DOWN,
    STATUS_REROLL_COST_DOWN, STATUS_SILVER_SPROUT_UP, STATUS_SLEEPLESS_LAMP_UP, apply_discount,
    parse_cost_pairs, roll_entry_for_pool, roll_entry_id,
};
use crate::{error::AppError, reward};
use database::db::game::college as college_db;
use rand::Rng;
use rand::seq::IndexedRandom;
use sonettobuf::{
    CollegeBuildingConfirmEntryReply, CollegeBuildingLockEntryReply,
    CollegeBuildingRecruitmentConfirmReply, CollegeBuildingRecruitmentReply,
    CollegeBuildingRefinedReply, CollegeBuildingSlotOperReply, CollegeBuildingUpgradeReply,
    CollegeCharacterDismissReply, CollegeCharacterUpgradeReply, CollegeClientDataUpdateReply,
    CollegeEndRoundReply, CollegeEventOptionReply, CollegeHotfix1Reply, CollegeHotfix2Reply,
    CollegeHotfix3Reply, CollegeMilestoneActiveNodeReply, CollegeMilestoneClaimReply,
    CollegeMilestoneReadStateReply, CollegePushs, CollegeSceneInfoReply,
    CollegeWorldMapSlotOperReply,
};
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::collections::BTreeSet;

pub struct CollegeMutResult<T> {
    pub reply: T,
    pub push: CollegePushs,
}

pub struct CollegeMilestoneClaimResult {
    pub reply: CollegeMilestoneClaimReply,
    pub push: CollegePushs,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

#[derive(Clone, Copy, Debug)]
pub struct CollegeManager {
    player_id: i64,
}

impl CollegeManager {
    pub fn new(player_id: i64) -> Self {
        Self { player_id }
    }

    pub async fn scene_info(self, db: &SqlitePool) -> Result<CollegeSceneInfoReply, AppError> {
        let mut tx = db.begin().await?;
        let state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        tx.commit().await?;
        Ok(CollegeSceneInfoReply {
            scene: Some(state.to_proto()),
        })
    }

    pub async fn end_round(
        self,
        db: &SqlitePool,
    ) -> Result<CollegeMutResult<CollegeEndRoundReply>, AppError> {
        let tables = config::configs::get();
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let round_cost = tables
            .college_const
            .get(2)
            .map(|c| parse_cost_pairs(&c.value))
            .transpose()?
            .unwrap_or_else(|| vec![(ITEM_AP, 1)]);
        state.deduct_bag_items(&round_cost)?;

        state.round += 1;
        state.statuses.retain(|s| s.end_round > state.round);

        for item_id in [ITEM_LOOKING_GLASS, ITEM_SLEEPLESS_LAMP, ITEM_SILVER_SPROUT] {
            let output = state.building_output_per_round(item_id);
            state.add_bag_items(&[(item_id, output)]);
        }

        let area_ids = state.areas.keys().copied().collect::<Vec<_>>();
        for area_id in area_ids {
            let Some(loc) = tables.college_location.get(area_id) else {
                continue;
            };
            if let Some(area) = state.areas.get_mut(&area_id)
                && !area.slot_character_uids.is_empty()
                && area.progress < loc.required_progress
            {
                if area.remain_round > 1 {
                    area.remain_round -= 1;
                } else {
                    area.progress =
                        (area.progress + loc.progress_per_step).min(loc.required_progress);
                    area.remain_round = loc.turns_per_step.max(1);
                }
            }
        }

        let event_interval = tables
            .college_const
            .get(15)
            .and_then(|c| c.value.parse::<i32>().ok())
            .filter(|v| *v > 0)
            .unwrap_or(3);
        if state.events.is_empty()
            && state.round % event_interval == 0
            && let Some(ev) = tables.college_event.all().choose(&mut rand::rng())
        {
            state.events.push(ev.id);
        }

        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeEndRoundReply {},
            push: state.full_sync_push(CollegePushType::EndRound),
        })
    }

    pub async fn update_client_data(
        self,
        db: &SqlitePool,
        client_data: String,
    ) -> Result<CollegeMutResult<CollegeClientDataUpdateReply>, AppError> {
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        state.client_data = client_data;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeClientDataUpdateReply {},
            push: state.full_sync_push(CollegePushType::SceneSync),
        })
    }

    pub async fn world_map_slot_oper(
        self,
        db: &SqlitePool,
        area_id: i32,
        uids: Vec<i32>,
    ) -> Result<CollegeMutResult<CollegeWorldMapSlotOperReply>, AppError> {
        let loc = config::configs::get()
            .college_location
            .get(area_id)
            .ok_or(AppError::InvalidRequest)?;
        let mut seen = BTreeSet::new();
        if uids.len() > loc.slots.max(0) as usize
            || uids.iter().any(|uid| *uid <= 0 || !seen.insert(*uid))
        {
            return Err(AppError::InvalidRequest);
        }

        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        if !uids.iter().all(|uid| state.characters.contains_key(uid)) {
            return Err(AppError::InvalidRequest);
        }
        for &uid in &uids {
            state.unassign_character(uid);
        }
        if let Some(area) = state.areas.get_mut(&area_id) {
            area.slot_character_uids = uids;
        } else {
            return Err(AppError::InvalidRequest);
        }
        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeWorldMapSlotOperReply {},
            push: state.full_sync_push(CollegePushType::AreaUpdate),
        })
    }

    pub async fn building_slot_oper(
        self,
        db: &SqlitePool,
        building_id: i32,
        uids: Vec<i32>,
    ) -> Result<CollegeMutResult<CollegeBuildingSlotOperReply>, AppError> {
        let tables = config::configs::get();
        if tables.college_building.get(building_id).is_none() {
            return Err(AppError::InvalidRequest);
        }
        let mut seen = BTreeSet::new();
        if uids.iter().any(|uid| *uid <= 0 || !seen.insert(*uid)) {
            return Err(AppError::InvalidRequest);
        }

        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        let current_level = state
            .buildings
            .get(&building_id)
            .map(|b| b.level)
            .unwrap_or(0);
        if current_level <= 0 || !uids.iter().all(|uid| state.characters.contains_key(uid)) {
            return Err(AppError::InvalidRequest);
        }
        let level_cfg = tables
            .college_building_level
            .iter()
            .find(|row| row.id == building_id && row.level == current_level)
            .ok_or(AppError::InvalidRequest)?;
        if uids.len() > level_cfg.slots.max(0) as usize {
            return Err(AppError::InvalidRequest);
        }

        for &uid in &uids {
            state.unassign_character(uid);
        }
        if let Some(b) = state.buildings.get_mut(&building_id) {
            b.slot_character_uids = uids;
        }
        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeBuildingSlotOperReply {},
            push: state.full_sync_push(CollegePushType::BuildingUpdate),
        })
    }

    pub async fn building_upgrade(
        self,
        db: &SqlitePool,
        building_id: i32,
    ) -> Result<CollegeMutResult<CollegeBuildingUpgradeReply>, AppError> {
        let tables = config::configs::get();
        if tables.college_building.get(building_id).is_none() {
            return Err(AppError::InvalidRequest);
        }

        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        let current_level = state
            .buildings
            .get(&building_id)
            .map(|b| b.level)
            .unwrap_or(0);
        let next_level = current_level + 1;
        let next_cfg = tables
            .college_building_level
            .iter()
            .find(|row| row.id == building_id && row.level == next_level)
            .ok_or(AppError::InvalidRequest)?;

        let costs = parse_cost_pairs(&next_cfg.upgrade_cost)?;
        state.deduct_bag_items(&costs)?;
        if let Some(b) = state.buildings.get_mut(&building_id) {
            b.level = next_level;
        }
        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeBuildingUpgradeReply {},
            push: state.full_sync_push(CollegePushType::BuildingUpdate),
        })
    }

    pub async fn building_refined(
        self,
        db: &SqlitePool,
        uid: i32,
    ) -> Result<CollegeMutResult<CollegeBuildingRefinedReply>, AppError> {
        let tables = config::configs::get();
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let building_level = state
            .buildings
            .get(&BUILDING_ASHMERE)
            .map(|b| b.level)
            .unwrap_or(0);
        if building_level <= 0 {
            return Err(AppError::InvalidRequest);
        }
        let ch = state
            .characters
            .get(&uid)
            .cloned()
            .ok_or(AppError::InvalidRequest)?;
        let locked_count = ch.entries.iter().filter(|(_, locked)| *locked).count();
        let level_cfg = tables
            .college_building_level
            .iter()
            .find(|row| row.id == BUILDING_ASHMERE && row.level == building_level)
            .ok_or(AppError::InvalidRequest)?;

        let cost_raw = level_cfg
            .param
            .split('_')
            .filter_map(|part| part.split_once('#'))
            .find_map(|(k, v)| (k.parse::<usize>().ok() == Some(locked_count)).then_some(v))
            .ok_or(AppError::InvalidRequest)?;
        let base_costs = parse_cost_pairs(cost_raw)?;
        let costs = apply_discount(&base_costs, state.reroll_cost_discount_pct());
        state.deduct_bag_items(&costs)?;

        let growth_pool = tables
            .college_actor_growth
            .iter()
            .find(|g| g.id == ch.id && g.level == ch.level)
            .map(|g| g.entry_pool)
            .unwrap_or(4024001);
        let new_entry_ids = ch
            .entries
            .iter()
            .map(|&(old_id, locked)| {
                if locked {
                    old_id
                } else {
                    roll_entry_for_pool(growth_pool)
                }
            })
            .collect::<Vec<_>>();

        if let Some(b) = state.buildings.get_mut(&BUILDING_ASHMERE) {
            b.refined_prop = Some(CollegeRefinedState { uid, new_entry_ids });
        }
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeBuildingRefinedReply {},
            push: state.full_sync_push(CollegePushType::BuildingUpdate),
        })
    }

    pub async fn building_lock_entry(
        self,
        db: &SqlitePool,
        uid: i32,
        entry_index: i32,
        lock: bool,
    ) -> Result<CollegeMutResult<CollegeBuildingLockEntryReply>, AppError> {
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        let ashmere_level = state
            .buildings
            .get(&BUILDING_ASHMERE)
            .map(|b| b.level)
            .unwrap_or(0);
        let max_locks = (ashmere_level - 1).max(0) as usize;

        let ch = state
            .characters
            .get_mut(&uid)
            .ok_or(AppError::InvalidRequest)?;
        let idx = usize::try_from(entry_index).map_err(|_| AppError::InvalidRequest)?;
        if idx >= ch.entries.len() {
            return Err(AppError::InvalidRequest);
        }
        if lock {
            let currently_locked = ch.entries.iter().filter(|(_, l)| *l).count();
            if !ch.entries[idx].1 && currently_locked >= max_locks {
                return Err(AppError::InvalidRequest);
            }
        }
        ch.entries[idx].1 = lock;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeBuildingLockEntryReply {},
            push: state.full_sync_push(CollegePushType::CharacterUpdate),
        })
    }

    pub async fn building_confirm_entry(
        self,
        db: &SqlitePool,
        confirm_type: i32,
    ) -> Result<CollegeMutResult<CollegeBuildingConfirmEntryReply>, AppError> {
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let prop = state
            .buildings
            .get_mut(&BUILDING_ASHMERE)
            .and_then(|b| b.refined_prop.take())
            .ok_or(AppError::InvalidRequest)?;
        if confirm_type != 0 {
            let ch = state
                .characters
                .get_mut(&prop.uid)
                .ok_or(AppError::InvalidRequest)?;
            for (slot, new_id) in ch.entries.iter_mut().zip(prop.new_entry_ids) {
                slot.0 = new_id;
            }
        }
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeBuildingConfirmEntryReply {},
            push: state.full_sync_push(CollegePushType::CharacterUpdate),
        })
    }

    pub async fn building_recruitment(
        self,
        db: &SqlitePool,
    ) -> Result<CollegeMutResult<CollegeBuildingRecruitmentReply>, AppError> {
        let tables = config::configs::get();
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let building_level = state
            .buildings
            .get(&BUILDING_COMMONS)
            .map(|b| b.level)
            .unwrap_or(0);
        if building_level <= 0 {
            return Err(AppError::InvalidRequest);
        }
        let level_cfg = tables
            .college_building_level
            .iter()
            .find(|row| row.id == BUILDING_COMMONS && row.level == building_level)
            .ok_or(AppError::InvalidRequest)?;
        let (count_str, cost_str) = level_cfg
            .param
            .split_once('#')
            .ok_or(AppError::InvalidRequest)?;
        let count = count_str
            .parse::<usize>()
            .map_err(|_| AppError::InvalidRequest)?;
        let base_costs = parse_cost_pairs(cost_str)?;
        let costs = apply_discount(&base_costs, state.recruit_cost_discount_pct());
        state.deduct_bag_items(&costs)?;

        let owned_ids = state
            .characters
            .values()
            .map(|c| c.id)
            .collect::<BTreeSet<_>>();
        let mut candidates = Vec::with_capacity(count);
        for idx in 0..count {
            let actor = pick_recruit_actor(&owned_ids, &candidates);
            candidates.push(CollegeCharacterState {
                uid: -(idx as i32 + 1),
                id: actor.id,
                entries: vec![(roll_entry_id(1), false)],
                level: 1,
            });
        }
        if let Some(b) = state.buildings.get_mut(&BUILDING_COMMONS) {
            b.recruitment_candidates = candidates;
        }
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeBuildingRecruitmentReply {},
            push: state.full_sync_push(CollegePushType::BuildingUpdate),
        })
    }

    pub async fn building_recruitment_confirm(
        self,
        db: &SqlitePool,
        confirm_type: i32,
        index: Option<i32>,
    ) -> Result<CollegeMutResult<CollegeBuildingRecruitmentConfirmReply>, AppError> {
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let candidates = state
            .buildings
            .get_mut(&BUILDING_COMMONS)
            .map(|b| std::mem::take(&mut b.recruitment_candidates))
            .unwrap_or_default();
        if candidates.is_empty() {
            return Err(AppError::InvalidRequest);
        }

        if confirm_type != 0 {
            let raw_idx = index.unwrap_or(0);
            let idx = if raw_idx >= 0 && (raw_idx as usize) < candidates.len() {
                raw_idx as usize
            } else if raw_idx > 0 && (raw_idx as usize) == candidates.len() {
                (raw_idx - 1) as usize
            } else {
                return Err(AppError::InvalidRequest);
            };
            let mut chosen = candidates[idx].clone();
            let uid = state.next_char_uid;
            state.next_char_uid += 1;
            chosen.uid = uid;
            state.characters.insert(uid, chosen);
            state.total_recruited += 1;
        }

        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeBuildingRecruitmentConfirmReply {},
            push: state.full_sync_push(CollegePushType::CharacterUpdate),
        })
    }

    pub async fn character_upgrade(
        self,
        db: &SqlitePool,
        uid: i32,
    ) -> Result<CollegeMutResult<CollegeCharacterUpgradeReply>, AppError> {
        let tables = config::configs::get();
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let ch = state
            .characters
            .get(&uid)
            .cloned()
            .ok_or(AppError::InvalidRequest)?;
        let next_level = ch.level + 1;
        let growth = tables
            .college_actor_growth
            .iter()
            .find(|g| g.id == ch.id && g.level == next_level)
            .ok_or(AppError::InvalidRequest)?;
        let costs = parse_cost_pairs(&growth.cost)?;
        state.deduct_bag_items(&costs)?;

        let new_entry = roll_entry_for_pool(growth.entry_pool);
        if let Some(target) = state.characters.get_mut(&uid) {
            target.level = next_level;
            target.entries.push((new_entry, false));
        }
        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeCharacterUpgradeReply {},
            push: state.full_sync_push(CollegePushType::CharacterUpdate),
        })
    }

    pub async fn character_dismiss(
        self,
        db: &SqlitePool,
        uid: i32,
    ) -> Result<CollegeMutResult<CollegeCharacterDismissReply>, AppError> {
        let tables = config::configs::get();
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let ch = state
            .characters
            .get(&uid)
            .cloned()
            .ok_or(AppError::InvalidRequest)?;
        let growth = tables
            .college_actor_growth
            .iter()
            .find(|g| g.id == ch.id && g.level == ch.level)
            .ok_or(AppError::InvalidRequest)?;
        if growth.dismiss_reward.is_empty() {
            return Err(AppError::InvalidRequest);
        }
        let rewards = parse_cost_pairs(&growth.dismiss_reward)?;
        state.unassign_character(uid);
        state.characters.remove(&uid);
        state.add_bag_items(&rewards);
        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeCharacterDismissReply {},
            push: state.full_sync_push(CollegePushType::CharacterUpdate),
        })
    }

    pub async fn event_option(
        self,
        db: &SqlitePool,
        event_id: i32,
        option_index: i32,
    ) -> Result<CollegeMutResult<CollegeEventOptionReply>, AppError> {
        let tables = config::configs::get();
        let event_cfg = tables
            .college_event
            .get(event_id)
            .ok_or(AppError::InvalidRequest)?;
        let option_ids = event_cfg
            .option_ids
            .split('#')
            .filter_map(|s| s.parse::<i32>().ok())
            .collect::<Vec<_>>();
        let idx = usize::try_from(option_index)
            .ok()
            .filter(|i| *i < option_ids.len())
            .or_else(|| {
                usize::try_from(option_index - 1)
                    .ok()
                    .filter(|i| option_index > 0 && *i < option_ids.len())
            })
            .ok_or(AppError::InvalidRequest)?;
        let option_id = option_ids[idx];

        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        let Some(pos) = state.events.iter().position(|id| *id == event_id) else {
            return Err(AppError::InvalidRequest);
        };
        state.events.remove(pos);

        match option_id {
            4041001 => state.add_bag_items(&[(ITEM_LOOKING_GLASS, 1500)]),
            4041002 | 4041009 => state.add_status(STATUS_LOOKING_GLASS_UP, 4),
            4041003 => state.add_bag_items(&[(ITEM_SLEEPLESS_LAMP, 1000)]),
            4041004 | 4041013 => state.add_status(STATUS_SLEEPLESS_LAMP_UP, 4),
            4041005 => state.add_bag_items(&[(ITEM_SILVER_SPROUT, 50)]),
            4041006 | 4041010 | 4041014 => state.add_status(STATUS_SILVER_SPROUT_UP, 4),
            4041007 | 4041011 | 4041019 => state.add_status(STATUS_RECRUIT_COST_DOWN, 4),
            4041008 | 4041015 | 4041020 => state.add_status(STATUS_REROLL_COST_DOWN, 4),
            4041017 => state.add_bag_items(&[(ITEM_SILVER_SPROUT, 200)]),
            4041018 => {
                state.add_bag_items(&[(ITEM_LOOKING_GLASS, 5000), (ITEM_SLEEPLESS_LAMP, 2500)])
            }
            4041012 | 4041016 => {
                let advanced_pool = tables
                    .college_actor
                    .iter()
                    .filter(|a| a.r#type == "npc" && a.rarity >= 3)
                    .collect::<Vec<_>>();
                for _ in 0..3 {
                    if let Some(actor) = advanced_pool.choose(&mut rand::rng()) {
                        let uid = state.next_char_uid;
                        state.next_char_uid += 1;
                        state.characters.insert(
                            uid,
                            CollegeCharacterState {
                                uid,
                                id: actor.id,
                                entries: vec![(roll_entry_id(2), false)],
                                level: 1,
                            },
                        );
                        state.total_recruited += 1;
                    }
                }
            }
            _ => {}
        }

        state.evaluate_tasks()?;
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeEventOptionReply {},
            push: state.full_sync_push(CollegePushType::EventUpdate),
        })
    }

    pub async fn milestone_active_node(
        self,
        db: &SqlitePool,
        node_id: i32,
    ) -> Result<CollegeMutResult<CollegeMilestoneActiveNodeReply>, AppError> {
        let node = config::configs::get()
            .college_story_node
            .get(node_id)
            .ok_or(AppError::InvalidRequest)?;

        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        let already_active = state
            .milestone
            .themes
            .get(&node.theme_id)
            .is_some_and(|t| t.active_ids.contains(&node_id));
        if already_active {
            return Err(AppError::InvalidRequest);
        }

        let costs = parse_cost_pairs(&node.unlock_cost)?;
        state.deduct_bag_items(&costs)?;

        let theme = state.milestone.themes.entry(node.theme_id).or_default();
        theme.id = node.theme_id;
        theme.unlock_ids.insert(node_id);
        theme.active_ids.insert(node_id);
        state.milestone.score += node.trace_points.max(0);
        if node.r#type == 3 && !state.milestone.last_chain_ids.contains(&node_id) {
            state.milestone.last_chain_ids.push(node_id);
        }

        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeMilestoneActiveNodeReply {},
            push: state.full_sync_push(CollegePushType::MilestoneUpdate),
        })
    }

    pub async fn milestone_claim(
        self,
        db: &SqlitePool,
    ) -> Result<CollegeMilestoneClaimResult, AppError> {
        let tables = config::configs::get();
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;

        let mut claimable = tables
            .college_reward
            .iter()
            .filter(|row| {
                row.score <= state.milestone.score && !state.milestone.gain_ids.contains(&row.id)
            })
            .collect::<Vec<_>>();
        claimable.sort_by_key(|row| row.id);
        if claimable.is_empty() {
            return Err(AppError::InvalidRequest);
        }

        let mut reward_set = reward::RewardSet::default();
        for row in claimable {
            reward_set.extend(reward::parse_bonus(row.reward));
            state.milestone.gain_ids.insert(row.id);
        }

        save_in_transaction(&mut tx, self.player_id, &state).await?;
        let material_changes = reward_set.material_changes();
        let rewards = reward::apply_in_transaction(&mut tx, db, self.player_id, reward_set).await?;
        tx.commit().await?;

        Ok(CollegeMilestoneClaimResult {
            reply: CollegeMilestoneClaimReply {},
            push: state.full_sync_push(CollegePushType::MilestoneUpdate),
            rewards,
            material_changes,
        })
    }

    pub async fn milestone_read_state(
        self,
        db: &SqlitePool,
        id: i32,
    ) -> Result<CollegeMutResult<CollegeMilestoneReadStateReply>, AppError> {
        let mut tx = db.begin().await?;
        let mut state = load_or_init_in_transaction(&mut tx, self.player_id).await?;
        state.milestone.read_state_ids.insert(id);
        save_in_transaction(&mut tx, self.player_id, &state).await?;
        tx.commit().await?;

        Ok(CollegeMutResult {
            reply: CollegeMilestoneReadStateReply {},
            push: state.full_sync_push(CollegePushType::MilestoneUpdate),
        })
    }

    pub fn hotfix1(self, int_params: Vec<i32>, str_params: Vec<String>) -> CollegeHotfix1Reply {
        CollegeHotfix1Reply {
            int_params,
            str_params,
        }
    }

    pub fn hotfix2(self, int_params: Vec<i32>, str_params: Vec<String>) -> CollegeHotfix2Reply {
        CollegeHotfix2Reply {
            int_params,
            str_params,
        }
    }

    pub fn hotfix3(self, int_params: Vec<i32>, str_params: Vec<String>) -> CollegeHotfix3Reply {
        CollegeHotfix3Reply {
            int_params,
            str_params,
        }
    }
}

async fn load_or_init_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
) -> Result<CollegeState, AppError> {
    if let Some(json) = college_db::get_state_json_in_transaction(tx, player_id).await? {
        return Ok(serde_json::from_str(&json)?);
    }
    let state = CollegeState::initial()?;
    save_in_transaction(tx, player_id, &state).await?;
    Ok(state)
}

async fn save_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
    state: &CollegeState,
) -> Result<(), AppError> {
    let json = serde_json::to_string(state)?;
    college_db::save_state_json_in_transaction(tx, player_id, &json).await?;
    Ok(())
}

fn pick_recruit_actor(
    owned_ids: &BTreeSet<i32>,
    pending: &[CollegeCharacterState],
) -> &'static config::college_actor::CollegeActor {
    let actors = &config::configs::get().college_actor;
    let roll = rand::rng().random_range(0..1000);
    let rarity = if roll < 100 {
        3
    } else if roll < 450 {
        2
    } else {
        1
    };

    let filtered = actors
        .iter()
        .filter(|a| {
            a.rarity == rarity
                && (a.r#type != "unique"
                    || (!owned_ids.contains(&a.id) && pending.iter().all(|c| c.id != a.id)))
        })
        .collect::<Vec<_>>();
    if let Some(chosen) = filtered.choose(&mut rand::rng()) {
        return chosen;
    }

    let npcs = actors
        .iter()
        .filter(|a| a.r#type == "npc")
        .collect::<Vec<_>>();
    npcs.choose(&mut rand::rng())
        .copied()
        .unwrap_or(&actors.all()[0])
}
