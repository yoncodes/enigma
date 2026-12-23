use super::{
    BehaviorHandler, BehaviorKind, BehaviorOpContext, ParsedBehavior, RuleOp, damage_op,
    poison_damage,
};
use crate::engine::{
    event::kind::EventKind,
    manager::{
        buff::{BuffCommand, BuffDurationAdvance},
        hp::{HpCommand, HpDamage, HpLoss},
    },
    skill::{
        buff_act::{self, effect_time::ROUND_END_ENTITY_SETTLEMENT, registry::BuffActKind},
        effect::{SkillEffectCatalog, SkillEffectSlot},
        rule::{CommandOrigin, output::BattleCommand},
        subscriber::active_buffs_for_owners,
    },
};
use sonettobuf::effect_type_enum::EffectType;

pub(in crate::engine::skill::behavior) struct ScheduledHandler;

pub(in crate::engine::skill::behavior) fn supports_scheduled(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 3 && matches!(behavior.args.as_slice(), [1, 0, 1000])
}

impl BehaviorHandler for ScheduledHandler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        emit_scheduled(context, behavior, &SkillEffectCatalog::default())
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        emit_scheduled(context, &slot.behavior, catalog)
    }
}

fn emit_scheduled(
    mut context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    catalog: &SkillEffectCatalog,
) -> Option<Vec<RuleOp>> {
    if behavior.spec.kind != BehaviorKind::SettleDotAndCostDotDuration
        || !supports_scheduled(behavior)
    {
        return None;
    }
    let rate = behavior.arg(2)?;
    let cast = context.active_skill_id;
    let target = context.target_uid;
    let origin = super::super::command_origin(behavior)?;
    let dots = active_buffs_for_owners(context.managers, EventKind::RoundEnd, &[target]);
    let mut ops = Vec::new();
    for dot in dots {
        match buff_act::subscriber_kind(&dot) {
            Some(BuffActKind::Poison) => {
                let Some(mut damage) = poison_damage(&mut context, catalog, &dot, rate) else {
                    continue;
                };
                attribute_damage(&mut damage, behavior, origin, cast);
                ops.push(damage_op(damage));
            }
            Some(BuffActKind::DeadlyPoison) => {
                let Some(mut settlement) = buff_act::deadly_poison::triggered_settlement(
                    context.managers,
                    context.pool,
                    catalog,
                    context.determinism,
                    &dot,
                ) else {
                    continue;
                };
                for op in &mut settlement {
                    if let RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))) = op {
                        attribute_loss(loss, behavior, origin, cast);
                    }
                }
                ops.extend(settlement);
            }
            _ => continue,
        }
        if dot.buff_uid != 0
            && let Some(advance) = BuffDurationAdvance::new(
                ROUND_END_ENTITY_SETTLEMENT,
                vec![target],
                Some(vec![dot.buff_uid]),
            )
        {
            ops.push(RuleOp::Command(BattleCommand::Buff(
                BuffCommand::AdvanceDuration(advance),
            )));
        }
    }
    Some(ops)
}

fn attribute_damage(
    damage: &mut HpDamage,
    behavior: &ParsedBehavior,
    origin: CommandOrigin,
    cast: i32,
) {
    damage.origin = origin;
    damage.config_effect = behavior.config_effect;
    damage.hurt.credit_skill_effect(cast, behavior.effect_id);
    damage.hurt.hurt_effect_type = if damage.hurt.is_crit {
        EffectType::Origincrit
    } else {
        EffectType::Origindamage
    } as i32;
}

fn attribute_loss(loss: &mut HpLoss, behavior: &ParsedBehavior, origin: CommandOrigin, cast: i32) {
    loss.origin = origin;
    loss.config_effect = behavior.config_effect;
    if let Some(hurt) = &mut loss.hurt {
        hurt.credit_skill_effect(cast, behavior.effect_id);
        hurt.hurt_effect_type = if hurt.is_crit {
            EffectType::Origincrit
        } else {
            EffectType::Origindamage
        } as i32;
        hurt.display_amount = Some(loss.amount);
    }
}
