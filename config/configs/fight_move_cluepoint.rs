// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FightMoveCluepoint {
    pub cluepoint: String,
    #[serde(rename = "facetsId")]
    pub facets_id: i32,
    #[serde(rename = "heroId")]
    pub hero_id: i32,
}
pub struct FightMoveCluepointTable {
    records: Vec<FightMoveCluepoint>,
}

impl FightMoveCluepointTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<FightMoveCluepoint> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[FightMoveCluepoint] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, FightMoveCluepoint> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}