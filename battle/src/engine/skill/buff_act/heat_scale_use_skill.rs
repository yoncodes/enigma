use crate::engine::{
    manager::BattleManagers,
    mechanic::lingering_glow,
    skill::{effect::SkillEffectCatalog, subscriber::BuffActSubscriber, target::TargetPool},
};

pub fn rule_ops(
    managers: &BattleManagers,
    _pool: &TargetPool,
    _catalog: &SkillEffectCatalog,
    subscriber: &BuffActSubscriber,
) -> Vec<super::BuffActRuleOp> {
    if !lingering_glow::has_ready_cast(managers, subscriber) {
        return Vec::new();
    }
    vec![super::BuffActRuleOp::subscriber_from_owner(
        crate::engine::skill::rule::output::RuleOp::HeatScaleUseSkill(Box::new(subscriber.clone())),
    )]
}
