use crate::engine::skill::rule::ConfiguredRuleKey;

use super::RoundDeterminism;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomBuffChoice {
    pub rule: ConfiguredRuleKey,
    pub source_uid: i64,
    pub target_uid: i64,
    pub buff_ids: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopiedBuffChoice {
    pub buff_id: i32,
    pub duration: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomBuffCopyChoice {
    pub rule: ConfiguredRuleKey,
    pub source_uid: i64,
    pub target_uid: i64,
    pub buffs: Vec<CopiedBuffChoice>,
}

impl RoundDeterminism {
    pub fn replace_random_buff_pools(
        &mut self,
        choices: impl IntoIterator<Item = RandomBuffChoice>,
    ) {
        self.random_buff_pools = choices.into_iter().collect();
    }

    pub fn take_random_buff_pool(
        &mut self,
        rule: ConfiguredRuleKey,
        source_uid: i64,
        target_uid: i64,
        count: usize,
        candidates: &[i32],
    ) -> Option<Vec<i32>> {
        let index = self.random_buff_pools.iter().position(|choice| {
            choice.rule == rule
                && choice.source_uid == source_uid
                && choice.target_uid == target_uid
        })?;
        let choice = self.random_buff_pools.remove(index)?;
        (choice.buff_ids.len() == count
            && choice.buff_ids.iter().enumerate().all(|(index, id)| {
                candidates.contains(id) && !choice.buff_ids[..index].contains(id)
            }))
        .then_some(choice.buff_ids)
    }

    pub fn replace_random_buff_copies(
        &mut self,
        choices: impl IntoIterator<Item = RandomBuffCopyChoice>,
    ) {
        self.random_buff_copies = choices.into_iter().collect();
    }

    pub fn take_random_buff_copy(
        &mut self,
        rule: ConfiguredRuleKey,
        source_uid: i64,
        target_uid: i64,
        count: usize,
        candidates: &[(i32, Option<i32>)],
    ) -> Option<Vec<CopiedBuffChoice>> {
        let index = self.random_buff_copies.iter().position(|choice| {
            choice.rule == rule
                && choice.source_uid == source_uid
                && choice.target_uid == target_uid
        })?;
        let choice = self.random_buff_copies.remove(index)?;
        if choice.buffs.len() != count {
            return None;
        }
        let mut remaining = candidates.to_vec();
        for picked in &choice.buffs {
            let pos = remaining.iter().position(|(buff_id, duration)| {
                *buff_id == picked.buff_id
                    && picked
                        .duration
                        .is_none_or(|picked_duration| *duration == Some(picked_duration))
            })?;
            remaining.remove(pos);
        }
        Some(choice.buffs)
    }
}
