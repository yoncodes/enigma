// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollegeEvent {
    #[serde(rename = "artAsset")]
    pub art_asset: String,
    pub body: String,
    pub id: i32,
    #[serde(rename = "optionIds")]
    pub option_ids: String,
    pub title: String,
}
use std::collections::HashMap;

pub struct CollegeEventTable {
    records: Vec<CollegeEvent>,
    by_id: HashMap<i32, usize>,
}

impl CollegeEventTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<CollegeEvent> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&CollegeEvent> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[CollegeEvent] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, CollegeEvent> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}