use std::collections::VecDeque;

use crate::engine::skill::rule::ConfiguredRuleKey;

use super::RoundDeterminism;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaidCardRankChoice {
    pub rule: ConfiguredRuleKey,
    pub producer_id: i32,
    pub owner_uid: i64,
    pub hand_index: usize,
    pub cost: i32,
    pub next_skill_id: i32,
}

impl RoundDeterminism {
    pub fn replace_paid_card_ranks(&mut self, ranks: impl IntoIterator<Item = PaidCardRankChoice>) {
        self.paid_card_ranks = ranks.into_iter().collect();
    }

    pub(crate) fn take_paid_card_ranks(
        &mut self,
        rule: ConfiguredRuleKey,
        producer_id: i32,
        owner_uid: i64,
    ) -> VecDeque<PaidCardRankChoice> {
        let mut ranks = VecDeque::new();
        self.paid_card_ranks.retain(|rank| {
            if (rank.rule, rank.producer_id, rank.owner_uid) == (rule, producer_id, owner_uid) {
                ranks.push_back(*rank);
                false
            } else {
                true
            }
        });
        ranks
    }
}
