use crate::engine::{
    event::payload::BattleEvent,
    skill::{
        action::{BuffActRoundCap, SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        buff_act::{
            BuffActRuleOp,
            registry::{BuffActKind, RuntimeContext},
        },
        condition::extra::ExtraSkillKind,
        rule::output::RuleOp,
    },
};

pub(super) fn supports(args: &[i32]) -> bool {
    matches!(args, [3, child, limit] if *child > 0 && *limit > 0)
}

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let BattleEvent::AllyAction(action) = context.event? else {
        return None;
    };
    let subscriber = context.subscriber;
    let [3, child, limit] = subscriber.args.as_slice() else {
        return None;
    };
    let Some(target_uid) = action.attack_target_uid else {
        return Some(Vec::new());
    };
    let owner_uid = subscriber.owner_uid;
    let managers = context.managers;
    if !subscriber.owner_alive
        || action.source_uid == owner_uid
        || !managers
            .buff
            .has_buff_act_kind(owner_uid, BuffActKind::AttrAsHalo)
        || context
            .pool
            .team_type(target_uid)
            .is_none_or(|team| team == subscriber.team_type)
        || managers.hp.current(target_uid) <= 0
        || !managers.can_fire_buff_act(owner_uid, 0, subscriber.key.definition, *limit)
    {
        return Some(Vec::new());
    }
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: owner_uid,
        skill_id: *child,
    });
    invocation.target = SkillTarget::Explicit(target_uid);
    invocation.requires_live_pair = true;
    invocation.mode = SkillExecutionMode::NestedExtra;
    invocation.extra_skill_kind = Some(ExtraSkillKind::FollowUp);
    invocation.round_cap = Some(BuffActRoundCap {
        owner_uid,
        buff_uid: 0,
        key: subscriber.key.definition,
        limit: *limit,
    });
    Some(vec![BuffActRuleOp::subscriber_from_owner(RuleOp::Skill(
        invocation,
    ))])
}
