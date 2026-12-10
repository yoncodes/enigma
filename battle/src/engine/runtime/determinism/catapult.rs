use crate::engine::skill::rule::ConfiguredRuleKey;

use super::RoundDeterminism;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatapultChoice {
    pub rule: ConfiguredRuleKey,
    pub source_uid: i64,
    pub initial_target: i64,
    pub hops: Vec<i64>,
}

impl RoundDeterminism {
    pub(crate) fn replace_catapult_choices(&mut self, choices: Vec<CatapultChoice>) {
        self.catapult_choices = choices;
    }

    pub(crate) fn take_catapult_choice(
        &mut self,
        rule: ConfiguredRuleKey,
        source_uid: i64,
        initial_target: i64,
    ) -> Option<Vec<i64>> {
        let index = self.catapult_choices.iter().position(|choice| {
            choice.rule == rule
                && choice.source_uid == source_uid
                && choice.initial_target == initial_target
        })?;
        Some(self.catapult_choices.remove(index).hops)
    }
}
