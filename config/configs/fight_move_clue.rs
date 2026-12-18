// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FightMoveClue {
    #[serde(rename = "clueId")]
    pub clue_id: i32,
    #[serde(rename = "facetsId")]
    pub facets_id: i32,
    #[serde(rename = "heroId")]
    pub hero_id: i32,
}
pub struct FightMoveClueTable {
    records: Vec<FightMoveClue>,
}

impl FightMoveClueTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<FightMoveClue> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[FightMoveClue] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, FightMoveClue> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}