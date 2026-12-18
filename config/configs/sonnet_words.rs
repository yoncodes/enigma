// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SonnetWords {
    pub coordinates: String,
    #[serde(rename = "dialogId")]
    pub dialog_id: i32,
    #[serde(rename = "elementId")]
    pub element_id: i32,
    pub id: i32,
    #[serde(rename = "noteCoordinates")]
    pub note_coordinates: String,
    pub words: String,
}
use std::collections::HashMap;

pub struct SonnetWordsTable {
    records: Vec<SonnetWords>,
    by_id: HashMap<i32, usize>,
}

impl SonnetWordsTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<SonnetWords> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&SonnetWords> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[SonnetWords] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, SonnetWords> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}