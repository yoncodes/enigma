use crate::engine::{
    event::payload::{BattleEvent, BuffFeatureTriggeredEvent},
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffConsume, BuffManager, BuffSelector, DepletedBuff},
    },
    skill::{
        action::{SkillActionEvent, SkillPhase},
        rule::{CommandOrigin, DefinitionKey, RuleDomain, output::RuleOp},
        subscriber::BuffActSubscriber,
    },
};

use super::{
    BuffActRuleOp,
    add_to_target::RecipientScope,
    registry::{BuffActKind, RuntimeContext},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AttackChargeSettlement {
    pub owner_uid: i64,
    pub source_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub key: DefinitionKey,
    pub command: BuffCommand,
}

pub(crate) fn add_to_target(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let event = context.event?;
    let recipients = target_scope(context.managers, subscriber);
    super::add_to_target::scoped_rule_ops(
        context.managers,
        subscriber,
        event,
        context.catalog,
        context.pool,
        recipients,
    )
}

pub(crate) fn before_attack_add_to_target(
    context: &mut RuntimeContext<'_>,
) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let event = context.event?;
    if let BattleEvent::SkillAction(action) = event {
        if !action.is_attack {
            return Some(Vec::new());
        }
        let scope = target_scope(context.managers, subscriber);
        let raw_targets = match scope {
            RecipientScope::Primary if action.target_uid == 0 => &[][..],
            RecipientScope::Primary => std::slice::from_ref(&action.target_uid),
            RecipientScope::Action if action.target_uids.is_empty() => {
                std::slice::from_ref(&action.target_uid)
            }
            RecipientScope::Action => action.target_uids.as_slice(),
        };
        let buff_ids = subscriber.args.get(1..)?;
        let has_effective_grant = raw_targets
            .iter()
            .copied()
            .filter(|&uid| {
                uid != 0
                    && context.pool.source_is_attacker(uid)
                        != context.pool.source_is_attacker(subscriber.owner_uid)
            })
            .any(|target_uid| {
                buff_ids.iter().copied().any(|buff_id| {
                    buff_id > 0
                        && !context
                            .managers
                            .buff
                            .is_no_op_exclusion_carrier(target_uid, buff_id)
                })
            });
        if !has_effective_grant {
            return Some(Vec::new());
        }
    }
    add_to_target(context)
}

fn target_scope(managers: &BattleManagers, subscriber: &BuffActSubscriber) -> RecipientScope {
    let counted = managers.catalog().buff_has_effect_count(subscriber.buff_id)
        && managers.buff.buff_has_act(
            subscriber.owner_uid,
            subscriber.buff_uid,
            BuffActKind::Bullet,
        );
    recipients(managers, subscriber, counted)
}

pub(crate) fn counted_attack_charge_settlements(
    managers: &BattleManagers,
    action: &SkillActionEvent,
) -> Vec<AttackChargeSettlement> {
    if action.phase != SkillPhase::HitPassives
        || !action.is_attack
        || managers.hp.current(action.source_uid) <= 0
    {
        return Vec::new();
    }
    managers
        .buff
        .active_for(action.source_uid)
        .filter_map(|buff| {
            let buff_uid = buff.uid?;
            let buff_id = buff.buff_id?;
            if buff.count.unwrap_or_default() <= 0
                || !managers.catalog().buff_has_effect_count(buff_id)
                || !managers
                    .buff
                    .buff_has_act(action.source_uid, buff_uid, BuffActKind::Bullet)
                || !(managers.buff.buff_has_act(
                    action.source_uid,
                    buff_uid,
                    BuffActKind::AddToTarget,
                ) || managers.buff.buff_has_act(
                    action.source_uid,
                    buff_uid,
                    BuffActKind::DamageExtraWithSkill,
                ) || managers.buff.buff_has_act(
                    action.source_uid,
                    buff_uid,
                    BuffActKind::AttrOnlyCalDamageInExtra,
                ))
            {
                return None;
            }
            let key = managers
                .buff
                .definition_features(buff_id)
                .into_iter()
                .find_map(|feature| {
                    let act_id = feature.act_id()?;
                    super::registry::find(act_id, &feature.act_type)
                        .filter(|definition| definition.kind == BuffActKind::Bullet)
                        .map(|definition| definition.key)
                })?;
            let source_uid = buff
                .from_uid
                .filter(|&uid| uid != 0)
                .unwrap_or(action.source_uid);
            Some(AttackChargeSettlement {
                owner_uid: action.source_uid,
                source_uid,
                buff_uid,
                buff_id,
                key,
                command: BuffCommand::ConsumeAttackCharge(BuffConsume {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key,
                    },
                    target_uid: action.source_uid,
                    selector: BuffSelector::Uid(buff_uid),
                    amount: 1,
                    depleted: DepletedBuff::Remove,
                }),
            })
        })
        .collect()
}

