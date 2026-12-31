use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{
            ActiveBuffFeature, BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector, BuffSetState,
        },
        ex_point::{ExPointChange, ExPointCommand},
    },
    skill::{
        action::{SkillInvocation, SkillRequest},
        buff_act::registry::{BuffActKind, ParsedBuffAct},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

struct Channel {
    bane_buff: i32,
    first_stacks: i32,
    ending_skill: i32,
}

impl Channel {
    fn parse(args: &[i32]) -> Option<Self> {
        let &[bane_buff, compound_cap, first_stacks, ending_skill, target] = args else {
            return None;
        };
        (bane_buff > 0 && compound_cap >= 0 && first_stacks > 0 && ending_skill > 0 && target != 0)
            .then_some(Self {
                bane_buff,
                first_stacks,
                ending_skill,
            })
    }
}

pub fn supports(args: &[i32]) -> bool {
    Channel::parse(args).is_some()
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    let Some(channel) = Channel::parse(&feature.args) else {
        return RuleReferences::default();
    };
    RuleReferences {
        skills: vec![channel.ending_skill],
        buffs: vec![channel.bane_buff],
        ..Default::default()
    }
}

pub fn rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::DuduBoneContinueChannel) {
        return None;
    }
    if !matches!(event, BattleEvent::Kind(EventKind::SmallRoundEnd)) {
        return Some(Vec::new());
    }
    let channel = Channel::parse(&subscriber.args)?;

    let origin = super::command_origin(subscriber)?;
    let completed_rounds = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?
        .ex_info
        .unwrap_or_default()
        .max(0);
    let available = managers.ex_point.get(subscriber.owner_uid).max(0);
    let requested = if completed_rounds == 0 {
        0
    } else {
        2_i32.saturating_add(completed_rounds.saturating_mul(2))
    };
    let spent = available.min(requested);
    let ending = requested > available;
    let stacks = if completed_rounds == 0 {
        channel.first_stacks
    } else {
        spent / 2 + spent % 2
    };

    let mut ops = Vec::new();
    if spent > 0 {
        ops.push(RuleOp::Command(BattleCommand::ExPoint(
            ExPointCommand::Change(ExPointChange {
                origin,
                source_uid: subscriber.owner_uid,
                target_uid: subscriber.owner_uid,
                delta: -spent,
                config_effect: 0,
                effect_type: EffectType::Expointchange as i32,
            }),
        )));
    }
    if stacks > 0 {
        ops.extend(
            pool.enemies(subscriber.owner_uid, false)
                .iter()
                .filter(|enemy| managers.hp.current(enemy.uid) > 0)
                .map(|enemy| {
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                        origin,
                        source_uid: subscriber.owner_uid,
                        target_uid: enemy.uid,
                        buff_id: channel.bane_buff,
                        amount: Some(stacks),
                        occurrences: 1,
                        child_uid_reservations: 0,
                    })))
                }),
        );
    }
    if ending {
        let invocation: SkillInvocation = SkillRequest {
            source_uid: subscriber.owner_uid,
            skill_id: channel.ending_skill,
        }
        .into();
        ops.push(RuleOp::Skill(invocation));
        ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(
            BuffRemove {
                origin,
                target_uid: subscriber.owner_uid,
                selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
            },
        ))));
    }
    Some(ops)
}

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    rule_ops(managers, pool, subscriber, event).map(|ops| {
        ops.into_iter()
            .map(super::BuffActRuleOp::subscriber)
            .collect()
    })
}

pub fn grant_transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    super::changed_features(managers, event, BuffActKind::DuduBoneContinueChannel)
        .into_iter()
        .filter_map(|(feature, _)| {
            let origin = super::feature_command_origin(&feature)?;
            let op = RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(BuffSetState {
                origin,
                target_uid: feature.owner_uid,
                buff_uid: feature.buff_uid,
                ex_info: Some(0),
                params: None,
                act_info: None,
            })));
            Some((feature, op))
        })
        .collect()
}

pub fn setup_rule_ops(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
) -> Option<Vec<RuleOp>> {
    if !super::is_kind(feature, BuffActKind::DuduBoneContinueChannel) {
        return None;
    }
    let origin = super::feature_command_origin(feature)?;
    let completed_rounds = managers
        .buff
        .snapshot(feature.owner_uid, feature.buff_uid)?
        .ex_info
        .unwrap_or_default()
        .max(0);
    Some(vec![RuleOp::Command(BattleCommand::Buff(
        BuffCommand::SetState(BuffSetState {
            origin,
            target_uid: feature.owner_uid,
            buff_uid: feature.buff_uid,
            ex_info: Some(completed_rounds.saturating_add(1)),
            params: None,
            act_info: None,
        }),
    ))])
}

pub fn compound_offset(managers: &BattleManagers, source_uid: i64) -> i32 {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| feature.owner_uid == source_uid)
        .filter(|feature| super::is_kind(feature, BuffActKind::DuduBoneContinueChannel))
        .filter_map(|feature| {
            let [act_id, _bane_buff_id, cap, ..] = feature.values.as_slice() else {
                return None;
            };
            let _ = act_id;
            Some(
                managers
                    .buff
                    .snapshot(feature.owner_uid, feature.buff_uid)?
                    .ex_info
                    .unwrap_or_default()
                    .max(0)
                    .saturating_add(1)
                    .min(*cap),
            )
        })
        .max()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
