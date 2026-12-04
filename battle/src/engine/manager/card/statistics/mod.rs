use super::CardManager;

const SKILL_COUNT_BUCKETS: u32 = 16;

impl CardManager {
    pub(crate) fn record_assist_use(&mut self, owner_uid: i64, skill_id: i32) {
        self.played_history
            .entry(owner_uid)
            .or_default()
            .push(skill_id);
    }

    pub fn played_skill_counts(&self, owner_uid: i64) -> Vec<(i32, i32)> {
        let mut counts = Vec::<(i32, i32)>::new();
        for skill_id in self.played_history.get(&owner_uid).into_iter().flatten() {
            if let Some((_, count)) = counts.iter_mut().find(|(id, _)| id == skill_id) {
                *count += 1;
            } else {
                counts.push((*skill_id, 1));
            }
        }
        counts.sort_by_key(|&(skill_id, _)| {
            let hash = skill_id as u32;
            (hash ^ (hash >> 16)) & (SKILL_COUNT_BUCKETS - 1)
        });
        counts
    }
}

#[cfg(test)]
mod tests;
