// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity244Character {
    #[serde(rename = "activeSkillId")]
    pub active_skill_id: String,
    #[serde(rename = "baseAtk")]
    pub base_atk: i32,
    #[serde(rename = "baseDef")]
    pub base_def: i32,
    #[serde(rename = "baseHeal")]
    pub base_heal: i32,
    #[serde(rename = "baseHp")]
    pub base_hp: i32,
    #[serde(rename = "characterId")]
    pub character_id: i32,
    #[serde(rename = "elementId")]
    pub element_id: i32,
    pub icon: String,
    pub image: String,
    #[serde(rename = "isTrial")]
    pub is_trial: i32,
    #[serde(rename = "levelTplId")]
    pub level_tpl_id: i32,
    pub mesh: String,
    pub name: String,
    #[serde(rename = "unlockType")]
    pub unlock_type: String,
}
pub struct Activity244CharacterTable {
    records: Vec<Activity244Character>,
}

impl Activity244CharacterTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity244Character> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity244Character] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity244Character> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}