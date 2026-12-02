use sonettobuf::BuffInfo;

use crate::engine::{
    damage::DamageKind,
    entity::attr::AttrId,
    event::payload::BattleEvent,
    manager::buff::{BuffAccrueAttackAttribute, BuffCommand},
    skill::{
        rule::output::{BattleCommand, RuleOp},
        target::EntityDamageType,
    },
};

use super::{BuffActFrameSource, BuffActRuleOp, registry::RuntimeContext};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [attr, 0, damage_type, step, cap]
        if AttrId::from_raw(*attr) == Some(AttrId::MentalDef)
            && EntityDamageType::from_wire(*damage_type) == EntityDamageType::Mental
            && *step < 0 && *cap > 0 && step.checked_mul(*cap).is_some())
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let [_, _, _, step, cap] = subscriber.args.as_slice() else {
        return None;
    };
    let BattleEvent::Hit(hit) = context.event? else {
        return None;
    };
    if !supports(&subscriber.args) {
        return None;
    }
    if hit.target_uid != subscriber.owner_uid
        || !subscriber.owner_alive
        || hit.resolved_damage <= 0
        || hit.typed_attack != Some(DamageKind::Mental)
    {
        return Some(Vec::new());
    }
    let op = RuleOp::Command(BattleCommand::Buff(BuffCommand::AccrueAttackAttribute(
        BuffAccrueAttackAttribute {
            origin: super::command_origin(subscriber)?,
            target_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            act_id: subscriber.key.definition.opcode,
            step: *step,
            minimum: step.checked_mul(*cap)?,
        },
    )));
    Some(vec![BuffActRuleOp {
        source: BuffActFrameSource::Applier,
        ..BuffActRuleOp::instance(op)
    }])
}

pub(crate) fn attribute_delta(values: &[i32], buff: &BuffInfo, attr: AttrId) -> i32 {
    let [act_id, raw_attr, ..] = values else {
        return 0;
    };
    if *raw_attr != attr.id() {
        return 0;
    }
    buff.act_info
        .iter()
        .find(|info| info.act_id == Some(*act_id))
        .and_then(|info| info.str_param.as_deref()?.parse().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
