use crate::engine::{
    damage::DamageKind,
    event::payload::BattleEvent,
    manager::buff::{BuffCommand, BuffGrant},
    skill::{
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        target::EntityDamageType,
    },
};

use super::{
    BuffActFrameSource, BuffActRuleOp,
    registry::{ParsedBuffAct, RuntimeContext},
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [buff_id, base, damage_type, bonus]
        if *buff_id > 0 && *base > 0 && *bonus > 0
            && EntityDamageType::from_wire(*damage_type) == EntityDamageType::Mental
            && base.checked_add(*bonus).is_some())
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    RuleReferences {
        buffs: feature
            .args
            .first()
            .copied()
            .filter(|id| *id > 0)
            .into_iter()
            .collect(),
        ..Default::default()
    }
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let &[buff_id, base, _, bonus] = subscriber.args.as_slice() else {
        return None;
    };
    let BattleEvent::Hit(hit) = context.event? else {
        return None;
    };
    if !supports(&subscriber.args) {
        return None;
    }
    if hit.target_uid != subscriber.owner_uid || hit.resolved_damage <= 0 {
        return Some(Vec::new());
    }
    let amount = match hit.typed_attack {
        Some(DamageKind::Mental) => base.checked_add(bonus)?,
        Some(DamageKind::Reality) => base,
        _ => return Some(Vec::new()),
    };
    let op = RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
        origin: super::command_origin(subscriber)?,
        source_uid: subscriber.source_uid,
        target_uid: subscriber.source_uid,
        buff_id,
        amount: Some(amount),
        occurrences: 1,
        child_uid_reservations: 0,
    })));
    Some(vec![BuffActRuleOp {
        source: BuffActFrameSource::Applier,
        ..BuffActRuleOp::instance(op)
    }])
}

#[cfg(test)]
mod tests;
