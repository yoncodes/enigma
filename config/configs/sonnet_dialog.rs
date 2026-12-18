// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SonnetDialog {
    pub desc: String,
    #[serde(rename = "elementId")]
    pub element_id: i32,
    pub index: i32,
}
pub struct SonnetDialogTable {
    records: Vec<SonnetDialog>,
}

impl SonnetDialogTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<SonnetDialog> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[SonnetDialog] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, SonnetDialog> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}