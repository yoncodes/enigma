use crate::engine::skill::rule::output::{EffectMarker, RuleOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerActionKind {
    Prompt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerAction {
    pub action_id: i32,
    pub kind: TriggerActionKind,
}

impl TriggerAction {
    pub fn effect_marker(self) -> EffectMarker {
        EffectMarker::new(
            super::rules::DEFENDER_SIDE_UID,
            sonettobuf::effect_type_enum::EffectType::Trigger as i32,
            self.action_id,
            0,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaveStartAction {
    pub trigger_id: i32,
    pub action_id: i32,
    pub kind: TriggerActionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundStartAction {
    pub trigger_id: i32,
    pub action_id: i32,
    pub kind: TriggerActionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetBuffTrigger {
    pub trigger_id: i32,
    pub target_model: i32,
    pub buff_id: i32,
    pub required_layers: i32,
    pub limit: i32,
    pub limit_one_turn: i32,
    pub actions: Vec<TriggerAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BattleTriggerError {
    InvalidWave { trigger_id: i32, value: String },
    InvalidRound { trigger_id: i32, value: String },
    InvalidTargetModel { trigger_id: i32, value: String },
    InvalidBuffId { trigger_id: i32, value: String },
    InvalidRequiredLayers { trigger_id: i32, value: String },
    InvalidActionId { trigger_id: i32, value: String },
    MissingAction { trigger_id: i32, action_id: i32 },
    InvalidPromptId { action_id: i32, value: String },
    MissingPrompt { action_id: i32, prompt_id: i32 },
}

impl std::fmt::Display for BattleTriggerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for BattleTriggerError {}

impl WaveStartAction {
    pub fn rule_op(self) -> RuleOp {
        RuleOp::EffectMarker(
            TriggerAction {
                action_id: self.action_id,
                kind: self.kind,
            }
            .effect_marker(),
        )
    }
}

impl RoundStartAction {
    pub fn rule_op(self) -> RuleOp {
        RuleOp::EffectMarker(
            TriggerAction {
                action_id: self.action_id,
                kind: self.kind,
            }
            .effect_marker(),
        )
    }
}

#[cfg(test)]
pub fn wave_start_actions(
    db: &config::configs::GameDB,
    battle_id: i32,
    wave: i32,
) -> Result<Vec<WaveStartAction>, BattleTriggerError> {
    crate::catalog::configured_wave_start_actions(db, battle_id, wave)
}

#[cfg(test)]
pub fn round_start_actions(
    db: &config::configs::GameDB,
    battle_id: i32,
    round: i32,
) -> Result<Vec<RoundStartAction>, BattleTriggerError> {
    crate::catalog::configured_round_start_actions(db, battle_id, round)
}

#[cfg(test)]
pub fn get_buff_triggers(
    db: &config::configs::GameDB,
    battle_id: i32,
) -> Result<Vec<GetBuffTrigger>, BattleTriggerError> {
    crate::catalog::configured_get_buff_triggers(db, battle_id)
}

#[cfg(test)]
mod tests;
