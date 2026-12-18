// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity246Reward {
    pub area: i32,
    pub reward: String,
    #[serde(rename = "rewardId")]
    pub reward_id: i32,
    pub rewardicon: String,
    #[serde(rename = "type")]
    pub r#type: i32,
}
pub struct Activity246RewardTable {
    records: Vec<Activity246Reward>,
}

impl Activity246RewardTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity246Reward> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity246Reward] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity246Reward> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}