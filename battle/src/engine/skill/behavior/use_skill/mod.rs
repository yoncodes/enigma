use crate::engine::{
    entity::skill::Skill,
    event::payload::BattleEvent,
    manager::{
        buff::{BuffCommand, BuffConsume, BuffSelector, DepletedBuff},
        emanation::EmanationKind,
        eureka::{EUREKA_RESOURCE_ID, EurekaChange, EurekaCommand},
        ex_point::{ExPointChange, ExPointCommand, ExPointKind},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        behavior::{
            BehaviorOpContext,
            classify::BehaviorKind,
            registry::{BehaviorHandler, OutputOwner},
        },
        condition::extra::{ExtraSkillKind, skill_kind_from_is_extra},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        target::TargetPool,
    },
};

pub(crate) mod diamond_bullet;
pub(crate) mod direct_by_card_rank;
pub(crate) mod ultimate_repeat;

pub(super) struct Handler;

mod defeat_counter;
pub(super) mod delegated_ultimate;
mod direct;
pub(crate) mod direct_by_buff;
mod free_ultimate;
pub(super) mod no_action;
mod paid_ultimate;

pub(super) fn supports_consume_power_direct_skill(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [cost, skill_id] if *cost > 0 && *skill_id > 0)
}

pub(super) fn supports_consume_power_skill(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [cost, skill_id] if *cost > 0 && *skill_id > 0)
}

pub(super) fn supports_per_consume_ex_point_direct_use_skill(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [5, skill_id, 0, buff_id, 1] if *skill_id > 0 && *buff_id > 0
    ) || paid_ultimate::parse(behavior).is_some()
}

pub(super) fn supports_direct_use_skill_two(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [skill_id, 0, 0, extra_kind]
            if *skill_id > 0
                && skill_kind_from_is_extra(*extra_kind) == Some(ExtraSkillKind::Reinforced)
    ) && behavior.raw_args.len() <= 4
}

pub(super) fn supports_random_skill(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.raw_args.as_slice(),
        [raw] if weighted_skills(raw).is_some()
    )
}

pub(super) fn supports_drive(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [1, 1, 0])
}

pub(super) fn supports_consume_buff_use_skill(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_id, amount, skill_id, _]
        if *buff_id > 0 && *amount > 0 && *skill_id > 0)
}

pub(super) fn supports_consume_buff_use_skill2(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_id, amount, group, star]
    if *buff_id > 0
        && *amount > 0
        && match group {
            1 | 2 => (1..=3).contains(star),
            3 => *star == 0,
            _ => false,
        })
}

pub(super) fn supports_consume_buff_use_skill3(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_id, amount, skill_id]
        if *buff_id > 0 && *amount > 0 && *skill_id > 0)
}

pub(super) fn supports_consume_target_buff_use_skill(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_id, 1, skill_id]
        if *buff_id > 0 && *skill_id > 0)
}

pub(super) fn supports_remove_buff_use_skill(behavior: &ParsedBehavior) -> bool {
    remove_buff_skill_choices(behavior).is_some()
}

pub(super) fn supports_direct_no_action_skill(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [skill_id] | [skill_id, _] if *skill_id > 0)
}

pub(super) fn supports_nested_skill(behavior: &ParsedBehavior) -> bool {
    (behavior.raw_args.is_empty() || behavior.raw_args.len() == 1)
        && matches!(behavior.args.as_slice(), [skill_id] if *skill_id > 0)
}

// A trailing 0 casts like the one-argument form; the meaning of 1 is still unknown.
pub(super) fn supports_not_extra_skill(behavior: &ParsedBehavior) -> bool {
    behavior.raw_args.len() <= 2
        && matches!(behavior.args.as_slice(), [skill_id] | [skill_id, 0] if *skill_id > 0)
}

pub(super) fn supports_direct_skill_card(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [skill_id, 0] if *skill_id > 0)
}

