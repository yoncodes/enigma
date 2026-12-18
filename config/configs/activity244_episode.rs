// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity244Episode {
    pub bonus: String,
    #[serde(rename = "chapterId")]
    pub chapter_id: i32,
    #[serde(rename = "episodeImage")]
    pub episode_image: String,
    #[serde(rename = "firstBonus")]
    pub first_bonus: String,
    pub id: i32,
    #[serde(rename = "isHard")]
    pub is_hard: i32,
    #[serde(rename = "levelName")]
    pub level_name: String,
    #[serde(rename = "matchLevelId")]
    pub match_level_id: i32,
    #[serde(rename = "preEpisode")]
    pub pre_episode: i32,
    #[serde(rename = "recCareer")]
    pub rec_career: i32,
}
use std::collections::HashMap;

pub struct Activity244EpisodeTable {
    records: Vec<Activity244Episode>,
    by_id: HashMap<i32, usize>,
}

impl Activity244EpisodeTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity244Episode> = crate::load_rows(path)?;

        let mut by_id = HashMap::with_capacity(records.len());

        for (idx, record) in records.iter().enumerate() {
            by_id.insert(record.id, idx);
        }

        Ok(Self {
            records,
            by_id,
        })
    }

    #[inline]
    pub fn get(&self, id: i32) -> Option<&Activity244Episode> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[Activity244Episode] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity244Episode> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}