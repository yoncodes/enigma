use std::collections::BTreeMap;

use crate::engine::{
    event::payload::{BattleEvent, HitEvent},
    manager::{
        buff::{
            BuffCommand, BuffConsume, BuffGrant, BuffRemove, BuffRemoveSelector, BuffSelector,
            DepletedBuff,
        },
        hp::HurtDamageFromType,
    },
    skill::{
        buff_act::registry::{self, BuffActKind},
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub(crate) fn accepts_defeating_hit(hit: &HitEvent) -> bool {
    hit.damage_from == HurtDamageFromType::Skill
}

pub fn rule_ops(
    managers: &crate::engine::manager::BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
    catalog: &SkillEffectCatalog,
    pool: &crate::engine::skill::target::TargetPool,
) -> Option<Vec<RuleOp>> {
    grants(
        managers,
        subscriber,
        event,
        catalog,
        pool,
        RecipientScope::Action,
    )
}

#[derive(Clone, Copy)]
pub(super) enum RecipientScope {
    Action,
    Primary,
}

fn grants(
    managers: &crate::engine::manager::BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
    catalog: &SkillEffectCatalog,
    pool: &crate::engine::skill::target::TargetPool,
    scope: RecipientScope,
) -> Option<Vec<RuleOp>> {
    let kind = registry::kind(subscriber.key.definition.opcode, &subscriber.act_type)?;
    let (target_uid, target_uids, is_attack) = match (kind, event) {
        (BuffActKind::AddToAttacker, BattleEvent::Hit(hit)) => {
            if hit.target_uid != subscriber.owner_uid
                || hit.damage_from != crate::engine::manager::hp::HurtDamageFromType::Skill
            {
                return Some(Vec::new());
            }
            (hit.source_uid, &[][..], true)
        }
        (_, BattleEvent::SkillAction(action)) => (
            action.target_uid,
            action.target_uids.as_slice(),
            action.is_attack,
        ),
        (_, BattleEvent::AllyAction(action)) => (
            action.target_uid,
            action.target_uids.as_slice(),
            catalog.is_attack(action.skill_id),
        ),
        (_, BattleEvent::Hit(hit)) => (hit.target_uid, &[][..], true),
        _ => return None,
    };
    if (target_uid == 0 && target_uids.is_empty()) || !supports_skill(subscriber, is_attack) {
        return Some(Vec::new());
    }
    let buff_ids = match kind {
        BuffActKind::AddToAttacker => subscriber.args.as_slice(),
        _ => subscriber.args.get(1..)?,
    };
    let positive_ids = buff_ids
        .iter()
        .copied()
        .filter(|&buff_id| buff_id > 0)
        .collect::<Vec<_>>();
    let marker_per_target = kind == BuffActKind::AddToTarget;
    let entries = if marker_per_target {
        positive_ids
            .into_iter()
            .map(|buff_id| (buff_id, 1))
            .collect::<Vec<_>>()
    } else {
        let mut counts = BTreeMap::new();
        for buff_id in positive_ids {
            *counts.entry(buff_id).or_insert(0) += 1;
        }
        counts.into_iter().collect()
    };
    let targets = match scope {
        RecipientScope::Primary if target_uid == 0 => &[],
        RecipientScope::Primary => std::slice::from_ref(&target_uid),
        RecipientScope::Action if target_uids.is_empty() => std::slice::from_ref(&target_uid),
        RecipientScope::Action => target_uids,
    };
    let targets = targets.iter().copied().filter(|&uid| {
        !is_attack || pool.source_is_attacker(uid) != pool.source_is_attacker(subscriber.owner_uid)
    });
    let marker_effect_type = (kind != BuffActKind::AddToAttacker)
        .then(|| {
            super::wire::find(subscriber.key.definition.opcode, &subscriber.act_type)
                .and_then(|wire| wire.markers(super::wire::WirePhase::Add).first())
                .copied()
        })
        .flatten();
    let mut ops = Vec::new();
    for target_uid in targets {
        let mut emitted_marker = false;
        for &(buff_id, layer) in &entries {
            let Some(command) = grant_command(subscriber, target_uid, buff_id, layer) else {
                continue;
            };
            if (!marker_per_target || !emitted_marker)
                && let Some(effect_type) = marker_effect_type
            {
                ops.push(RuleOp::BuffFeatureMarker(
                    crate::engine::manager::buff::BuffMarkerResult::new(
                        subscriber.owner_uid,
                        effect_type,
                        subscriber.buff_id,
                        subscriber.key.definition.opcode,
                    ),
                ));
                emitted_marker = true;
            }
            if kind == BuffActKind::AddToAttacker {
                ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(
                    BuffRemove {
                        origin: super::command_origin(subscriber)?,
                        target_uid,
                        selector: BuffRemoveSelector::ExactId(buff_id),
                    },
                ))));
            }
            ops.push(RuleOp::Command(BattleCommand::Buff(command)));
        }
    }
    if ops.is_empty() {
        return Some(Vec::new());
    }
    if consumes_effect_count(managers, subscriber) {
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::ConsumeAttackCharge(BuffConsume {
                origin: super::command_origin(subscriber)?,
                target_uid: subscriber.owner_uid,
                selector: BuffSelector::Uid(subscriber.buff_uid),
                amount: 1,
                depleted: DepletedBuff::Remove,
            }),
        )));
    }
    Some(ops)
}

