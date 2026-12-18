// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollegeStage {
    pub id: i32,
    #[serde(rename = "nextStageId")]
    pub next_stage_id: i32,
    pub title: String,
}
use std::collections::HashMap;

pub struct CollegeStageTable {
    records: Vec<CollegeStage>,
    by_id: HashMap<i32, usize>,
}

impl CollegeStageTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<CollegeStage> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&CollegeStage> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[CollegeStage] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, CollegeStage> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}