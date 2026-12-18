// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity244Talent {
    pub branch: i32,
    #[serde(rename = "costItemId")]
    pub cost_item_id: String,
    pub desc: String,
    pub icon: String,
    pub name: String,
    #[serde(rename = "nodeId")]
    pub node_id: i32,
    #[serde(rename = "nodeIndex")]
    pub node_index: i32,
    #[serde(rename = "prevNodeId")]
    pub prev_node_id: i32,
    #[serde(rename = "skillId")]
    pub skill_id: i32,
    #[serde(rename = "teamCondition")]
    pub team_condition: String,
}
pub struct Activity244TalentTable {
    records: Vec<Activity244Talent>,
}

impl Activity244TalentTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity244Talent> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity244Talent] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity244Talent> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}