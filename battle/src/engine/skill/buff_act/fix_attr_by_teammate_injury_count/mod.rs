use crate::engine::{
    entity::attr::AttrId,
    event::payload::BattleEvent,
    manager::buff::{ActiveBuffFeature, BuffAccumulateActValue, BuffCommand, BuffManager},
    skill::{
        rule::{
            CommandOrigin,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accrue {
    origin: CommandOrigin,
    pub(crate) source_uid: i64,
    owner_uid: i64,
    buff_uid: i64,
}

impl Accrue {
    pub(crate) fn settlement(self, count: i32) -> Option<BuffCommand> {
        (count > 0).then_some(BuffCommand::AccumulateActValue(BuffAccumulateActValue {
            origin: self.origin,
            target_uid: self.owner_uid,
            buff_uid: self.buff_uid,
            act_id: self.origin.key.opcode,
            delta: count,
        }))
    }
}

pub fn tracker_rule_ops(
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let BattleEvent::SkillAction(action) = event else {
        return None;
    };
    if !super::subscriber_is_kind(
        subscriber,
        super::registry::BuffActKind::TeammateInjuryCount,
    ) {
        return Some(Vec::new());
    }
    Some(vec![RuleOp::Command(BattleCommand::ActionInjuryAccrual(
        Accrue {
            origin: super::command_origin(subscriber)?,
            source_uid: action.source_uid,
            owner_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
        },
    ))])
}

pub fn attribute_delta(
    feature: &ActiveBuffFeature,
    attr_id: AttrId,
    buffs: &BuffManager,
    include_trigger_history: bool,
) -> i32 {
    let [_, raw_attr, amount_per_injury, maximum] = feature.values.as_slice() else {
        return 0;
    };
    if AttrId::from_raw(*raw_attr) != Some(attr_id) {
        return 0;
    }

    (if include_trigger_history {
        buffs.buff_act_value(
            feature.owner_uid,
            super::registry::BuffActKind::TeammateInjuryCount,
        )
    } else {
        feature.amount
    })
    .saturating_mul(*amount_per_injury)
    .min(*maximum)
}

#[cfg(test)]
mod tests;