pub(super) fn supports_group_and_star_skill(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [group, star, ..] if match group {
        1 | 2 => (1..=3).contains(star),
        3 => matches!(star, 0 | 1 | 4),
        _ => false,
    })
}

fn crystal_reuse_kind(raw: i32) -> Option<EmanationKind> {
    // 4.0.0 config encodes Beryl's Blue CrystalReuse lane as 10 alongside legacy 1.
    match raw {
        10 => Some(EmanationKind::Blue),
        other => EmanationKind::from_id(other),
    }
}

pub(super) fn supports_crystal_reuse(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [chance, skill_id, crystal_type]
        if (1..=1000).contains(chance)
            && *skill_id > 0
            && crystal_reuse_kind(*crystal_type).is_some())
}

impl BehaviorHandler for Handler {
    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        if slot.behavior.spec.kind == BehaviorKind::DirectUseSkill {
            let skill_id = slot.behavior.arg(0)?;
            let target = direct::aim(&context, slot, catalog, skill_id);
            let cast = defeat_counter::cast(&context, catalog, slot, skill_id, target)
                .unwrap_or_else(|| {
                    direct::cast_direct_use_skill(&context, Some(catalog), skill_id, target)
                });
            return Some(vec![cast]);
        }
        let repeat = ultimate_repeat::UltimateRepeat::from_slot(slot);
        let mut ops = Self::emit_ops(context, &slot.behavior)?;
        if let Some(repeat) = repeat {
            repeat.mark_casts(&mut ops);
        }
        Some(ops)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        match behavior.spec.kind {
            BehaviorKind::ConsumeBuffUseSkill => {
                let [buff_id, amount, skill_id, extra_kind] = behavior.args.as_slice() else {
                    return None;
                };
                if context
                    .managers
                    .buff
                    .buff_id_amount(context.source_uid, *buff_id)
                    < *amount
                {
                    return Some(Vec::new());
                }
                let origin = super::command_origin(behavior)?;
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                invocation.extra_skill_kind = skill_kind_from_is_extra(*extra_kind);
                if invocation
                    .extra_skill_kind
                    .is_some_and(|kind| kind.is_extra_action())
                {
                    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
                }
                Some(vec![
                    RuleOp::Skill(invocation),
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                        origin,
                        target_uid: context.source_uid,
                        selector: BuffSelector::ExactId(*buff_id),
                        amount: *amount,
                        depleted: DepletedBuff::Remove,
                    }))),
                ])
            }
            BehaviorKind::ConsumeBuffUseSkill2 => {
                let [buff_id, amount, group, star] = behavior.args.as_slice() else {
                    return None;
                };
                if context
                    .managers
                    .buff
                    .buff_id_amount(context.source_uid, *buff_id)
                    < *amount
                {
                    return Some(Vec::new());
                }
                let Some(skill_id) = loadout_skill(context.pool, context.source_uid, *group, *star)
                else {
                    return Some(Vec::new());
                };
                let origin = super::command_origin(behavior)?;
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                if matches!(context.event,
                    Some(BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change))
                        if change.target_uid == context.source_uid
                            && change.buff_id == *buff_id
                            && change.after_amount > change.before_amount)
                {
                    invocation.extra_skill_kind = Some(ExtraSkillKind::FollowUp);
                }
                Some(vec![
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                        origin,
                        target_uid: context.source_uid,
                        selector: BuffSelector::ExactId(*buff_id),
                        amount: *amount,
                        depleted: DepletedBuff::Remove,
                    }))),
                    RuleOp::Skill(invocation),
                ])
            }
            BehaviorKind::ConsumeBuffUseSkill3 => {
                let [buff_id, amount, skill_id] = behavior.args.as_slice() else {
                    return None;
                };
                if context
                    .managers
                    .buff
                    .buff_id_amount(context.source_uid, *buff_id)
                    < *amount
                {
                    return Some(Vec::new());
                }
                let origin = super::command_origin(behavior)?;
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                Some(vec![
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                        origin,
                        target_uid: context.source_uid,
                        selector: BuffSelector::ExactId(*buff_id),
                        amount: *amount,
                        depleted: DepletedBuff::Remove,
                    }))),
                    RuleOp::Skill(invocation),
                ])
            }
            BehaviorKind::ConsumeTargetBuffUseSkill => {
                let [buff_id, amount, skill_id] = behavior.args.as_slice() else {
                    return None;
                };
                // "When other allies cast an incantation actively": a played attack incantation,
                // while the consumed mark owns the follow-up's enemy target.
                if !matches!(
                    context.event,
                    Some(crate::engine::event::payload::BattleEvent::AllyAction(action))
                        if action.card_index > 0
                            && action.is_attack
                            && action.mode
                                == crate::engine::skill::action::SkillExecutionMode::Active
                            && action.source_uid != context.source_uid
                ) {
                    return Some(Vec::new());
                }
                let target_uid = if context
                    .managers
                    .buff
                    .buff_id_amount(context.target_uid, *buff_id)
                    >= *amount
                {
                    context.target_uid
                } else {
                    let mut targets = context
                        .pool
                        .enemies(context.source_uid, true)
                        .iter()
                        .map(|target| target.uid)
                        .filter(|target_uid| {
                            context.managers.buff.buff_id_amount(*target_uid, *buff_id) >= *amount
                        });
                    match (targets.next(), targets.next()) {
                        (Some(target_uid), None) => target_uid,
                        (None, _) => return Some(Vec::new()),
                        (Some(_), Some(_)) => return None,
                    }
                };
                let origin = super::command_origin(behavior)?;
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                invocation.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
                invocation.extra_skill_kind = Some(ExtraSkillKind::FollowUp);
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
                Some(vec![
                    RuleOp::Skill(invocation),
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                        origin,
                        target_uid,
                        selector: BuffSelector::ExactId(*buff_id),
                        amount: *amount,
                        depleted: DepletedBuff::RemoveWithZeroLayer,
                    }))),
                ])
            }
            BehaviorKind::RemoveBuffUseSkill => {
                let base_minimum = behavior.arg(1)?;
                let base_maximum = behavior.arg(2)?;
                let (minimum, maximum, modifier_consumes) =
                    crate::engine::skill::buff_act::change_remove_buff_use_skill_param::adjust_range(
                        context.managers,
                        context.source_uid,
                        base_minimum,
                        base_maximum,
                    )?;
                let (buff_id, _, choices) =
                    remove_buff_skill_choices_in_range(behavior, minimum, maximum)?;
                let available = context
                    .managers
                    .buff
                    .buff_id_amount(context.source_uid, buff_id);
                if available <= 0
                    || (available < minimum
                        && (modifier_consumes.is_empty() || minimum <= base_minimum))
                {
                    return Some(Vec::new());
                }
                let scripted = context
                    .determinism
                    .has_scripted_random_skill(&behavior.arg_list(3)?);
                let choices = if available < minimum {
                    let skill_id = *behavior
                        .arg_list(3)?
                        .get(available.saturating_sub(1) as usize)?;
                    vec![(available, skill_id, 1)]
                } else {
                    choices
                        .into_iter()
                        .take_while(|(amount, _, _)| *amount <= available)
                        .collect()
                };
                let (amount, skill_id) =
                    choose_removed_buff_skill(context.determinism, &choices, scripted)?;
                let origin = super::command_origin(behavior)?;
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id,
                    }
                    .into();
                if let Some(BattleEvent::AllyAction(action)) = context.event
                    && action.target_uid != 0
                {
                    invocation.target =
                        crate::engine::skill::action::SkillTarget::Explicit(action.target_uid);
                }
                invocation.extra_skill_kind = skill_kind_from_is_extra(
                    crate::engine::skill::effect::catalog::configured_extra_kind(skill_id),
                );
                if invocation
                    .extra_skill_kind
                    .is_some_and(|kind| kind.is_extra_action())
                {
                    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
                }
                let mut ops = vec![
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                        origin,
                        target_uid: context.source_uid,
                        selector: BuffSelector::ExactId(buff_id),
                        amount,
                        depleted: DepletedBuff::Remove,
                    }))),
                    RuleOp::Skill(invocation),
                ];
                ops.extend(modifier_consumes);
                Some(ops)
            }
            BehaviorKind::ConsumePowerDirectUseSkill => {
                let [cost, skill_id] = behavior.args.as_slice() else {
                    return Some(Vec::new());
                };
                if *cost <= 0
                    || *skill_id <= 0
                    || context
                        .managers
                        .eureka
                        .get(context.source_uid, EUREKA_RESOURCE_ID)
                        .current
                        < *cost
                {
                    return Some(Vec::new());
                }
                let origin = super::command_origin(behavior)?;
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                Some(vec![
                    RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(EurekaChange {
                        origin,
                        source_uid: context.source_uid,
                        target_uid: context.source_uid,
                        power_id: EUREKA_RESOURCE_ID,
                        delta: -*cost,
                        effect_type: sonettobuf::effect_type_enum::EffectType::Powerchange as i32,
                    }))),
                    RuleOp::Skill(invocation),
                ])
            }
            BehaviorKind::PerConsumeExPointDirectUseSkill => {
                if let Some(rule) = paid_ultimate::parse(behavior) {
                    return Some(rule.emit(context, super::command_origin(behavior)?));
                }
                let [5, skill_id, 0, buff_id, 1] = behavior.args.as_slice() else {
                    return Some(Vec::new());
                };
                if *skill_id <= 0
                    || *buff_id <= 0
                    || ExPointKind::from_wire(context.managers.ex_point.kind(context.source_uid))
                        != ExPointKind::Common
                    || context.managers.ex_point.get(context.source_uid) < 5
                {
                    return Some(Vec::new());
                }
                let origin = super::command_origin(behavior)?;
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                let action = invocation.plan;
                Some(vec![
                    RuleOp::Skill(invocation),
                    RuleOp::DebitUltimate {
                        action,
                        cost: ExPointCommand::Spend(ExPointChange {
                            origin,
                            source_uid: context.source_uid,
                            target_uid: context.source_uid,
                            delta: -5,
                            config_effect: 0,
                            effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange
                                as i32,
                        }),
                    },
                ])
            }
            BehaviorKind::ReboundBefore => {
                let Some(BattleEvent::SkillAction(action)) = context.event else {
                    return Some(Vec::new());
                };
                let owner = context.source_uid;
                if !action.is_attack
                    || action.ignore_riposte
                    || !action.target_uids.contains(&owner)
                    || context.pool.team_type(owner) == context.pool.team_type(action.source_uid)
                    || context.managers.hp.current(owner) <= 0
                    || context.managers.hp.current(action.source_uid) <= 0
                    || context.managers.buff.blocks_card(owner, 0, false)
                    || skill_kind_from_is_extra(action.extra_skill_kind)
                        == Some(ExtraSkillKind::Riposte)
                {
                    return Some(Vec::new());
                }
                let mut cast =
                    direct::invocation(&context, None, behavior.arg(0)?, action.source_uid);
                cast.extra_skill_kind = Some(ExtraSkillKind::Riposte);
                Some(vec![RuleOp::Skill(cast)])
            }
            BehaviorKind::DirectUseSkill => Some(vec![direct::cast_direct_use_skill(
                &context,
                None,
                behavior.arg(0)?,
                context.target_uid,
            )]),
            BehaviorKind::DirectUseSkill2 => {
                let [skill_id, _, _, _] = behavior.args.as_slice() else {
                    return None;
                };
                if *skill_id <= 0 {
                    return None;
                }
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::DirectUseSkillPrev => {
                if context.target.active_skill_source_uid == 0
                    || context.target.active_skill_id == 0
                {
                    return Some(Vec::new());
                }
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.target.active_skill_source_uid,
                        skill_id: context.target.active_skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::Direct;
                invocation.start = crate::engine::skill::action::SkillStart::AfterCurrentAction;
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::DirectUseSkillCard => {
                let [skill_id, 0] = behavior.args.as_slice() else {
                    return None;
                };
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
                invocation.card_index = context.target.active_card_index;
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::DirectUseSkillNoAct2 => direct_no_action_skill(context, behavior),
            BehaviorKind::DirectUseSkillNotExtra => {
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: behavior.arg(0)?,
                    }
                    .into();
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::Direct;
                let aim = context.target_uid;
                let stale_aim = context.pool.team_type(aim).is_some()
                    && context
                        .pool
                        .entity(aim)
                        .is_none_or(|target| target.current_hp <= 0);
                if !stale_aim {
                    invocation.target = crate::engine::skill::action::SkillTarget::Explicit(aim);
                    invocation.frame_target = Some(aim);
                }
                invocation.target_observed_extra_action = Some(false);
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::FreeUltimate => free_ultimate::cast(context),
            BehaviorKind::DirectUseGroupAndStarSkill => {
                let [group, star, ..] = behavior.args.as_slice() else {
                    return Some(Vec::new());
                };
                let Some(skill_id) =
                    skill_from_group_and_star(context.pool, context.source_uid, *group, *star)
                else {
                    return Some(Vec::new());
                };
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                invocation.extra_skill_kind =
                    skill_kind_from_is_extra(nested_skill_kind(&behavior.args));
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::RandomUseSkill => {
                let Some(skill_id) = choose_weighted_skill(context.determinism, behavior) else {
                    return Some(Vec::new());
                };
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id,
                    }
                    .into();
                invocation.target =
                    crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::Drive => {
                let Some(skill_id) =
                    choose_drive_skill(context.pool, context.target_uid, context.determinism)
                else {
                    return Some(Vec::new());
                };
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.target_uid,
                        skill_id,
                    }
                    .into();
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::CrystalReuse => {
                let [chance, skill_id, crystal_type] = behavior.args.as_slice() else {
                    return Some(Vec::new());
                };
                let Some(kind) = crystal_reuse_kind(*crystal_type) else {
                    return Some(Vec::new());
                };
                let count = context
                    .managers
                    .emanation
                    .count(context.source_uid, kind)
                    .max(0);
                let configured_chance = chance.saturating_mul(count);
                if *skill_id <= 0 || configured_chance <= 0 {
                    return Some(Vec::new());
                }
                if !context.determinism.roll_crystal_reuse(
                    context.source_uid,
                    context.active_skill_id,
                    *skill_id,
                    configured_chance,
                ) {
                    return Some(Vec::new());
                }
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: context.source_uid,
                        skill_id: *skill_id,
                    }
                    .into();
                if let Some(primary_target) = context.target.active_skill_primary_target {
                    invocation.target =
                        crate::engine::skill::action::SkillTarget::Explicit(primary_target);
                }
                invocation.extra_skill_kind = skill_kind_from_is_extra(
                    crate::engine::skill::effect::catalog::configured_extra_kind(*skill_id),
                );
                invocation.start = crate::engine::skill::action::SkillStart::AfterCurrentAction;
                if invocation
                    .extra_skill_kind
                    .is_some_and(|kind| kind.is_extra_action())
                {
                    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
                }
                Some(vec![RuleOp::Skill(invocation)])
            }
            BehaviorKind::ConsumePowerUseSkill => {
                let [cost, skill_id] = behavior.args.as_slice() else {
                    return Some(Vec::new());
                };
                if *cost <= 0 || *skill_id <= 0 {
                    return Some(Vec::new());
                }
                let iterations = context
                    .managers
                    .eureka
                    .get(context.source_uid, EUREKA_RESOURCE_ID)
                    .current
                    / *cost;
                if iterations <= 0 {
                    return Some(Vec::new());
                }
                let origin = super::command_origin(behavior)?;
                let mut ops = Vec::with_capacity(iterations as usize * 2);
                for _ in 0..iterations {
                    ops.push(RuleOp::Command(BattleCommand::Eureka(
                        EurekaCommand::Change(EurekaChange {
                            origin,
                            source_uid: context.source_uid,
                            target_uid: context.source_uid,
                            power_id: EUREKA_RESOURCE_ID,
                            delta: -*cost,
                            effect_type: sonettobuf::effect_type_enum::EffectType::Powerchange
                                as i32,
                        }),
                    )));
                    let mut invocation: crate::engine::skill::action::SkillInvocation =
                        crate::engine::skill::action::SkillRequest {
                            source_uid: context.source_uid,
                            skill_id: *skill_id,
                        }
                        .into();
                    invocation.extra_skill_kind = Some(ExtraSkillKind::ExtraAction);
                    invocation.mode = crate::engine::skill::action::SkillExecutionMode::NestedExtra;
                    ops.push(RuleOp::Skill(invocation));
                }
                Some(ops)
            }
            _ => None,
        }
    }

    fn supports_slot(slot: &crate::engine::skill::effect::SkillEffectSlot) -> bool {
        slot.behavior.spec.kind != BehaviorKind::PerConsumeExPointDirectUseSkill
            || paid_ultimate::parse(&slot.behavior).is_none()
            || paid_ultimate::supports_slot(slot)
    }

    fn output_owner(behavior: &ParsedBehavior, op: &RuleOp, _index: usize) -> Option<OutputOwner> {
        (behavior.spec.kind == BehaviorKind::ConsumeTargetBuffUseSkill
            && matches!(op, RuleOp::Command(BattleCommand::Buff(_))))
        .then_some(OutputOwner::Parent)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        references(behavior)
    }
}

