use crate::engine::{
    event::payload::{BattleEvent, BuffChangeEvent, BuffDepletion},
    manager::BattleManagers,
    manager::buff::{
        ActiveBuffFeature, BuffCommand, BuffConsume, BuffGrant, BuffGrantUidReservation,
        BuffManager, BuffRemove, BuffRemoveSelector, BuffSelector, DepletedBuff,
    },
    skill::{
        action::{SkillInvocation, SkillTarget},
        buff_act::BuffActRuleOp,
        condition::extra::ExtraSkillKind,
        rule::{
            RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn depleted_charge_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    use super::registry::BuffActKind;

    let BattleEvent::BuffRemoved(BuffChangeEvent {
        target_uid,
        buff_id,
        depleted_by: Some(depletion),
        ..
    }) = *event
    else {
        return Vec::new();
    };
    let attack_spend = match depletion {
        BuffDepletion::AttackCharge => true,
        BuffDepletion::Count(origin) => {
            origin.domain == RuleDomain::BuffAct
                && super::registry::find(origin.key.opcode, origin.key.type_name).is_some_and(
                    |definition| {
                        definition.kind == BuffActKind::CreateMaxHpAdditionalDamageAndRemove
                    },
                )
        }
    };
    if !attack_spend || managers.buff.has_buff_id_or_type(target_uid, buff_id) {
        return Vec::new();
    }

    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter_map(|feature| {
            if feature.owner_uid != target_uid
                || !feature.owner_alive
                || !super::is_kind(&feature, BuffActKind::MonitorContinueChannel)
                || feature.values.get(3) != Some(&buff_id)
            {
                return None;
            }
            let remove = BuffRemove {
                origin: super::feature_command_origin(&feature)?,
                target_uid,
                selector: BuffRemoveSelector::Uid(feature.buff_uid),
            };
            Some((
                feature,
                RuleOp::Command(BattleCommand::Buff(BuffCommand::EndChannel(remove))),
            ))
        })
        .collect()
}

pub fn rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !can_run(subscriber, &managers.buff) {
        return Some(Vec::new());
    }
    let action_target = match event {
        BattleEvent::AllyAction(action)
            if action.extra_skill_kind != ExtraSkillKind::Riposte.id()
                && pool.source_is_attacker(action.source_uid)
                    != pool.source_is_attacker(subscriber.owner_uid) =>
        {
            Some(action.source_uid)
        }
        BattleEvent::BuffsSettled(_) if !pool.field_enemies(subscriber.owner_uid).is_empty() => {
            None
        }
        _ => return Some(Vec::new()),
    };
    let casts = if action_target.is_some() {
        1
    } else {
        managers
            .buff
            .buff_id_or_type_amount(subscriber.owner_uid, *subscriber.args.first()?)
    };
    let plan = super::use_skill::linked(subscriber)?;
    let mut ops = Vec::new();
    for _ in 0..casts {
        if let Some(reservation) = reward_uid_reservation(subscriber) {
            ops.push(reservation);
        }
        let mut invocation = SkillInvocation::from(plan);
        if let Some(target_uid) = action_target {
            invocation.target = SkillTarget::Explicit(target_uid);
        }
        invocation.extra_skill_kind =
            Some(crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp);
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        invocation.channel_rate_buff = subscriber.args.get(3).copied();
        ops.push(RuleOp::Skill(invocation));
        ops.extend(after_skill(subscriber));
    }
    Some(ops)
}

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    Some(scope_rule_ops(rule_ops(managers, pool, subscriber, event)?))
}

fn scope_rule_ops(ops: Vec<RuleOp>) -> Vec<BuffActRuleOp> {
    ops.into_iter()
        .map(|op| {
            if matches!(op, RuleOp::Skill(_)) {
                BuffActRuleOp::subscriber_from_owner(op)
            } else {
                BuffActRuleOp {
                    group_with_siblings: false,
                    ..BuffActRuleOp::causing(op)
                }
            }
        })
        .collect()
}

// Reserve the reward grant UID before the child skill runs so the trailing
// after_skill grant keeps its pre-child UID; registry validation guarantees
// operand 4 is present and shipped reward buffs have no competing granters.
fn reward_uid_reservation(subscriber: &BuffActSubscriber) -> Option<RuleOp> {
    let origin = super::command_origin(subscriber)?;
    let reward_buff_id = *subscriber.args.get(3)?;
    Some(RuleOp::Command(BattleCommand::Buff(
        BuffCommand::ReserveGrantUid(BuffGrantUidReservation {
            origin,
            target_uid: subscriber.owner_uid,
            buff_id: reward_buff_id,
        }),
    )))
}

pub fn can_run(subscriber: &BuffActSubscriber, buffs: &BuffManager) -> bool {
    !super::subscriber_is_kind(
        subscriber,
        super::registry::BuffActKind::MonitorContinueChannel,
    ) || subscriber
        .args
        .first()
        .is_some_and(|lock_buff_id| buffs.has_buff_id_or_type(subscriber.owner_uid, *lock_buff_id))
}

pub fn after_skill(subscriber: &BuffActSubscriber) -> Vec<RuleOp> {
    if !super::subscriber_is_kind(
        subscriber,
        super::registry::BuffActKind::MonitorContinueChannel,
    ) {
        return Vec::new();
    }
    let (Some(origin), Some(&lock_buff_id), Some(&reward_buff_id)) = (
        super::command_origin(subscriber),
        subscriber.args.first(),
        subscriber.args.get(3),
    ) else {
        return Vec::new();
    };
    vec![
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
            origin,
            target_uid: subscriber.owner_uid,
            selector: BuffSelector::IdOrType(lock_buff_id),
            amount: 1,
            depleted: DepletedBuff::Remove,
        }))),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: subscriber.owner_uid,
            target_uid: subscriber.owner_uid,
            buff_id: reward_buff_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))),
    ]
}

#[cfg(test)]
mod tests;
