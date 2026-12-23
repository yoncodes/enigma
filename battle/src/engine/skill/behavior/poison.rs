use crate::engine::{
    manager::buff::{
        BuffAmount, BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector, BuffSetAmount,
    },
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(crate) mod catapult;

pub(super) struct Handler;

pub(super) fn supports_catapult(behavior: &ParsedBehavior) -> bool {
    catapult::CatapultSpec::parse(behavior).is_some()
}

pub(super) fn supports_conversion(behavior: &ParsedBehavior) -> bool {
    (behavior.raw_args.is_empty() || behavior.raw_args.len() == 2)
        && matches!(behavior.args.as_slice(), [limit, output_buff_id] if *limit > 0 && *output_buff_id > 0)
}

pub(super) fn supports_consume_poison(behavior: &ParsedBehavior) -> bool {
    (behavior.raw_args.is_empty() || behavior.raw_args.len() == 1)
        && matches!(behavior.args.as_slice(), [limit] if *limit > 0)
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        emit_with_catalog(context, behavior, &SkillEffectCatalog::default())
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        emit_with_catalog(context, &slot.behavior, catalog)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            skills: Vec::new(),
            buffs: match behavior.spec.kind {
                BehaviorKind::CatapultBuff => behavior.arg(3),
                BehaviorKind::PoisonConvertToTargetBuff
                | BehaviorKind::PoisonConvertToPowerfulPoisonBuff => behavior.arg(1),
                _ => None,
            }
            .into_iter()
            .collect(),
            models: Vec::new(),
            summons: Vec::new(),
        }
    }
}

fn emit_with_catalog(
    mut context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    catalog: &SkillEffectCatalog,
) -> Option<Vec<RuleOp>> {
    match behavior.spec.kind {
        BehaviorKind::CatapultBuff => catapult::emit(&mut context, behavior),
        BehaviorKind::PoisonConvertToTargetBuff => convert_poison_to_target_ops(&context, behavior),
        BehaviorKind::PoisonConvertToPowerfulPoisonBuff => convert_poison_ops(&context, behavior),
        BehaviorKind::ConsumePoisonSettleDeadlyPoison => {
            consume_poison_ops(&mut context, catalog, behavior)
        }
        _ => None,
    }
}

fn poison_priority_key(
    managers: &crate::engine::manager::BattleManagers,
    target_uid: i64,
    feature: &crate::engine::manager::buff::ActiveBuffFeature,
) -> (i32, i32, i64) {
    (
        managers
            .buff
            .remaining_duration(target_uid, feature.buff_uid)
            .filter(|&duration| duration > 0)
            .unwrap_or(i32::MAX),
        feature.values.get(1).copied().unwrap_or(i32::MAX),
        feature.buff_uid,
    )
}

fn convert_poison_to_target_ops(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let [limit, output_buff_id] = behavior.args.as_slice() else {
        return None;
    };
    if *limit <= 0 || *output_buff_id <= 0 {
        return None;
    }
    let mut poison = context
        .managers
        .buff
        .active_features(&context.managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == context.target_uid
                && crate::engine::skill::buff_act::is_kind(
                    feature,
                    crate::engine::skill::buff_act::registry::BuffActKind::Poison,
                )
        })
        .collect::<Vec<_>>();
    poison
        .sort_by_key(|feature| poison_priority_key(context.managers, context.target_uid, feature));
    poison.dedup_by_key(|feature| feature.buff_uid);

    let origin = super::command_origin(behavior)?;
    let mut remaining = *limit;
    let mut ops = Vec::new();
    for feature in poison {
        let consumed = remaining.min(feature.amount.max(1));
        ops.push(consume_consumed_poison_op(
            origin,
            context.target_uid,
            feature.buff_uid,
            feature.amount,
            consumed,
        ));
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::GrantConverted(BuffGrant {
                origin,
                source_uid: context.source_uid,
                target_uid: context.target_uid,
                buff_id: *output_buff_id,
                amount: Some(consumed),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )));
        remaining -= consumed;
        if remaining == 0 {
            break;
        }
    }
    Some(ops)
}