pub(super) fn scoped_rule_ops(
    managers: &crate::engine::manager::BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
    catalog: &SkillEffectCatalog,
    pool: &crate::engine::skill::target::TargetPool,
    scope: RecipientScope,
) -> Option<Vec<super::BuffActRuleOp>> {
    let wrap = if registry::kind(subscriber.key.definition.opcode, &subscriber.act_type)
        == Some(BuffActKind::AddToTarget)
    {
        super::BuffActRuleOp::subscriber_from_applier
    } else {
        super::BuffActRuleOp::subscriber_from_owner
    };
    grants(managers, subscriber, event, catalog, pool, scope)
        .map(|ops| ops.into_iter().map(wrap).collect())
}

fn matches(subscriber: &BuffActSubscriber) -> bool {
    matches!(
        registry::kind(subscriber.key.definition.opcode, &subscriber.act_type),
        Some(
            BuffActKind::AddToAttacker | BuffActKind::AddToTarget | BuffActKind::AddToAttackTargets
        )
    )
}

fn consumes_effect_count(
    managers: &crate::engine::manager::BattleManagers,
    subscriber: &BuffActSubscriber,
) -> bool {
    registry::kind(subscriber.key.definition.opcode, &subscriber.act_type)
        == Some(BuffActKind::AddToAttackTargets)
        && managers.catalog().buff_has_effect_count(subscriber.buff_id)
}

fn grant_command(
    subscriber: &BuffActSubscriber,
    target_uid: i64,
    buff_id: i32,
    layer: i32,
) -> Option<BuffCommand> {
    let source_uid = match registry::kind(subscriber.key.definition.opcode, &subscriber.act_type) {
        Some(
            BuffActKind::AddToAttacker | BuffActKind::AddToTarget | BuffActKind::AddToAttackTargets,
        ) => subscriber.owner_uid,
        _ => subscriber.source_uid,
    };
    Some(BuffCommand::Grant(BuffGrant {
        origin: super::command_origin(subscriber)?,
        source_uid,
        target_uid,
        buff_id,
        amount: (layer > 1).then_some(layer),
        occurrences: 1,
        child_uid_reservations: 0,
    }))
}

pub fn supports_skill(subscriber: &BuffActSubscriber, is_attack: bool) -> bool {
    !matches(subscriber) || is_attack
}

#[cfg(test)]
mod tests;
