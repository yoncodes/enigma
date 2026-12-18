// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity245 {
    #[serde(rename = "activityId")]
    pub activity_id: i32,
    pub cost: i32,
    #[serde(rename = "dailyTicket")]
    pub daily_ticket: i32,
    #[serde(rename = "firstTicket")]
    pub first_ticket: i32,
    #[serde(rename = "loginActivityId")]
    pub login_activity_id: i32,
    #[serde(rename = "ticketId")]
    pub ticket_id: i32,
    #[serde(rename = "ticketLimit")]
    pub ticket_limit: i32,
}
pub struct Activity245Table {
    records: Vec<Activity245>,
}

impl Activity245Table {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<Activity245> = crate::load_rows(path)?;

        Ok(Self {
            records,
        })
    }

    #[inline]
    pub fn all(&self) -> &[Activity245] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, Activity245> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}