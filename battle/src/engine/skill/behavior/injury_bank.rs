use sonettobuf::effect_type_enum::EffectType;

#[cfg(test)]
mod tests;

use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        buff::{BuffCommand, BuffGrant, BuffSetState},
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::{
            CommandOrigin, RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let origin = super::command_origin(behavior)?;
        match behavior.spec.kind {
            BehaviorKind::OriginDamageFromInjuryBankBuff => {
                damage_with_truncated_base_genesis(context, behavior, origin)
            }
            BehaviorKind::RealDamageSelfAndAddBuffToTarget => {
                let (loss_permille, buff_id) = self_loss_args(behavior)?;
                let amount = context.managers.hp.max(context.source_uid) * loss_permille / 1000;
                Some(vec![
                    RuleOp::Command(BattleCommand::Hp(HpCommand::PayCost(HpLoss {
                        origin,
                        source_uid: context.source_uid,
                        target_uid: context.source_uid,
                        amount,
                        config_effect: behavior.config_effect,
                        hurt: Some(HurtInfoData {
                            from_uid: context.source_uid,
                            is_crit: false,
                            career_restraint: false,
                            reduce_hp: 0,
                            effect_id: context.active_skill_id,
                            skill_id: context.active_skill_id,
                            damage_from: HurtDamageFromType::SkillEffect,
                            buff_act_id: 0,
                            buff_uid: 0,
                            hurt_effect_type: EffectType::Origindamage as i32,
                            display_amount: None,
                        }),
                    }))),
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantUsingChildUid(
                        BuffGrant {
                            origin,
                            source_uid: context.source_uid,
                            target_uid: context.target_uid,
                            buff_id,
                            amount: None,
                            occurrences: 1,
                            child_uid_reservations: 0,
                        },
                    ))),
                ])
            }
            BehaviorKind::ClearInjuryBankBuffOriginDamage => {
                let [permille, clear, _] = behavior.args.as_slice() else {
                    return None;
                };
                if *permille < 0 {
                    return None;
                }
                let Some((feature, state)) =
                    crate::engine::skill::buff_act::injury_bank::feature_state(
                        context.managers,
                        context.source_uid,
                    )
                else {
                    return Some(Vec::new());
                };
                let mut ops = Vec::with_capacity(2);
                if *clear != 0 {
                    ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(
                        BuffSetState {
                            ex_info: None,
                            origin,
                            target_uid: context.source_uid,
                            buff_uid: feature.buff_uid,
                            params: Some(format!("{}#0#{}", feature.act_id()?, state.cap)),
                            act_info: None,
                        },
                    ))));
                }
                let amount = state.current * *permille / 1000;
                if amount > 0 {
                    ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                        HpLoss {
                            origin,
                            source_uid: context.source_uid,
                            target_uid: context.target_uid,
                            amount,
                            config_effect: behavior.config_effect,
                            hurt: Some(HurtInfoData {
                                from_uid: context.source_uid,
                                is_crit: false,
                                career_restraint: false,
                                reduce_hp: 0,
                                effect_id: context.active_skill_id,
                                skill_id: context.active_skill_id,
                                damage_from: HurtDamageFromType::SkillEffect,
                                buff_act_id: 0,
                                buff_uid: 0,
                                hurt_effect_type: EffectType::Origindamage as i32,
                                display_amount: None,
                            }),
                        },
                    ))));
                }
                Some(ops)
            }
            _ => None,
        }
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            skills: Vec::new(),
            buffs: matches!(
                behavior.spec.kind,
                BehaviorKind::RealDamageSelfAndAddBuffToTarget
            )
            .then(|| behavior.arg(1))
            .flatten()
            .into_iter()
            .collect(),
            models: Vec::new(),
            summons: Vec::new(),
        }
    }
}

pub(super) struct ReceivedHealDamage;

