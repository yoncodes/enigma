use crate::engine::{
    manager::BattleManagers,
    mechanic::lingering_glow,
    skill::{effect::SkillEffectCatalog, subscriber::BuffActSubscriber, target::TargetPool},
};

pub fn rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    subscriber: &BuffActSubscriber,
) -> Vec<super::BuffActRuleOp> {
    if lingering_glow::ready_cast_rule_ops(managers, pool, catalog, subscriber).is_none() {
        return Vec::new();
    }
    vec![super::BuffActRuleOp::subscriber_from_owner(
        crate::engine::skill::rule::output::RuleOp::HeatScaleUseSkill(Box::new(subscriber.clone())),
    )]
}
