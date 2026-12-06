use crate::engine::{
    event::payload::BattleEvent,
    manager::assist_cooldown::AssistCooldownCommand,
    skill::{
        action::performs_extra_action,
        rule::output::{BattleCommand, RuleOp},
    },
};

use super::{BuffActRuleError, BuffActRuleOp, registry::RuntimeContext};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [delta] if *delta < 0)
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Result<Vec<BuffActRuleOp>, BuffActRuleError> {
    let (Some(BattleEvent::SkillAction(action)), [delta]) =
        (context.event, context.subscriber.args.as_slice())
    else {
        return Ok(Vec::new());
    };
    let managers = context.managers;
    let owner = context.subscriber.owner_uid;
    if !managers.assist_cooldown.owns(owner) {
        return Err(BuffActRuleError::MissingAssistCooldown(owner));
    }

    let paid_assist =
        action.source_uid == owner && managers.card.is_assist_action(owner, action.card_index);
    let allied_extra = action.source_uid != owner
        && context
            .paid_assist_grants
            .contains(&context.subscriber.buff_uid)
        && performs_extra_action(action.card_index, action.mode, action.extra_skill_kind);
    if !paid_assist && !allied_extra {
        return Ok(Vec::new());
    }

    Ok(vec![BuffActRuleOp::subscriber_from_owner(RuleOp::Command(
        BattleCommand::AssistCooldown(AssistCooldownCommand::Reduce {
            source_uid: owner,
            delta: *delta,
        }),
    ))])
}

#[cfg(test)]
mod tests;