impl BehaviorHandler for ReceivedHealDamage {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if !matches!(
            context.event,
            Some(BattleEvent::HpHealed { target_uid, .. }) if *target_uid == context.source_uid
        ) && !matches!(
            context.event,
            Some(BattleEvent::HealResolved(heal)) if heal.target_uid == context.source_uid
        ) {
            return Some(Vec::new());
        }
        damage_with_genesis(context, behavior, super::command_origin(behavior)?)
    }
}

fn self_loss_args(behavior: &ParsedBehavior) -> Option<(i32, i32)> {
    if behavior.raw_arity != 2 {
        return None;
    }
    let loss_permille = behavior.arg(0)?;
    let buff_id = behavior.arg(1)?;
    (loss_permille > 0 && buff_id > 0).then_some((loss_permille, buff_id))
}

pub(super) fn supports_self_loss(behavior: &ParsedBehavior) -> bool {
    self_loss_args(behavior).is_some()
}

pub(super) fn supports_damage(behavior: &ParsedBehavior) -> bool {
    (behavior.raw_args.is_empty() || behavior.raw_args.len() == 1)
        && matches!(behavior.args.as_slice(), [rate] if *rate > 0)
}

pub(super) fn supports_clear_damage(behavior: &ParsedBehavior) -> bool {
    (behavior.raw_args.is_empty() || behavior.raw_args.len() == 3)
        && matches!(behavior.args.as_slice(), [permille, 1, 0] if *permille >= 0)
}

fn damage_with_truncated_base_genesis(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    origin: CommandOrigin,
) -> Option<Vec<RuleOp>> {
    let [permille] = behavior.args.as_slice() else {
        return None;
    };
    if *permille <= 0 {
        return None;
    }
    let stored =
        crate::engine::skill::buff_act::injury_bank::state(context.managers, context.source_uid)
            .map(|state| state.current)
            .unwrap_or_default();
    if stored <= 0 {
        return Some(Vec::new());
    }
    let base_amount =
        (i64::from(stored) * i64::from(*permille) / 1000).clamp(0, i64::from(i32::MAX)) as i32;
    if base_amount <= 0 {
        return Some(Vec::new());
    }
    let genesis = crate::engine::damage::modifiers::genesis_multiplier(
        context.managers,
        context.source_uid,
        context.target_uid,
        crate::engine::damage::modifiers::GenesisSource::Direct,
    );
    let amount = crate::engine::damage::calculate_genesis(
        crate::engine::damage::DamageFormulaInput::genesis(base_amount, 1000, genesis),
    )
    .amount;
    if amount <= 0 {
        return Some(Vec::new());
    }
    origin_damage_op(context, behavior, origin, amount)
}

fn damage_with_genesis(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    origin: CommandOrigin,
) -> Option<Vec<RuleOp>> {
    let [permille] = behavior.args.as_slice() else {
        return None;
    };
    if *permille <= 0 {
        return None;
    }
    let stored =
        crate::engine::skill::buff_act::injury_bank::state(context.managers, context.source_uid)
            .map(|state| state.current)
            .unwrap_or_default();
    if stored <= 0 {
        return Some(Vec::new());
    }
    let genesis = crate::engine::damage::modifiers::genesis_multiplier(
        context.managers,
        context.source_uid,
        context.target_uid,
        crate::engine::damage::modifiers::GenesisSource::Direct,
    );
    let amount = crate::engine::damage::calculate_genesis(
        crate::engine::damage::DamageFormulaInput::genesis(stored, *permille, genesis),
    )
    .amount;
    if amount <= 0 {
        return Some(Vec::new());
    }
    origin_damage_op(context, behavior, origin, amount)
}

fn origin_damage_op(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    origin: CommandOrigin,
    amount: i32,
) -> Option<Vec<RuleOp>> {
    Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
        HpLoss {
            origin,
            source_uid: context.source_uid,
            target_uid: context.target_uid,
            amount,
            config_effect: behavior.config_effect,
            hurt: Some(HurtInfoData {
                from_uid: context.source_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: context.active_skill_id,
                skill_id: context.active_skill_id,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: None,
            }),
        },
    )))])
}