fn convert_poison_ops(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let [limit, output_buff_id] = behavior.args.as_slice() else {
        return None;
    };
    if *limit <= 0 || *output_buff_id <= 0 {
        return None;
    }
    let mut poison = context
        .managers
        .buff
        .active_features(&context.managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == context.target_uid
                && crate::engine::skill::buff_act::is_kind(
                    feature,
                    crate::engine::skill::buff_act::registry::BuffActKind::Poison,
                )
        })
        .collect::<Vec<_>>();
    poison.sort_by_key(|feature| feature.buff_uid);
    poison.dedup_by_key(|feature| feature.buff_uid);

    let origin = super::command_origin(behavior)?;
    let mut remaining = *limit;
    let mut ops = Vec::new();
    for feature in poison {
        let consumed = remaining.min(feature.amount.max(1));
        ops.push(consume_poison_op(
            origin,
            context.target_uid,
            feature.buff_uid,
            feature.amount,
            consumed,
        ));
        remaining -= consumed;
        if remaining == 0 {
            break;
        }
    }
    let converted = *limit - remaining;
    if converted > 0 {
        ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            BuffGrant {
                origin,
                source_uid: context.source_uid,
                target_uid: context.target_uid,
                buff_id: *output_buff_id,
                amount: Some(converted),
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))));
    }
    Some(ops)
}

fn consume_poison_ops(
    context: &mut BehaviorOpContext<'_>,
    catalog: &SkillEffectCatalog,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let [limit] = behavior.args.as_slice() else {
        return None;
    };
    if *limit <= 0 {
        return None;
    }
    let features = context.managers.buff.active_features(&context.managers.hp);
    let deadly = features.iter().find(|feature| {
        feature.owner_uid == context.target_uid
            && crate::engine::skill::buff_act::is_kind(
                feature,
                crate::engine::skill::buff_act::registry::BuffActKind::DeadlyPoison,
            )
    })?;
    let mut poison = features
        .iter()
        .filter(|feature| {
            feature.owner_uid == context.target_uid
                && crate::engine::skill::buff_act::is_kind(
                    feature,
                    crate::engine::skill::buff_act::registry::BuffActKind::Poison,
                )
        })
        .collect::<Vec<_>>();
    poison
        .sort_by_key(|feature| poison_priority_key(context.managers, context.target_uid, feature));
    poison.dedup_by_key(|feature| feature.buff_uid);

    let origin = super::command_origin(behavior)?;
    let mut remaining = *limit;
    let mut ops = Vec::new();
    for feature in poison {
        let consumed = remaining.min(feature.amount.max(1));
        ops.push(consume_consumed_poison_op(
            origin,
            context.target_uid,
            feature.buff_uid,
            feature.amount,
            consumed,
        ));
        remaining -= consumed;
        if remaining == 0 {
            break;
        }
    }
    let consumed = *limit - remaining;
    if consumed == 0 {
        return Some(Vec::new());
    }
    ops.extend(
        crate::engine::skill::buff_act::deadly_poison::settlement_ops(
            context.managers,
            context.pool,
            catalog,
            context.determinism,
            deadly,
            origin,
            consumed,
        )?,
    );
    Some(ops)
}

fn consume_consumed_poison_op(
    origin: crate::engine::manager::buff::CommandOrigin,
    target_uid: i64,
    buff_uid: i64,
    available: i32,
    consumed: i32,
) -> RuleOp {
    if consumed >= available.max(1) {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveConsumedPoison(
            BuffRemove {
                origin,
                target_uid,
                selector: BuffRemoveSelector::Uid(buff_uid),
            },
        )))
    } else {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::SetAmount(BuffSetAmount {
            origin,
            target_uid,
            buff_uid,
            amount: BuffAmount::Layer(available - consumed),
        })))
    }
}

fn consume_poison_op(
    origin: crate::engine::manager::buff::CommandOrigin,
    target_uid: i64,
    buff_uid: i64,
    available: i32,
    consumed: i32,
) -> RuleOp {
    if consumed >= available.max(1) {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
            origin,
            target_uid,
            selector: BuffRemoveSelector::Uid(buff_uid),
        })))
    } else {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::SetAmount(BuffSetAmount {
            origin,
            target_uid,
            buff_uid,
            amount: BuffAmount::Layer(available - consumed),
        })))
    }
}

#[cfg(test)]
mod tests;
