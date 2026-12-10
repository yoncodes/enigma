// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AtomicTalent {
    #[serde(rename = "branchId")]
    pub branch_id: i32,
    pub cost: String,
    pub desc: String,
    #[serde(rename = "descType")]
    pub desc_type: i32,
    pub effect: String,
    pub icon: String,
    pub id: i32,
    pub mark: bool,
    pub name: String,
    pub pic: String,
    pub point: String,
    #[serde(rename = "preNodes")]
    pub pre_nodes: String,
    #[serde(rename = "skillDesc")]
    pub skill_desc: String,
}
use std::collections::HashMap;

pub struct AtomicTalentTable {
    records: Vec<AtomicTalent>,
    by_id: HashMap<i32, usize>,
}

impl AtomicTalentTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<AtomicTalent> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&AtomicTalent> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[AtomicTalent] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, AtomicTalent> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}