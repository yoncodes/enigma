// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoreChargeConditional {
    #[serde(rename = "bigImg2")]
    pub big_img2: String,
    #[serde(rename = "bigImg3")]
    pub big_img3: String,
    pub bonus: String,
    #[serde(rename = "clientType")]
    pub client_type: i32,
    #[serde(rename = "conDesc")]
    pub con_desc: String,
    #[serde(rename = "goodsId")]
    pub goods_id: i32,
    pub id: i32,
    #[serde(rename = "idsStr")]
    pub ids_str: String,
    #[serde(rename = "listenerParam")]
    pub listener_param: String,
    #[serde(rename = "listenerType")]
    pub listener_type: String,
    #[serde(rename = "maxProgress")]
    pub max_progress: i32,
    pub order2: i32,
    #[serde(rename = "redDot")]
    pub red_dot: i32,
    #[serde(rename = "signInIdParam")]
    pub sign_in_id_param: String,
}
use std::collections::HashMap;

pub struct StoreChargeConditionalTable {
    records: Vec<StoreChargeConditional>,
    by_id: HashMap<i32, usize>,
}

impl StoreChargeConditionalTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<StoreChargeConditional> = crate::load_rows(path)?;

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
    pub fn get(&self, id: i32) -> Option<&StoreChargeConditional> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[StoreChargeConditional] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, StoreChargeConditional> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}