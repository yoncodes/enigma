// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity246Card {
    #[serde(rename = "cardId")]
    pub card_id: i32,
    pub column: i32,
    #[serde(rename = "finalReward")]
    pub final_reward: String,
    pub reward: String,
    pub row: i32,
}
pub struct Activity246CardTable {
    records: Vec<Activity246Card>,
}

impl Activity246CardTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity246Card> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity246Card] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity246Card> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}