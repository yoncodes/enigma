// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollegeActorGrowth {
    pub cost: String,
    #[serde(rename = "dismissReward")]
    pub dismiss_reward: String,
    #[serde(rename = "entryPool")]
    pub entry_pool: i32,
    pub id: i32,
    pub level: i32,
}
use std::collections::HashMap;

pub struct CollegeActorGrowthTable {
    records: Vec<CollegeActorGrowth>,
    by_id: HashMap<i32, usize>,
}

impl CollegeActorGrowthTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<CollegeActorGrowth> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&CollegeActorGrowth> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[CollegeActorGrowth] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, CollegeActorGrowth> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}