fn references(behavior: &ParsedBehavior) -> RuleReferences {
    let skills = match behavior.spec.kind {
        BehaviorKind::ConsumeBuffUseSkill
        | BehaviorKind::ConsumeBuffUseSkill3
        | BehaviorKind::ConsumeTargetBuffUseSkill => behavior.arg(2).into_iter().collect(),
        BehaviorKind::RemoveBuffUseSkill => behavior
            .arg_list(3)
            .unwrap_or_default()
            .iter()
            .copied()
            .filter(|skill_id| *skill_id > 0)
            .collect(),
        BehaviorKind::ConsumePowerUseSkill | BehaviorKind::ConsumePowerDirectUseSkill => {
            behavior.arg(1).into_iter().collect()
        }
        BehaviorKind::PerConsumeExPointDirectUseSkill
            if supports_per_consume_ex_point_direct_use_skill(behavior) =>
        {
            behavior.arg(1).into_iter().collect()
        }
        BehaviorKind::DirectUseSkill
        | BehaviorKind::DirectUseSkill2
        | BehaviorKind::ReboundBefore
        | BehaviorKind::DirectUseSkillCard
        | BehaviorKind::DirectUseSkillNoAct
        | BehaviorKind::DirectUseSkillNoAct2
        | BehaviorKind::DirectUseSkillNotExtra => behavior.arg(0).into_iter().collect(),
        BehaviorKind::RandomUseSkill => behavior
            .raw_args
            .first()
            .and_then(|raw| weighted_skills(raw))
            .unwrap_or_default()
            .into_iter()
            .map(|(skill_id, _)| skill_id)
            .collect(),
        BehaviorKind::CrystalReuse => behavior.arg(1).into_iter().collect(),
        _ => Vec::new(),
    };
    let buffs = match behavior.spec.kind {
        BehaviorKind::ConsumeBuffUseSkill
        | BehaviorKind::ConsumeBuffUseSkill2
        | BehaviorKind::ConsumeBuffUseSkill3
        | BehaviorKind::ConsumeTargetBuffUseSkill => behavior.arg(0).into_iter().collect(),
        BehaviorKind::RemoveBuffUseSkill => behavior.arg(0).into_iter().collect(),
        BehaviorKind::PerConsumeExPointDirectUseSkill
            if supports_per_consume_ex_point_direct_use_skill(behavior) =>
        {
            behavior.arg(3).into_iter().collect()
        }
        _ => Vec::new(),
    };
    RuleReferences {
        skills,
        buffs,
        models: Vec::new(),
        summons: Vec::new(),
    }
}

