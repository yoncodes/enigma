// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecialexpiredItem {
    pub desc: String,
    pub effect: i32,
    #[serde(rename = "expireTime")]
    pub expire_time: String,
    #[serde(rename = "expireType")]
    pub expire_type: i32,
    #[serde(rename = "highQuality")]
    pub high_quality: i32,
    pub icon: String,
    pub id: i32,
    pub name: String,
    pub rare: i32,
    pub sources: String,
    #[serde(rename = "useDesc")]
    pub use_desc: String,
}
use std::collections::HashMap;

pub struct SpecialexpiredItemTable {
    records: Vec<SpecialexpiredItem>,
    by_id: HashMap<i32, usize>,
}

impl SpecialexpiredItemTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<SpecialexpiredItem> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&SpecialexpiredItem> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[SpecialexpiredItem] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, SpecialexpiredItem> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}