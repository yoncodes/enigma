// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity246 {
    #[serde(rename = "activityId")]
    pub activity_id: i32,
    #[serde(rename = "cardId")]
    pub card_id: i32,
    pub cost: String,
}
pub struct Activity246Table {
    records: Vec<Activity246>,
}

impl Activity246Table {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity246> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity246] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity246> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}