type RemoveBuffSkillChoices = (i32, i32, Vec<(i32, i32, usize)>);

fn remove_buff_skill_choices(behavior: &ParsedBehavior) -> Option<RemoveBuffSkillChoices> {
    remove_buff_skill_choices_in_range(behavior, behavior.arg(1)?, behavior.arg(2)?)
}

fn remove_buff_skill_choices_in_range(
    behavior: &ParsedBehavior,
    minimum: i32,
    maximum: i32,
) -> Option<RemoveBuffSkillChoices> {
    let buff_id = behavior.arg(0)?;
    let base_minimum = behavior.arg(1)?;
    let base_maximum = behavior.arg(2)?;
    let skills = behavior.arg_list(3)?;
    let weights = behavior.arg_list(4)?;
    let count = usize::try_from(base_maximum.checked_sub(base_minimum)?.checked_add(1)?).ok()?;
    if buff_id <= 0
        || base_minimum <= 0
        || base_maximum < base_minimum
        || minimum <= 0
        || maximum < minimum
        || maximum.checked_sub(minimum)? != base_maximum.checked_sub(base_minimum)?
        || weights.len() != count
        || skills.len() < maximum as usize
        || skills.iter().any(|skill_id| *skill_id <= 0)
    {
        return None;
    }
    let choices = (minimum..=maximum)
        .zip(weights)
        .map(|(amount, weight)| {
            let skill_id = *skills.get(amount.saturating_sub(1) as usize)?;
            (skill_id > 0 && weight > 0).then_some((amount, skill_id, weight as usize))
        })
        .collect::<Option<Vec<_>>>()?;
    (choices.len() == count).then_some((buff_id, minimum, choices))
}

