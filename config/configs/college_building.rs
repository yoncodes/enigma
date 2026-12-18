// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollegeBuilding {
    #[serde(rename = "assetPath")]
    pub asset_path: String,
    #[serde(rename = "buildingType")]
    pub building_type: String,
    #[serde(rename = "chessPos")]
    pub chess_pos: String,
    pub id: i32,
    pub name: String,
    pub param: String,
    pub pos: String,
    #[serde(rename = "posOffset")]
    pub pos_offset: String,
    pub rotation: String,
    pub tags: String,
}
use std::collections::HashMap;

pub struct CollegeBuildingTable {
    records: Vec<CollegeBuilding>,
    by_id: HashMap<i32, usize>,
}

impl CollegeBuildingTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<CollegeBuilding> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&CollegeBuilding> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[CollegeBuilding] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, CollegeBuilding> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}