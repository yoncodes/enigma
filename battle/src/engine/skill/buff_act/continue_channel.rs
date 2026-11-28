use crate::engine::skill::{
    action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
    buff_act::{BuffActRuleOp, registry::RuntimeContext},
    condition::extra::ExtraSkillKind,
    rule::output::RuleOp,
    target::resolve::is_random_enemy_by_rng,
};

pub(super) fn supports(args: &[i32]) -> bool {
    matches!(args, [child, kind, target, 0, 0]
        if *child > 0 && *kind == ExtraSkillKind::FollowUp.id() && is_random_enemy_by_rng(*target))
}

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let [child, _, target, ..] = subscriber.args.as_slice() else {
        return None;
    };
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: *child,
    });
    invocation.mode = SkillExecutionMode::NestedExtra;
    invocation.target = SkillTarget::LogicRule(*target);
    invocation.extra_skill_kind = Some(ExtraSkillKind::FollowUp);
    Some(vec![BuffActRuleOp::subscriber_from_owner(RuleOp::Skill(
        invocation,
    ))])
}
