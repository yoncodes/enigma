// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FightQteSkillgroup {
    #[serde(rename = "activeId")]
    pub active_id: i32,
    #[serde(rename = "endId")]
    pub end_id: i32,
    #[serde(rename = "passiveId1")]
    pub passive_id1: i32,
    #[serde(rename = "passiveId2")]
    pub passive_id2: i32,
    #[serde(rename = "qteGoupId")]
    pub qte_goup_id: i32,
}
pub struct FightQteSkillgroupTable {
    records: Vec<FightQteSkillgroup>,
}

impl FightQteSkillgroupTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<FightQteSkillgroup> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[FightQteSkillgroup] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, FightQteSkillgroup> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}