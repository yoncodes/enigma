use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity234MilestoneBonus {
    #[serde(rename = "activityId")]
    pub activity_id: i32,
    #[serde(rename = "rewardId")]
    pub reward_id: i32,
    #[serde(rename = "coinNum")]
    pub coin_num: i32,
    pub bonus: String,
    #[serde(rename = "isBigReward")]
    pub is_big_reward: i32,
}

pub struct Activity234MilestoneBonusTable {
    records: Vec<Activity234MilestoneBonus>,
}

impl Activity234MilestoneBonusTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity234MilestoneBonus> = crate::load_rows(path)?;
        Ok(Self { records })
    }

    #[inline]
    pub fn all(&self) -> &[Activity234MilestoneBonus] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity234MilestoneBonus> {
        self.records.iter()
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}
