use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::ActiveBuffFeature,
        injury::{InjuryCommand, InjuryRecord},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

use super::registry::BuffActKind;

pub fn grant_transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let kind = BuffActKind::ControlTeamInjuryCountRound;
    super::changed_features(managers, event, kind)
        .into_iter()
        .filter_map(|(mut feature, _)| {
            let team_type = managers.buff.team_type(feature.owner_uid)?;
            feature.team_type = team_type;
            if !super::is_primary_team_feature(managers, &feature, kind) {
                return None;
            }
            let origin = super::feature_command_origin(&feature)?;
            let reset = RuleOp::Command(BattleCommand::Injury(InjuryCommand::Reset {
                origin,
                team_type,
            }));
            Some((feature, reset))
        })
        .collect()
}

pub fn rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let BattleEvent::HpLost {
        origin,
        source_uid,
        skill_id,
        target_uid,
        ..
    } = event
    else {
        return None;
    };
    let is_rebound = origin.domain == crate::engine::skill::rule::RuleDomain::BuffAct
        && super::registry::find(origin.key.opcode, origin.key.type_name).is_some_and(
            |definition| {
                matches!(
                    definition.kind,
                    BuffActKind::Rebound | BuffActKind::ReboundBasedOnDamage
                )
            },
        );
    let from_same_team = pool.team_type(*source_uid) == Some(subscriber.team_type);
    if (!is_rebound && (*skill_id == 0 || !from_same_team))
        || !super::subscriber_is_kind(subscriber, BuffActKind::ControlTeamInjuryCountRound)
        || !super::is_primary_team_subscriber(
            managers,
            subscriber,
            BuffActKind::ControlTeamInjuryCountRound,
        )
        || pool.team_type(*target_uid) != Some(subscriber.team_type)
    {
        return Some(Vec::new());
    }
    Some(vec![RuleOp::Command(BattleCommand::Injury(
        InjuryCommand::RecordAction(InjuryRecord {
            origin: super::command_origin(subscriber)?,
            source_uid: *source_uid,
            team_type: subscriber.team_type,
            injured_targets: vec![*target_uid],
            counter_owner_uid: subscriber.owner_uid,
        }),
    ))])
}

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    rule_ops(managers, pool, subscriber, event)
        .map(|ops| ops.into_iter().map(super::BuffActRuleOp::event).collect())
}

#[cfg(test)]
mod tests;
