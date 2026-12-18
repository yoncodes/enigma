// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity245Turntable {
    #[serde(rename = "activityId")]
    pub activity_id: i32,
    #[serde(rename = "availableTime")]
    pub available_time: i32,
    pub id: i32,
    #[serde(rename = "isBigReward")]
    pub is_big_reward: i32,
    #[serde(rename = "isFirstBigReward")]
    pub is_first_big_reward: i32,
    #[serde(rename = "isSp")]
    pub is_sp: i32,
    #[serde(rename = "mainShowIcon")]
    pub main_show_icon: String,
    pub reward: String,
    pub sort: i32,
    #[serde(rename = "spMainIcon")]
    pub sp_main_icon: String,
    #[serde(rename = "spMainTitle")]
    pub sp_main_title: String,
    #[serde(rename = "spPanelIcon")]
    pub sp_panel_icon: String,
    #[serde(rename = "spPanelTitle")]
    pub sp_panel_title: String,
    pub weight: i32,
}
use std::collections::HashMap;

pub struct Activity245TurntableTable {
    records: Vec<Activity245Turntable>,
    by_id: HashMap<i32, usize>,
}

impl Activity245TurntableTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity245Turntable> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&Activity245Turntable> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[Activity245Turntable] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity245Turntable> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}