fn choose_removed_buff_skill(
    determinism: &mut RoundDeterminism,
    choices: &[(i32, i32, usize)],
    scripted: bool,
) -> Option<(i32, i32)> {
    let candidates = choices
        .iter()
        .map(|(_, skill_id, _)| *skill_id)
        .collect::<Vec<_>>();
    if let Some(skill_id) = determinism.take_random_skill(&candidates) {
        return choices
            .iter()
            .find(|(_, candidate, _)| *candidate == skill_id)
            .map(|(amount, _, _)| (*amount, skill_id));
    }
    if scripted {
        return None;
    }
    let mut roll =
        determinism.lua_random_index(choices.iter().map(|(_, _, weight)| *weight).sum())?;
    for (amount, skill_id, weight) in choices {
        if roll < *weight {
            return Some((*amount, *skill_id));
        }
        roll -= weight;
    }
    None
}

fn direct_no_action_skill(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let mut invocation: crate::engine::skill::action::SkillInvocation =
        crate::engine::skill::action::SkillRequest {
            source_uid: context.source_uid,
            skill_id: behavior.arg(0)?,
        }
        .into();
    invocation.target = crate::engine::skill::action::SkillTarget::Explicit(context.target_uid);
    Some(vec![RuleOp::Skill(invocation)])
}

