use crate::engine::{
    event::payload::BattleEvent,
    manager::buff::{BuffCommand, BuffGrant, BuffStatus},
    skill::{
        action::SkillExecutionMode,
        buff_act::{
            self, BuffActRuleOp,
            registry::{BuffActKind, ParsedBuffAct, RuntimeContext},
        },
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

fn parse_grant_args(args: &[i32]) -> Option<(i32, i32)> {
    let [1, 1, buff_id, category] = args else {
        return None;
    };
    (*buff_id > 0 && BuffStatus::from_id(*category).is_bad()).then_some((*buff_id, *category))
}

pub(crate) fn supports(args: &[i32]) -> bool {
    parse_grant_args(args).is_some()
}

pub(crate) fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    RuleReferences {
        buffs: parse_grant_args(&feature.args)
            .map(|(buff_id, _)| buff_id)
            .into_iter()
            .collect(),
        ..Default::default()
    }
}

pub(crate) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::AddBuffToSelf) {
        return None;
    }
    let (buff_id, category) = parse_grant_args(&subscriber.args)?;
    let BattleEvent::AllyAction(action) = context.event? else {
        return Some(Vec::new());
    };
    if subscriber.owner_uid != action.source_uid || action.mode != SkillExecutionMode::Active {
        return Some(Vec::new());
    }
    let team = context.pool.team_type(action.source_uid)?;
    let count = action
        .status_applications
        .iter()
        .flat_map(|applications| applications.iter())
        .filter(|application| {
            application.source_uid == action.source_uid
                && application.status as i32 == category
                && context
                    .pool
                    .team_type(application.target_uid)
                    .is_some_and(|target_team| target_team != team)
        })
        .count();
    let Ok(occurrences) = u32::try_from(count) else {
        return Some(Vec::new());
    };
    if occurrences == 0 {
        return Some(Vec::new());
    }
    let origin = buff_act::command_origin(subscriber)?;
    Some(vec![BuffActRuleOp::subscriber_from_owner(RuleOp::Command(
        BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: subscriber.owner_uid,
            target_uid: subscriber.owner_uid,
            buff_id,
            amount: None,
            occurrences,
            child_uid_reservations: 0,
        })),
    ))])
}

#[cfg(test)]
mod tests;
