use crate::error::AppError;
use rand::seq::IndexedRandom;
use serde::{Deserialize, Serialize};
use sonettobuf::{
    CollegeAreaExplorationProp, CollegeAttributeContainer, CollegeBag, CollegeBagItem,
    CollegeBuilding, CollegeBuildingBox, CollegeBuildingRecruitmentProp,
    CollegeBuildingRefinedProp, CollegeCharacter, CollegeCharacterBox, CollegeEntry,
    CollegeEventBox, CollegeMilestoneBox, CollegeMilestoneTheme, CollegePlayer, CollegePush,
    CollegePushs, CollegeScene, CollegeSceneProp, CollegeStatus, CollegeStatusBox, CollegeTask,
    CollegeTaskBox, CollegeWorldMap, CollegeWorldMapArea,
};
use std::collections::{BTreeMap, BTreeSet};

pub const INITIAL_STAGE_ID: i32 = 4030001;
pub const ITEM_AP: i32 = 4001001;
pub const ITEM_LOOKING_GLASS: i32 = 4002001;
pub const ITEM_SLEEPLESS_LAMP: i32 = 4002002;
pub const ITEM_SILVER_SPROUT: i32 = 4002003;
pub const ITEM_OBSERVER_EYE: i32 = 4003001;

pub const BUILDING_REFLECTUARY: i32 = 4010001;
pub const BUILDING_LIGHTDRAW: i32 = 4010002;
pub const BUILDING_VERNAL_HOUSE: i32 = 4010003;
pub const BUILDING_COMMONS: i32 = 4010004;
pub const BUILDING_ASHMERE: i32 = 4010005;
pub const BUILDING_REWARD: i32 = 4010006;

pub const STATUS_LOOKING_GLASS_UP: i32 = 403001;
pub const STATUS_SLEEPLESS_LAMP_UP: i32 = 403002;
pub const STATUS_SILVER_SPROUT_UP: i32 = 403003;
pub const STATUS_RECRUIT_COST_DOWN: i32 = 403004;
pub const STATUS_REROLL_COST_DOWN: i32 = 403005;

pub const TASK_STATE_ONGOING: i32 = 0;
pub const TASK_STATE_FINISHED: i32 = 1;

