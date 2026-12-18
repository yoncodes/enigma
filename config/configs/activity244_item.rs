// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity244Item {
    pub desc: String,
    pub icon: String,
    #[serde(rename = "itemId")]
    pub item_id: i32,
    #[serde(rename = "itemType")]
    pub item_type: String,
    #[serde(rename = "maxNum")]
    pub max_num: i32,
    pub name: String,
    pub quality: i32,
}
pub struct Activity244ItemTable {
    records: Vec<Activity244Item>,
}

impl Activity244ItemTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity244Item> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity244Item] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity244Item> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}