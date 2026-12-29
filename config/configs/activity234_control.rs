use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity234Control {
    #[serde(rename = "activityId")]
    pub activity_id: i32,
    pub times: i32,
    #[serde(rename = "magnificationCount")]
    pub magnification_count: i32,
    #[serde(rename = "magnificationRate")]
    pub magnification_rate: i32,
    #[serde(rename = "singleScoreLimit")]
    pub single_score_limit: i32,
}

pub struct Activity234ControlTable {
    records: Vec<Activity234Control>,
}

impl Activity234ControlTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity234Control> = crate::load_rows(path)?;
        Ok(Self { records })
    }

    #[inline]
    pub fn all(&self) -> &[Activity234Control] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity234Control> {
        self.records.iter()
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}
