use crate::engine::{
    manager::buff::{BuffCommand, BuffRemove, BuffRemoveSelector},
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        buff_act::{BuffActRuleOp, registry::RuntimeContext},
        condition::extra::ExtraSkillKind,
        rule::{
            CommandOrigin, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        target::resolve::is_burn_priority_enemy,
    },
};

pub(super) fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [child, kind, target, consume_buff_id, 0]
            if *child > 0
                && *kind == ExtraSkillKind::ExtraAction.id()
                && is_burn_priority_enemy(*target)
                && *consume_buff_id > 0
    )
}

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let [child, _, target, consume_buff_id, 0] = subscriber.args.as_slice() else {
        return None;
    };
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: *child,
    });
    invocation.mode = SkillExecutionMode::NestedExtra;
    invocation.target = SkillTarget::LogicRule(*target);
    invocation.extra_skill_kind = Some(ExtraSkillKind::ExtraAction);
    let remove = BuffRemove {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: subscriber.key.definition,
        },
        target_uid: subscriber.owner_uid,
        selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
    };
    Some(vec![
        BuffActRuleOp::subscriber_from_owner(RuleOp::Skill(invocation)),
        BuffActRuleOp::separate_subscriber_from_owner(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::EndChannelIfBuffAbsent {
                remove,
                required_buff_id: *consume_buff_id,
            },
        ))),
    ])
}
