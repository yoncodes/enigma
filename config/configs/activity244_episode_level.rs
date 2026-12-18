// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity244EpisodeLevel {
    #[serde(rename = "boardLayoutId")]
    pub board_layout_id: i32,
    #[serde(rename = "feverCost")]
    pub fever_cost: i32,
    #[serde(rename = "feverTime")]
    pub fever_time: i32,
    #[serde(rename = "gemTemplateId")]
    pub gem_template_id: i32,
    #[serde(rename = "gemTypeNum")]
    pub gem_type_num: i32,
    #[serde(rename = "levelGoal1")]
    pub level_goal1: String,
    #[serde(rename = "levelGoal2")]
    pub level_goal2: String,
    #[serde(rename = "levelGoal3")]
    pub level_goal3: String,
    #[serde(rename = "matchLevelId")]
    pub match_level_id: i32,
    #[serde(rename = "matchTime")]
    pub match_time: i32,
    #[serde(rename = "maxRound")]
    pub max_round: i32,
    #[serde(rename = "monsterId")]
    pub monster_id: String,
    #[serde(rename = "roleNum")]
    pub role_num: i32,
    #[serde(rename = "sceneUrl")]
    pub scene_url: String,
    #[serde(rename = "trialHeros")]
    pub trial_heros: String,
    #[serde(rename = "useTemp")]
    pub use_temp: i32,
}
pub struct Activity244EpisodeLevelTable {
    records: Vec<Activity244EpisodeLevel>,
}

impl Activity244EpisodeLevelTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity244EpisodeLevel> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity244EpisodeLevel] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity244EpisodeLevel> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}