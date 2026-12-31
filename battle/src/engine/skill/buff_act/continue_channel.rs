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

pub(super) fn supports_round_end(args: &[i32]) -> bool {
    matches!(args, [child, 0, 202, 0, 0] if *child > 0)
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

pub(super) fn round_end_rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let [child, 0, 202, 0, 0] = subscriber.args.as_slice() else {
        return None;
    };
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: *child,
    });
    invocation.mode = SkillExecutionMode::Nested;
    invocation.target = SkillTarget::Configured;
    Some(vec![BuffActRuleOp::subscriber_from_owner(RuleOp::Skill(
        invocation,
    ))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        event::{kind::EventKind, subscription::SubscriptionKey},
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{
            buff_act::registry::{BuffActKind, find, has_destination, runtime_event},
            effect::catalog::SkillEffectCatalog,
            rule::DefinitionKey,
            subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };

    #[test]
    fn round_end_continue_channel_registers_and_validates_zero_cost_args() {
        let definition = find(732, "ContinueChannel").unwrap();
        assert_eq!(definition.kind, BuffActKind::ContinueChannel);
        assert_eq!(
            runtime_event(732, "ContinueChannel", 302),
            Some(EventKind::RoundEnd)
        );
        assert!(has_destination(
            732,
            "ContinueChannel",
            &[30841511, 0, 202, 0, 0]
        ));
        assert!(!has_destination(
            732,
            "ContinueChannel",
            &[30840151, 0, 202, 2, 2]
        ));
        assert!(!has_destination(
            732,
            "ContinueChannel",
            &[30841511, 1, 202, 0, 0]
        ));
    }

    #[test]
    fn round_end_continue_channel_emits_nested_configured_skill_only_when_alive() {
        let managers = BattleManagers::default();
        let pool = TargetPool::default();
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let mut subscriber = BuffActSubscriber {
            owner_uid: 10,
            source_uid: 10,
            buff_uid: 1087,
            buff_id: 230002,
            team_type: 1,
            owner_alive: true,
            amount: 1,
            key: SubscriptionKey::new(
                EventKind::RoundEnd,
                DefinitionKey::new(732, "ContinueChannel"),
            ),
            act_type: "ContinueChannel".to_owned(),
            effect_time: 302,
            effect_condition: 0,
            args: vec![30841511, 0, 202, 0, 0],
            raw: "732#30841511#0#202#0#0".to_owned(),
        };
        let ops = round_end_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: None,
            paid_assist_grants: &[],
        })
        .unwrap();
        assert_eq!(ops.len(), 1);
        let RuleOp::Skill(invocation) = &ops[0].op else {
            panic!("expected skill op");
        };
        assert_eq!(invocation.plan.source_uid, 10);
        assert_eq!(invocation.plan.skill_id, 30841511);
        assert_eq!(invocation.mode, SkillExecutionMode::Nested);
        assert_eq!(invocation.target, SkillTarget::Configured);
        assert_eq!(invocation.extra_skill_kind, None);

        subscriber.owner_alive = false;
        let dead_ops = round_end_rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: None,
            paid_assist_grants: &[],
        })
        .unwrap();
        assert!(dead_ops.is_empty());
    }
}
