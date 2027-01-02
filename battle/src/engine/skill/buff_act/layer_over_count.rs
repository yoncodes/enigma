use super::registry::RuntimeContext;
use crate::engine::{
    event::payload::BattleEvent,
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        condition::extra::ExtraSkillKind,
        rule::output::RuleOp,
    },
};

// Keep the threshold and skill lists aligned. The optional final cell
// selects a self cast instead of a follow-up on the original attack target.
pub(super) fn parse(raw: &[String]) -> Option<Vec<i32>> {
    let (family, counts, skills, self_cast) = match raw {
        [family, counts, skills] => (family, counts, skills, 0),
        [family, counts, skills, mode] => (family, counts, skills, mode.parse().ok()?),
        _ => return None,
    };
    let mut fields = vec![family.parse().ok()?, self_cast];
    let mut skill_ids = skills.split(',');
    for count in counts.split(',') {
        fields.push(count.parse().ok()?);
        fields.push(skill_ids.next()?.parse().ok()?);
    }
    (skill_ids.next().is_none() && supports(&fields)).then_some(fields)
}

pub(super) fn supports(args: &[i32]) -> bool {
    let [family, 0 | 1, pairs @ ..] = args else {
        return false;
    };
    *family > 0
        && !pairs.is_empty()
        && pairs.len() % 2 == 0
        && pairs
            .chunks_exact(2)
            .enumerate()
            .all(|(i, pair)| pair[0] == i as i32 + 1 && pair[1] > 0)
}

pub(super) fn after_action(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let BattleEvent::AllyAction(action) = context.event? else {
        return None;
    };
    let sub = context.subscriber;
    if !sub.owner_alive || action.source_uid != sub.owner_uid {
        return Some(Vec::new());
    }
    let &[family, self_cast, ref pairs @ ..] = sub.args.as_slice() else {
        return None;
    };
    let count = context
        .managers
        .buff
        .action_removed_type_count(sub.owner_uid, family);
    let Some(pair) = pairs.chunks_exact(2).find(|p| p[0] as usize == count) else {
        return Some(Vec::new());
    };
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: sub.owner_uid,
        skill_id: pair[1],
    });
    invocation.mode = SkillExecutionMode::NestedExtra;
    if self_cast == 1 {
        invocation.target = SkillTarget::Explicit(sub.owner_uid);
    } else {
        let Some(target) = action.attack_target_uid.or(action.primary_target_uid) else {
            return Some(Vec::new());
        };
        if context.managers.hp.current(target) <= 0
            || context.managers.buff.blocks_card(sub.owner_uid, 0, false)
        {
            return Some(Vec::new());
        }
        invocation.requires_live_pair = true;
        invocation.target = SkillTarget::Explicit(target);
        invocation.extra_skill_kind = Some(ExtraSkillKind::FollowUp);
    }
    Some(vec![RuleOp::Skill(invocation)])
}
