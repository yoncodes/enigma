// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollegeBuildingLevel {
    #[serde(rename = "buildingAsset")]
    pub building_asset: i32,
    pub description: String,
    pub id: i32,
    pub level: i32,
    pub param: String,
    #[serde(rename = "skillIds")]
    pub skill_ids: String,
    pub slots: i32,
    #[serde(rename = "upgradeCost")]
    pub upgrade_cost: String,
}
use std::collections::HashMap;

pub struct CollegeBuildingLevelTable {
    records: Vec<CollegeBuildingLevel>,
    by_id: HashMap<i32, usize>,
}

impl CollegeBuildingLevelTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<CollegeBuildingLevel> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&CollegeBuildingLevel> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[CollegeBuildingLevel] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, CollegeBuildingLevel> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}