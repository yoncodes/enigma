// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollegeLocation {
    pub description: String,
    pub id: i32,
    #[serde(rename = "locationType")]
    pub location_type: String,
    pub name: String,
    pub param: String,
    pub pos: String,
    #[serde(rename = "progressPerStep")]
    pub progress_per_step: i32,
    #[serde(rename = "requiredProgress")]
    pub required_progress: i32,
    #[serde(rename = "skillIds")]
    pub skill_ids: String,
    pub slots: i32,
    pub tags: String,
    #[serde(rename = "turnsPerStep")]
    pub turns_per_step: i32,
}
use std::collections::HashMap;

pub struct CollegeLocationTable {
    records: Vec<CollegeLocation>,
    by_id: HashMap<i32, usize>,
}

impl CollegeLocationTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<CollegeLocation> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&CollegeLocation> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[CollegeLocation] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, CollegeLocation> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}