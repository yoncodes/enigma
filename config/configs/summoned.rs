// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summoned {
    #[serde(rename = "additionRule")]
    pub addition_rule: String,
    #[serde(rename = "aniEffect")]
    pub ani_effect: String,
    #[serde(rename = "closeAudio")]
    pub close_audio: i32,
    #[serde(rename = "closeEffect")]
    pub close_effect: String,
    #[serde(rename = "closeTime")]
    pub close_time: i32,
    #[serde(rename = "enterAudio")]
    pub enter_audio: i32,
    #[serde(rename = "enterEffect")]
    pub enter_effect: String,
    #[serde(rename = "enterTime")]
    pub enter_time: i32,
    pub group: i32,
    pub id: i32,
    #[serde(rename = "includeTypes")]
    pub include_types: String,
    #[serde(rename = "keyForEntiySummon")]
    pub key_for_entiy_summon: i32,
    pub level: i32,
    #[serde(rename = "loopEffect")]
    pub loop_effect: String,
    #[serde(rename = "maxLevel")]
    pub max_level: i32,
    pub skills: String,
    #[serde(rename = "stanceId")]
    pub stance_id: i32,
    #[serde(rename = "uniqueSkills")]
    pub unique_skills: String,
}
use std::collections::HashMap;

pub struct SummonedTable {
    records: Vec<Summoned>,
    by_id: HashMap<i32, usize>,
}

impl SummonedTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Summoned> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&Summoned> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[Summoned] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Summoned> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}