pub fn resolve_targets(
    skill_id: i32,
    source_uid: i64,
    target_code: i32,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    behavior: &ParsedBehavior,
) -> Option<Vec<i64>> {
    if behavior.spec.kind != BehaviorKind::DirectUseSkill || target_code != 201 {
        return None;
    }
    let candidates = pool
        .main_allies(source_uid)
        .iter()
        .filter(|entity| entity.uid != source_uid)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    if let Some(targets) = determinism.take_skill_targets(skill_id, source_uid, target_code)
        && !targets.is_empty()
        && targets.iter().all(|target| candidates.contains(target))
    {
        return Some(targets);
    }
    Some(
        determinism
            .lua_random_index(candidates.len())
            .map(|index| vec![candidates[index]])
            .unwrap_or_default(),
    )
}

fn weighted_skills(raw: &str) -> Option<Vec<(i32, usize)>> {
    raw.split('&')
        .map(|choice| {
            let (skill, weight) = choice.split_once(':')?;
            let skill = skill.parse().ok()?;
            let weight = weight.parse().ok()?;
            (skill > 0 && weight > 0).then_some((skill, weight))
        })
        .collect()
}

fn choose_weighted_skill(
    determinism: &mut RoundDeterminism,
    behavior: &ParsedBehavior,
) -> Option<i32> {
    let choices = behavior
        .raw_args
        .first()
        .and_then(|raw| weighted_skills(raw))?;
    let candidates = choices
        .iter()
        .map(|(skill_id, _)| *skill_id)
        .collect::<Vec<_>>();
    if let Some(skill_id) = determinism.take_random_skill(&candidates) {
        return Some(skill_id);
    }
    if determinism.has_scripted_random_skill(&candidates) {
        return None;
    }
    let mut roll =
        determinism.lua_random_index(choices.iter().map(|(_, weight)| *weight).sum::<usize>())?;
    for (skill_id, weight) in choices {
        if roll < weight {
            return Some(skill_id);
        }
        roll -= weight;
    }
    None
}

