use super::*;
use crate::engine::event::payload::BattleEvent;

fn separate(behavior: &ParsedBehavior) -> Option<bool> {
    if behavior.raw_arity != behavior.args.len() {
        return None;
    }
    match behavior.args.as_slice() {
        [buff_id] if *buff_id > 0 => Some(false),
        [buff_id, 1] if *buff_id > 0 => Some(true),
        _ => None,
    }
}

pub(in crate::engine::skill::behavior) fn supports(behavior: &ParsedBehavior) -> bool {
    separate(behavior).is_some()
}

pub(super) fn rule_ops(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let separate = separate(behavior)?;
    let buff_id = behavior.arg(0)?;
    let BattleEvent::SkillAction(action) = context.event? else {
        return Some(Vec::new());
    };
    let count = action
        .buff_additions
        .iter()
        .find(|addition| addition.buff_id == buff_id)
        .map(|addition| {
            if separate {
                addition.admitted
            } else {
                addition.stored
            }
        })
        .unwrap_or_default();
    if count <= 0 {
        return Some(Vec::new());
    }
    let occurrences = if separate { 1 } else { count as u32 };
    let first = super::grant::grant_command_with_reservations(
        context.source_uid,
        context.target_uid,
        occurrences,
        1,
        context.event,
        behavior,
    )?;
    let mut ops = vec![RuleOp::Command(BattleCommand::Buff(first))];
    if separate && count > 1 {
        let rest = grant_command(
            context.source_uid,
            context.target_uid,
            occurrences,
            context.event,
            behavior,
        )?;
        ops.extend(std::iter::repeat_n(
            RuleOp::Command(BattleCommand::Buff(rest)),
            (count - 1) as usize,
        ));
    }
    Some(ops)
}
