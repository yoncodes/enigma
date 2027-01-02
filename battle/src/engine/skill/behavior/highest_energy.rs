use crate::engine::{
    manager::{
        emitter,
        gauge::{GaugeCommand, GaugeOperation},
    },
    mechanic::impromptu,
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        buff_act::highest_energy,
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let key = impromptu::inspiration_key(emitter::UID);
        if context.target_uid != emitter::UID || context.managers.gauge.get(key).is_none() {
            return Some(Vec::new());
        }
        let Some(delta) = highest_energy::previous(
            context.managers,
            context.pool,
            context.source_uid,
            context.target.current_round,
        )
        .filter(|&amount| amount > 0) else {
            return Some(Vec::new());
        };
        let origin = super::command_origin(behavior)?;
        let gain = GaugeCommand::new(origin, key, GaugeOperation::ChangeValue { delta })
            .attributed_to(context.source_uid, behavior.config_effect)
            .caused_by_skill(context.active_skill_id);
        Some(vec![RuleOp::Command(BattleCommand::Gauge(gain))])
    }
}