fn recipients(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    counted: bool,
) -> RecipientScope {
    // A single after-attack grant can select the main target without a bullet charge.
    // Counted compound bullets and before-attack carriers have their own scope rules.
    if !counted
        && subscriber.key.definition.matches(503, "AddToTarget")
        && matches!(subscriber.args.as_slice(), [1, _])
    {
        return RecipientScope::Primary;
    }
    if counted
        && matches!(subscriber.args.as_slice(), [1, _])
        && managers
            .catalog()
            .buff_feature_rows(subscriber.buff_id)
            .len()
            == 2
        && matches!(managers.buff.definition_features(subscriber.buff_id).as_slice(), [grant, charge]
            if grant.act_id() == Some(subscriber.key.definition.opcode)
                && grant.act_type == subscriber.act_type
                && super::is_kind(charge, BuffActKind::Bullet))
    {
        RecipientScope::Primary
    } else {
        RecipientScope::Action
    }
}

pub(crate) fn reaction(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let event = context.event?;
    rule_ops(subscriber, event).map(|ops| {
        ops.into_iter()
            .map(BuffActRuleOp::subscriber_from_applier)
            .collect()
    })
}

pub(crate) fn retains_final_charge(buffs: &BuffManager, owner_uid: i64, buff_uid: i64) -> bool {
    buffs.has_buff_act_kind(owner_uid, BuffActKind::LockBulletCountDecr)
        && buffs.buff_has_act(owner_uid, buff_uid, BuffActKind::Bullet)
        && buffs
            .snapshot(owner_uid, buff_uid)
            .is_some_and(|buff| buff.count == Some(1))
}

pub fn rule_ops(subscriber: &BuffActSubscriber, event: &BattleEvent) -> Option<Vec<RuleOp>> {
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    match event {
        BattleEvent::SkillAction(action)
            if action.source_uid == subscriber.owner_uid && action.is_attack =>
        {
            Some(vec![RuleOp::Publish(BattleEvent::BuffFeatureTriggered(
                BuffFeatureTriggeredEvent {
                    action_skill_id: action.skill_id,
                    owner_uid: subscriber.owner_uid,
                    source_uid: subscriber.source_uid,
                    target_uid: action.target_uid,
                    buff_uid: subscriber.buff_uid,
                    buff_id: subscriber.buff_id,
                    act_id: subscriber.key.definition.opcode,
                },
            ))])
        }
        _ => Some(Vec::new()),
    }
}

pub fn counted_bullet_act(game: &'static config::GameDB, buff_id: i32) -> Option<i32> {
    let catalog = crate::catalog::BattleCatalog::new(game);
    if !catalog.buff_has_effect_count(buff_id) {
        return None;
    }
    let features = catalog.buff_features(buff_id);
    let mut bullet = None;
    let mut spends_on_hit = false;
    for feature in features {
        let id = *feature.values.first()?;
        match super::registry::find(id, &feature.act_type)?.kind {
            BuffActKind::Bullet => {
                if bullet.replace(id).is_some() {
                    return None;
                }
            }
            BuffActKind::CreateMaxHpAdditionalDamageAndRemove => spends_on_hit = true,
            _ => {}
        }
    }
    bullet.filter(|_| spends_on_hit)
}

#[cfg(test)]
mod tests;
