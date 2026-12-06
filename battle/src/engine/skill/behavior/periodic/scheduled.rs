use super::{
    BehaviorHandler, BehaviorKind, BehaviorOpContext, ParsedBehavior, RuleOp, loss_op,
    poison_losses,
};
use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffDurationAdvance},
        hp::HurtDamageFromType,
    },
    skill::{buff_act::effect_time::ROUND_END_ENTITY_SETTLEMENT, rule::output::BattleCommand},
};

pub(in crate::engine::skill::behavior) struct ScheduledHandler;

pub(in crate::engine::skill::behavior) fn supports_scheduled(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 3 && matches!(behavior.args.as_slice(), [1, 0, 1000])
}

impl BehaviorHandler for ScheduledHandler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if behavior.spec.kind != BehaviorKind::SettleDotAndCostDotDuration
            || !supports_scheduled(behavior)
        {
            return None;
        }
        let [rounds, _, rate] = behavior.args.as_slice() else {
            return None;
        };
        let cast = context.active_skill_id;
        let target = context.target_uid;
        let losses = poison_losses(context, behavior, *rounds, *rate)?;
        let mut ops = Vec::with_capacity(losses.len() * 2);
        for mut loss in losses {
            let advance = loss
                .hurt
                .as_mut()
                .and_then(|hurt| {
                    let uid = hurt.buff_uid;
                    hurt.skill_id = cast;
                    hurt.effect_id = behavior.effect_id;
                    hurt.damage_from = HurtDamageFromType::SkillEffect;
                    hurt.buff_act_id = 0;
                    hurt.buff_uid = 0;
                    (uid != 0).then_some(uid)
                })
                .and_then(|uid| {
                    BuffDurationAdvance::new(
                        ROUND_END_ENTITY_SETTLEMENT,
                        vec![target],
                        Some(vec![uid]),
                    )
                });
            ops.push(loss_op(loss));
            if let Some(advance) = advance {
                ops.push(RuleOp::Command(BattleCommand::Buff(
                    BuffCommand::AdvanceDuration(advance),
                )));
            }
        }
        Some(ops)
    }
}
