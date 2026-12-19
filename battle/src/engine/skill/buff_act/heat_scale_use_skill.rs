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
    lingering_glow::ready_cast_rule_ops(managers, pool, catalog, subscriber)
        .map(|cast| {
            cast.outputs
                .into_iter()
                .map(super::BuffActRuleOp::subscriber_from_owner)
                .collect()
        })
        .unwrap_or_default()
}