fn choose_drive_skill(
    pool: &TargetPool,
    source_uid: i64,
    determinism: &mut RoundDeterminism,
) -> Option<i32> {
    let source = pool.entity(source_uid)?;
    let candidates = source
        .skill_group1
        .first()
        .into_iter()
        .chain(source.skill_group2.first())
        .copied()
        .filter(|skill_id| pool.catalog().skill_is_attack(*skill_id))
        .collect::<Vec<_>>();
    if let Some(skill_id) = determinism.take_random_skill(&candidates) {
        return Some(skill_id);
    }
    if determinism.has_scripted_random_skill(&candidates) {
        return None;
    }
    determinism
        .lua_random_index(candidates.len())
        .map(|index| candidates[index])
}

fn nested_skill_kind(args: &[i32]) -> i32 {
    args.get(3)
        .copied()
        .unwrap_or_else(|| ExtraSkillKind::ExtraAction.id())
}

pub(super) fn skill_from_group_and_star(
    pool: &TargetPool,
    source_uid: i64,
    group: i32,
    star: i32,
) -> Option<i32> {
    let source = pool.entity(source_uid)?;
    if group == 3 {
        return (source.ex_skill > 0).then_some(source.ex_skill);
    }
    if let Some(skill_id) = loadout_skill(pool, source_uid, group, star) {
        return Some(skill_id);
    }
    if pool
        .catalog()
        .game_data()
        .monster
        .get(source.model_id)
        .is_some()
    {
        return None;
    }
    let configured = match group {
        1 => Skill::get_skill_groups_with_destiny(source.model_id, 0, None).0,
        2 => Skill::get_skill_groups_with_destiny(source.model_id, 0, None).1,
        _ => return None,
    };
    configured.get(star.saturating_sub(1) as usize).copied()
}

fn loadout_skill(pool: &TargetPool, source_uid: i64, group: i32, star: i32) -> Option<i32> {
    let source = pool.entity(source_uid)?;
    let skills = match group {
        1 => &source.skill_group1,
        2 => &source.skill_group2,
        3 => return (source.ex_skill > 0).then_some(source.ex_skill),
        _ => return None,
    };
    skills.get(star.saturating_sub(1) as usize).copied()
}

#[cfg(test)]
mod tests;