#[repr(i32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CollegePushType {
    SceneSync = 1,
    EndRound = 2,
    BuildingUpdate = 3,
    AreaUpdate = 4,
    CharacterUpdate = 5,
    TaskUpdate = 6,
    MilestoneUpdate = 7,
    EventUpdate = 8,
    StatusUpdate = 9,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeRefinedState {
    pub uid: i32,
    pub new_entry_ids: Vec<i32>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeCharacterState {
    pub uid: i32,
    pub id: i32,
    pub entries: Vec<(i32, bool)>,
    pub level: i32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeBuildingState {
    pub id: i32,
    pub level: i32,
    pub slot_character_uids: Vec<i32>,
    pub refined_prop: Option<CollegeRefinedState>,
    pub recruitment_candidates: Vec<CollegeCharacterState>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeAreaState {
    pub id: i32,
    pub slot_character_uids: Vec<i32>,
    pub progress: i32,
    pub remain_round: i32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeTaskState {
    pub id: i32,
    pub progress: i32,
    pub state: i32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeStatusState {
    pub uid: i32,
    pub id: i32,
    pub end_round: i32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeThemeState {
    pub id: i32,
    pub unlock_ids: BTreeSet<i32>,
    pub active_ids: BTreeSet<i32>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct CollegeMilestoneState {
    pub score: i32,
    pub gain_ids: BTreeSet<i32>,
    pub read_state_ids: BTreeSet<i32>,
    pub last_chain_ids: Vec<i32>,
    pub themes: BTreeMap<i32, CollegeThemeState>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CollegeState {
    pub stage: i32,
    pub round: i32,
    pub client_data: String,
    pub hotfix: Vec<String>,
    pub next_char_uid: i32,
    pub next_status_uid: i32,
    pub total_recruited: i32,
    pub items: BTreeMap<i32, i32>,
    pub buildings: BTreeMap<i32, CollegeBuildingState>,
    pub areas: BTreeMap<i32, CollegeAreaState>,
    pub characters: BTreeMap<i32, CollegeCharacterState>,
    pub tasks: BTreeMap<i32, CollegeTaskState>,
    pub events: Vec<i32>,
    pub statuses: Vec<CollegeStatusState>,
    pub milestone: CollegeMilestoneState,
}

impl CollegeCharacterState {
    pub fn to_proto(&self) -> CollegeCharacter {
        CollegeCharacter {
            uid: Some(self.uid),
            id: Some(self.id),
            entries: self
                .entries
                .iter()
                .map(|&(id, locked)| CollegeEntry {
                    id: Some(id),
                    locked: Some(locked),
                })
                .collect(),
            level: Some(self.level),
            attribute_container: Some(CollegeAttributeContainer::default()),
        }
    }
}

impl CollegeBuildingState {
    pub fn to_proto(&self) -> CollegeBuilding {
        CollegeBuilding {
            id: Some(self.id),
            level: Some(self.level),
            slot_character_uid: self.slot_character_uids.clone(),
            refined_prop: self
                .refined_prop
                .as_ref()
                .map(|prop| CollegeBuildingRefinedProp {
                    uid: Some(prop.uid),
                    new_entry_id: prop.new_entry_ids.clone(),
                }),
            recruitment_prop: (!self.recruitment_candidates.is_empty()).then(|| {
                CollegeBuildingRecruitmentProp {
                    characters: self
                        .recruitment_candidates
                        .iter()
                        .map(CollegeCharacterState::to_proto)
                        .collect(),
                }
            }),
            attribute_container: Some(CollegeAttributeContainer::default()),
        }
    }
}

impl CollegeAreaState {
    pub fn to_proto(&self) -> CollegeWorldMapArea {
        CollegeWorldMapArea {
            id: Some(self.id),
            slot_character_uid: self.slot_character_uids.clone(),
            exploration_prop: Some(CollegeAreaExplorationProp {
                progress: Some(self.progress),
                remain_round: Some(self.remain_round),
            }),
            attribute_container: Some(CollegeAttributeContainer::default()),
        }
    }
}

impl CollegeState {
    pub fn initial() -> Result<Self, AppError> {
        let tables = config::configs::get();
        let mut items = BTreeMap::new();
        for item in tables.college_item.iter() {
            items.insert(item.id, 0);
        }
        if let Some(init_items) = tables.college_const.get(17) {
            for (item_id, count) in parse_cost_pairs(&init_items.value)? {
                let max = item_max(item_id);
                items.insert(item_id, count.min(max));
            }
        }

        let mut buildings = BTreeMap::new();
        for b in tables.college_building.iter() {
            buildings.insert(
                b.id,
                CollegeBuildingState {
                    id: b.id,
                    level: if b.id == BUILDING_REWARD { 1 } else { 0 },
                    slot_character_uids: Vec::new(),
                    refined_prop: None,
                    recruitment_candidates: Vec::new(),
                },
            );
        }

        let mut areas = BTreeMap::new();
        for loc in tables.college_location.iter() {
            areas.insert(
                loc.id,
                CollegeAreaState {
                    id: loc.id,
                    slot_character_uids: Vec::new(),
                    progress: 0,
                    remain_round: loc.turns_per_step.max(1),
                },
            );
        }

        let mut next_char_uid = 1;
        let mut characters = BTreeMap::new();
        if let Some(init_chars) = tables.college_const.get(12) {
            for id_str in init_chars.value.split('#').filter(|s| !s.is_empty()) {
                let actor_id = id_str
                    .parse::<i32>()
                    .map_err(|_| AppError::InvalidRequest)?;
                let uid = next_char_uid;
                next_char_uid += 1;
                characters.insert(
                    uid,
                    CollegeCharacterState {
                        uid,
                        id: actor_id,
                        entries: vec![(roll_entry_id(1), false)],
                        level: 1,
                    },
                );
            }
        }

        let mut tasks = BTreeMap::new();
        for t in tables.college_task.iter() {
            if t.stage_id == INITIAL_STAGE_ID {
                tasks.insert(
                    t.id,
                    CollegeTaskState {
                        id: t.id,
                        progress: 0,
                        state: TASK_STATE_ONGOING,
                    },
                );
            }
        }

        let mut themes = BTreeMap::new();
        for theme in tables.college_story_theme.iter() {
            themes.insert(
                theme.id,
                CollegeThemeState {
                    id: theme.id,
                    unlock_ids: BTreeSet::new(),
                    active_ids: BTreeSet::new(),
                },
            );
        }
        for node in tables.college_story_node.iter() {
            if let Some(theme) = themes.get_mut(&node.theme_id) {
                theme.unlock_ids.insert(node.id);
            }
        }

        let total_recruited = characters.len() as i32;
        let mut state = Self {
            stage: INITIAL_STAGE_ID,
            round: 1,
            client_data: String::new(),
            hotfix: Vec::new(),
            next_char_uid,
            next_status_uid: 1,
            total_recruited,
            items,
            buildings,
            areas,
            characters,
            tasks,
            events: Vec::new(),
            statuses: Vec::new(),
            milestone: CollegeMilestoneState {
                score: 0,
                gain_ids: BTreeSet::new(),
                read_state_ids: BTreeSet::new(),
                last_chain_ids: Vec::new(),
                themes,
            },
        };
        state.evaluate_tasks()?;
        Ok(state)
    }

    pub fn to_proto(&self) -> CollegeScene {
        CollegeScene {
            prop: Some(self.scene_prop_proto()),
            building_box: Some(CollegeBuildingBox {
                buildings: self
                    .buildings
                    .values()
                    .map(CollegeBuildingState::to_proto)
                    .collect(),
            }),
            task_box: Some(CollegeTaskBox {
                tasks: self.tasks_proto(),
            }),
            bag: Some(CollegeBag {
                items: self.items_proto(),
            }),
            world_map: Some(CollegeWorldMap {
                areas: self
                    .areas
                    .values()
                    .map(CollegeAreaState::to_proto)
                    .collect(),
            }),
            milestone_box: Some(CollegeMilestoneBox {
                score: Some(self.milestone.score),
                gain_id: self.milestone.gain_ids.iter().copied().collect(),
                theme: self.themes_proto(),
                read_state_id: self.milestone.read_state_ids.iter().copied().collect(),
                last_chain_id: self.milestone.last_chain_ids.clone(),
            }),
            character_box: Some(CollegeCharacterBox {
                characters: self
                    .characters
                    .values()
                    .map(CollegeCharacterState::to_proto)
                    .collect(),
            }),
            event_box: Some(CollegeEventBox {
                event_id: self.events.clone(),
            }),
            player: Some(self.player_proto()),
        }
    }

    pub fn scene_prop_proto(&self) -> CollegeSceneProp {
        CollegeSceneProp {
            hotfix: self.hotfix.clone(),
            client_data: (!self.client_data.is_empty()).then(|| self.client_data.clone()),
            stage: Some(self.stage),
            round: Some(self.round),
        }
    }

    pub fn tasks_proto(&self) -> Vec<CollegeTask> {
        self.tasks
            .values()
            .map(|t| CollegeTask {
                id: Some(t.id),
                progress: Some(t.progress),
                state: Some(t.state),
            })
            .collect()
    }

    pub fn items_proto(&self) -> Vec<CollegeBagItem> {
        self.items
            .iter()
            .map(|(&id, &count)| CollegeBagItem {
                uid: Some(id),
                id: Some(id),
                count: Some(count),
            })
            .collect()
    }

    pub fn themes_proto(&self) -> Vec<CollegeMilestoneTheme> {
        self.milestone
            .themes
            .values()
            .map(|t| CollegeMilestoneTheme {
                id: Some(t.id),
                unlock_id: t.unlock_ids.iter().copied().collect(),
                active_id: t.active_ids.iter().copied().collect(),
            })
            .collect()
    }

    pub fn player_proto(&self) -> CollegePlayer {
        CollegePlayer {
            status_box: Some(CollegeStatusBox {
                statuses: self
                    .statuses
                    .iter()
                    .map(|s| CollegeStatus {
                        uid: Some(s.uid),
                        id: Some(s.id),
                        end_round: Some(s.end_round),
                    })
                    .collect(),
            }),
            attribute_container: Some(CollegeAttributeContainer::default()),
        }
    }

    pub fn full_sync_push(&self, push_type: CollegePushType) -> CollegePushs {
        CollegePushs {
            pushs: vec![CollegePush {
                r#type: Some(push_type as i32),
                int_params: Vec::new(),
                str_params: Vec::new(),
                building: self
                    .buildings
                    .values()
                    .map(CollegeBuildingState::to_proto)
                    .collect(),
                area: self
                    .areas
                    .values()
                    .map(CollegeAreaState::to_proto)
                    .collect(),
                task: self.tasks_proto(),
                character: self
                    .characters
                    .values()
                    .map(CollegeCharacterState::to_proto)
                    .collect(),
                item: self.items_proto(),
                prop: Some(self.scene_prop_proto()),
                status: self
                    .statuses
                    .iter()
                    .map(|s| CollegeStatus {
                        uid: Some(s.uid),
                        id: Some(s.id),
                        end_round: Some(s.end_round),
                    })
                    .collect(),
                event_box: Some(CollegeEventBox {
                    event_id: self.events.clone(),
                }),
                player: Some(self.player_proto()),
                theme: self.themes_proto(),
                scene: Some(self.to_proto()),
            }],
        }
    }

    pub fn has_status(&self, status_id: i32) -> bool {
        self.statuses
            .iter()
            .any(|s| s.id == status_id && s.end_round > self.round)
    }

    pub fn add_status(&mut self, status_id: i32, duration_rounds: i32) {
        let uid = self.next_status_uid;
        self.next_status_uid += 1;
        let end_round = self.round + duration_rounds;
        if let Some(existing) = self.statuses.iter_mut().find(|s| s.id == status_id) {
            existing.end_round = existing.end_round.max(end_round);
        } else {
            self.statuses.push(CollegeStatusState {
                uid,
                id: status_id,
                end_round,
            });
        }
    }

    pub fn add_bag_items(&mut self, grants: &[(i32, i32)]) {
        for &(item_id, amount) in grants {
            if amount <= 0 {
                continue;
            }
            let max = item_max(item_id);
            let entry = self.items.entry(item_id).or_insert(0);
            *entry = entry.saturating_add(amount).min(max);
        }
    }

    pub fn deduct_bag_items(&mut self, costs: &[(i32, i32)]) -> Result<(), AppError> {
        let mut totals = BTreeMap::<i32, i32>::new();
        for &(item_id, amount) in costs {
            if amount > 0 {
                *totals.entry(item_id).or_default() += amount;
            }
        }
        for (&item_id, &need) in &totals {
            if self.items.get(&item_id).copied().unwrap_or(0) < need {
                return Err(AppError::InsufficientItems);
            }
        }
        for (item_id, need) in totals {
            let entry = self.items.entry(item_id).or_insert(0);
            *entry -= need;
        }
        Ok(())
    }

    pub fn unassign_character(&mut self, uid: i32) {
        for b in self.buildings.values_mut() {
            b.slot_character_uids.retain(|id| *id != uid);
        }
        for a in self.areas.values_mut() {
            a.slot_character_uids.retain(|id| *id != uid);
        }
    }

    pub fn building_output_per_round(&self, item_id: i32) -> i32 {
        let tables = config::configs::get();
        let (building_id, base_per_lv, slot_per_lv, b_tag, l_tag, status_id) = match item_id {
            ITEM_LOOKING_GLASS => (
                BUILDING_REFLECTUARY,
                [0, 140, 280, 700],
                [0, 20, 40, 100],
                "b_mat1",
                "l_mat1",
                STATUS_LOOKING_GLASS_UP,
            ),
            ITEM_SLEEPLESS_LAMP => (
                BUILDING_LIGHTDRAW,
                [0, 70, 140, 350],
                [0, 10, 20, 50],
                "b_mat2",
                "l_mat2",
                STATUS_SLEEPLESS_LAMP_UP,
            ),
            ITEM_SILVER_SPROUT => (
                BUILDING_VERNAL_HOUSE,
                [0, 7, 14, 35],
                [0, 1, 2, 5],
                "b_mat3",
                "l_mat3",
                STATUS_SILVER_SPROUT_UP,
            ),
            _ => return 0,
        };

        let mut base = 0i32;
        let mut pct_bonus = 0i32;

        if let Some(b) = self.buildings.get(&building_id)
            && b.level > 0
        {
            let lv = (b.level as usize).min(3);
            let n = b.slot_character_uids.len() as i32;
            base += base_per_lv[lv] + slot_per_lv[lv] * n;
            for &uid in &b.slot_character_uids {
                pct_bonus += self.character_entry_pct(uid, b_tag);
            }
        }

        for area in self.areas.values() {
            let Some(loc) = tables.college_location.get(area.id) else {
                continue;
            };
            if loc.tags != l_tag || area.progress < loc.required_progress {
                continue;
            }
            let (loc_base, loc_per_slot) = match loc.id {
                4011001 => (140, 20),
                4011004 => (224, 32),
                4011002 => (70, 10),
                4011005 => (112, 16),
                4011003 => (7, 1),
                4011006 => (10, 2),
                _ => (0, 0),
            };
            let n = area.slot_character_uids.len() as i32;
            base += loc_base + loc_per_slot * n;
            for &uid in &area.slot_character_uids {
                pct_bonus += self.character_entry_pct(uid, l_tag);
            }
        }

        if self.has_status(status_id) {
            pct_bonus += 50;
        }
        (base * (100 + pct_bonus)) / 100
    }

    pub fn character_entry_pct(&self, uid: i32, tag: &str) -> i32 {
        let Some(ch) = self.characters.get(&uid) else {
            return 0;
        };
        let tables = config::configs::get();
        let mut total = 0i32;
        for &(entry_id, _) in &ch.entries {
            let Some(entry) = tables.college_entry.get(entry_id) else {
                continue;
            };
            if entry.tags != tag {
                continue;
            }
            total += match entry.id {
                4023101..=4023106 => 20,
                4023201..=4023206 => 40,
                4023301..=4023306 => 50,
                4023109 | 4023111 => 5,
                4023209 | 4023211 => 8,
                4023309 | 4023311 => 10,
                _ => 0,
            };
        }
        total
    }

    pub fn recruit_cost_discount_pct(&self) -> i32 {
        let mut pct = if self.has_status(STATUS_RECRUIT_COST_DOWN) {
            10
        } else {
            0
        };
        if let Some(b) = self.buildings.get(&BUILDING_COMMONS) {
            for &uid in &b.slot_character_uids {
                if let Some(ch) = self.characters.get(&uid) {
                    for &(entry_id, _) in &ch.entries {
                        pct += match entry_id {
                            4023109 => 5,
                            4023209 => 8,
                            4023309 => 10,
                            _ => 0,
                        };
                    }
                }
            }
        }
        pct.min(90)
    }

    pub fn reroll_cost_discount_pct(&self) -> i32 {
        let mut pct = if self.has_status(STATUS_REROLL_COST_DOWN) {
            10
        } else {
            0
        };
        if let Some(b) = self.buildings.get(&BUILDING_ASHMERE) {
            for &uid in &b.slot_character_uids {
                if let Some(ch) = self.characters.get(&uid) {
                    for &(entry_id, _) in &ch.entries {
                        pct += match entry_id {
                            4023111 => 5,
                            4023211 => 8,
                            4023311 => 10,
                            _ => 0,
                        };
                    }
                }
            }
        }
        pct.min(90)
    }

    pub fn evaluate_tasks(&mut self) -> Result<(), AppError> {
        let tables = config::configs::get();
        loop {
            let mut newly_completed_rewards = Vec::new();
            let current_stage = self.stage;
            let stage_task_ids = self.tasks.keys().copied().collect::<Vec<_>>();
            for task_id in stage_task_ids {
                let progress = self.compute_task_progress(task_id);
                let Some(cfg) = tables.college_task.get(task_id) else {
                    continue;
                };
                let capped = progress.min(cfg.max_progress);
                if let Some(task) = self.tasks.get_mut(&task_id) {
                    task.progress = capped;
                    if task.state == TASK_STATE_ONGOING && capped >= cfg.max_progress {
                        task.state = TASK_STATE_FINISHED;
                        if !cfg.reward.is_empty() {
                            newly_completed_rewards.extend(parse_cost_pairs(&cfg.reward)?);
                        }
                    }
                }
            }
            if !newly_completed_rewards.is_empty() {
                self.add_bag_items(&newly_completed_rewards);
            }

            let all_stage_finished = tables
                .college_task
                .iter()
                .filter(|t| t.stage_id == current_stage)
                .all(|t| {
                    self.tasks
                        .get(&t.id)
                        .is_some_and(|st| st.state == TASK_STATE_FINISHED)
                });
            let next_stage = tables
                .college_stage
                .get(current_stage)
                .map(|s| s.next_stage_id)
                .unwrap_or(0);
            if all_stage_finished && next_stage > 0 {
                self.stage = next_stage;
                for t in tables.college_task.iter() {
                    if t.stage_id == next_stage {
                        self.tasks.entry(t.id).or_insert(CollegeTaskState {
                            id: t.id,
                            progress: 0,
                            state: TASK_STATE_ONGOING,
                        });
                    }
                }
                continue;
            }
            break;
        }
        Ok(())
    }

    fn compute_task_progress(&self, task_id: i32) -> i32 {
        let b_level = |id: i32| self.buildings.get(&id).map(|b| b.level).unwrap_or(0);
        let loc_done = |id: i32| {
            let req = config::configs::get()
                .college_location
                .get(id)
                .map(|l| l.required_progress)
                .unwrap_or(100);
            let prog = self.areas.get(&id).map(|a| a.progress).unwrap_or(0);
            i32::from(prog >= req)
        };
        let recruited = self.total_recruited.max(self.characters.len() as i32);

        match task_id {
            4031001 => b_level(BUILDING_REFLECTUARY),
            4031002 => b_level(BUILDING_COMMONS),
            4031003 => recruited,
            4031004 => b_level(BUILDING_LIGHTDRAW),
            4031005 => loc_done(4011001),
            4031006 => b_level(BUILDING_REFLECTUARY),
            4031007 => b_level(BUILDING_LIGHTDRAW),
            4031008 => self.building_output_per_round(ITEM_SLEEPLESS_LAMP),
            4031009 => loc_done(4011002),
            4031010 => b_level(BUILDING_VERNAL_HOUSE),
            4031011 => b_level(BUILDING_COMMONS),
            4031012 => recruited,
            4031013 => loc_done(4011003),
            4031014 => b_level(BUILDING_ASHMERE),
            4031015 => b_level(BUILDING_VERNAL_HOUSE),
            4031016 => loc_done(4011004),
            4031017 => recruited,
            4031018 => b_level(BUILDING_REFLECTUARY),
            4031019 => b_level(BUILDING_ASHMERE),
            4031020 => loc_done(4011005),
            4031021 => self.building_output_per_round(ITEM_LOOKING_GLASS),
            4031022 => self.building_output_per_round(ITEM_SLEEPLESS_LAMP),
            4031023 => self.building_output_per_round(ITEM_SILVER_SPROUT),
            _ => 0,
        }
    }
}

pub fn item_max(item_id: i32) -> i32 {
    config::configs::get()
        .college_item
        .get(item_id)
        .map(|row| row.max)
        .filter(|m| *m > 0)
        .unwrap_or(99999)
}

pub fn parse_cost_pairs(raw: &str) -> Result<Vec<(i32, i32)>, AppError> {
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    let mut pairs = Vec::new();
    for part in raw.split('&').filter(|p| !p.is_empty()) {
        let (id_str, count_str) = part.split_once(':').ok_or(AppError::InvalidRequest)?;
        let id = id_str
            .parse::<i32>()
            .map_err(|_| AppError::InvalidRequest)?;
        let count = count_str
            .parse::<i32>()
            .map_err(|_| AppError::InvalidRequest)?;
        if count > 0 {
            pairs.push((id, count));
        }
    }
    Ok(pairs)
}

pub fn apply_discount(costs: &[(i32, i32)], discount_pct: i32) -> Vec<(i32, i32)> {
    costs
        .iter()
        .map(|&(id, count)| {
            let discounted = ((count * (100 - discount_pct)) / 100).max(1);
            (id, discounted)
        })
        .collect()
}

pub fn roll_entry_id(quality: i32) -> i32 {
    let pool = config::configs::get()
        .college_entry
        .iter()
        .filter(|row| row.quality == quality)
        .map(|row| row.id)
        .collect::<Vec<_>>();
    pool.choose(&mut rand::rng()).copied().unwrap_or(4023101)
}

pub fn roll_entry_for_pool(entry_pool: i32) -> i32 {
    use rand::Rng;
    let roll = rand::rng().random_range(0..100);
    let quality = match entry_pool {
        4024001 | 4024004 => {
            if roll < 20 {
                3
            } else if roll < 60 {
                2
            } else {
                1
            }
        }
        _ => {
            if roll < 10 {
                3
            } else if roll < 40 {
                2
            } else {
                1
            }
        }
    };
    roll_entry_id(quality)
}
