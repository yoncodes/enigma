// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity244Chapter {
    #[serde(rename = "chapterImage")]
    pub chapter_image: String,
    #[serde(rename = "chapterName")]
    pub chapter_name: String,
    pub id: i32,
    #[serde(rename = "levelType")]
    pub level_type: i32,
    #[serde(rename = "sortIndex")]
    pub sort_index: i32,
    pub unlock: String,
}
use std::collections::HashMap;

pub struct Activity244ChapterTable {
    records: Vec<Activity244Chapter>,
    by_id: HashMap<i32, usize>,
}

impl Activity244ChapterTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity244Chapter> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&Activity244Chapter> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[Activity244Chapter] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity244Chapter> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}