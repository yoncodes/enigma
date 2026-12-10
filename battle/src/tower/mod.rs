mod extra_rules;
mod fight;

pub use extra_rules::{ExtraRules, TowerRuleError};
pub(crate) use fight::system_plan_rules;
pub use fight::{apply_assist_boss, system_plan_talents};

#[cfg(test)]
mod tests;
