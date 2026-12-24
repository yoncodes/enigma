#[cfg(test)]
pub mod catalog;
pub mod output;
pub mod ownership;
pub mod route;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DefinitionKey {
    pub opcode: i32,
    pub type_name: &'static str,
}

/// Stable identity of one configured rule occurrence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConfiguredRuleKey {
    pub effect_id: i32,
    pub slot: u8,
    pub definition: DefinitionKey,
}

impl ConfiguredRuleKey {
    pub const fn new(effect_id: i32, slot: u8, definition: DefinitionKey) -> Self {
        Self {
            effect_id,
            slot,
            definition,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RuleDomain {
    Skill,
    Behavior,
    Condition,
    BuffAct,
    EffectTime,
    Lifecycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SetupStage {
    BattleStart,
    EnterFight,
    RoundStartCondition,
    RoundStart,
    OpeningRoundStart,
    RoundStartLate,
    RoundTransitionStart,
    EnterBattleStatic,
    DefenderEntryActivation,
    Unconditional,
    OpeningBuffGate,
    OpeningSync,
    BuffGate,
    BuffSync,
    DefenderArraySync,
    CardSetup,
    GeneratedCard,
    AfterRoundStart,
}

pub mod setup_priority {
    pub const DEFAULT: i32 = 0;
    pub const ROUND_START_CHANNEL_CLOCK: i32 = -3;
    pub const OPENING_TUNING: i32 = -2;
    pub const EARLY_ROUND_START: i32 = -1;
    pub const ROUND_START_SKILL: i32 = 1;
    pub const ROUND_START_BUFF_ACT: i32 = 2;
    pub const ROUND_START_POST_SYNC: i32 = 3;
    pub const ROUND_START_THRESHOLD: i32 = 4;
    pub const ROUND_START_POST_SYNC_FOLLOWUP: i32 = 5;
    pub const ROUND_START_INTERVAL: i32 = 6;
    pub const AFTER_ROUND_START_SETTLEMENT: i32 = 1;
    pub const CONDITION_ACTION_PHASE_PREP: i32 = 99;
    pub const CONDITION_OPENING: i32 = 100;
    pub const CONDITION_ACTOR_DURATION: i32 = 101;
    pub const CONDITION_BEFORE_DURATION: i32 = 102;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RuleDescriptor {
    pub domain: RuleDomain,
    pub key: DefinitionKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CommandOrigin {
    pub domain: RuleDomain,
    pub key: DefinitionKey,
}

impl From<RuleDescriptor> for CommandOrigin {
    fn from(value: RuleDescriptor) -> Self {
        Self {
            domain: value.domain,
            key: value.key,
        }
    }
}

impl RuleDescriptor {
    pub const fn new(domain: RuleDomain, key: DefinitionKey) -> Self {
        Self { domain, key }
    }
}

impl DefinitionKey {
    pub const fn new(opcode: i32, type_name: &'static str) -> Self {
        Self { opcode, type_name }
    }

    pub fn matches(&self, opcode: i32, type_name: &str) -> bool {
        self.opcode == opcode && self.type_name == type_name
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleReferences {
    pub skills: Vec<i32>,
    pub buffs: Vec<i32>,
    pub models: Vec<i32>,
    pub summons: Vec<i32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definition_key_requires_opcode_and_type() {
        let key = DefinitionKey::new(20002, "AddExPoint");

        assert!(key.matches(20002, "AddExPoint"));
        assert!(!key.matches(30001, "AddExPoint"));
        assert!(!key.matches(20002, "DelExPoint"));
    }
}
