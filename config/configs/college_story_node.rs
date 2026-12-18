// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollegeStoryNode {
    pub effect: String,
    pub id: i32,
    pub location: i32,
    #[serde(rename = "playConfig")]
    pub play_config: i32,
    #[serde(rename = "playFormat")]
    pub play_format: String,
    pub pos: String,
    #[serde(rename = "themeId")]
    pub theme_id: i32,
    pub title: String,
    #[serde(rename = "tracePoints")]
    pub trace_points: i32,
    #[serde(rename = "type")]
    pub r#type: i32,
    #[serde(rename = "unlockCost")]
    pub unlock_cost: String,
}
use std::collections::HashMap;

pub struct CollegeStoryNodeTable {
    records: Vec<CollegeStoryNode>,
    by_id: HashMap<i32, usize>,
}

impl CollegeStoryNodeTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<CollegeStoryNode> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&CollegeStoryNode> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[CollegeStoryNode] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, CollegeStoryNode> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}