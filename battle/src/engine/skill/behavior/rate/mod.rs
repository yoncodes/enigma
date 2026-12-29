use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        conduit::ConduitCommand,
        ex_point::{ExPointChange, ExPointCommand, LowestExPointChange},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        action::{
            PostImmediateTargetBuffModifier, SkillModifiers, SkillRateModifier, SkillRequest,
        },
        behavior::{
            AttackModifierContext, BehaviorOpContext, classify::BehaviorKind,
            registry::BehaviorHandler,
        },
        condition::{
            ParsedCondition, ParsedConditionKind, conditions_fire_count,
            registry as condition_registry, satisfied_conditions,
        },
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::output::{BattleCommand, RuleOp},
        target::{TargetContext, TargetPool, TargetResolver},
    },
};

pub(super) struct Handler;

pub(crate) mod card_rank_buff;
mod opening_might;
pub(crate) mod skill_rate_up_buff_type;
pub(crate) mod target_buff_type;

impl BehaviorHandler for Handler {
    fn emit_ops(
        context: BehaviorOpContext<'_>,
        behavior: &ParsedBehavior,
    ) -> Option<Vec<crate::engine::skill::rule::output::RuleOp>> {
        if behavior.spec.kind == BehaviorKind::ConduitPowerUp {
            return conduit_power_up_ops(context, behavior);
        }
        if behavior.spec.kind == BehaviorKind::ConduitRateByConsumedPower {
            let [_, _, rate, threshold, _, _, threshold_rate] = behavior.args.as_slice() else {
                return None;
            };
            let consumed = context
                .managers
                .conduit
                .consumed_for_skill(context.source_uid, context.active_skill_id)?;
            let bonus = if *threshold <= consumed {
                *threshold_rate
            } else {
                0
            };
            let delta = consumed.saturating_mul(rate.saturating_add(bonus));
            if delta != 0 {
                context.modifiers.rates.push(SkillRateModifier::fixed(
                    0,
                    behavior.spec.key.opcode,
                    delta,
                    true,
                ));
            }
            return Some(vec![
                crate::engine::skill::rule::output::RuleOp::EffectMarker(
                    crate::engine::skill::rule::output::EffectMarker::new(
                        context.source_uid,
                        sonettobuf::effect_type_enum::EffectType::Twinsupcount as i32,
                        consumed,
                        behavior.spec.key.opcode,
                    ),
                ),
            ]);
        }
        if behavior.spec.kind == BehaviorKind::CrystalAddSkillRate {
            let [all_rate, raw_limit, focus_rate, buff_id, buff_layer] = behavior.args.as_slice()
            else {
                return None;
            };
            let crystal_count = context
                .managers
                .emanation
                .count(
                    context.source_uid,
                    crate::engine::manager::emanation::EmanationKind::Purple,
                )
                .max(0);
            let gauge_key = crate::engine::mechanic::lingering_glow::key(context.source_team);
            if *all_rate != 0 && crystal_count > 0 {
                context.modifiers.rates.push(SkillRateModifier::new(
                    0,
                    behavior.spec.key.opcode,
                    crate::engine::skill::action::SkillRateAmount::gauge_current(
                        gauge_key,
                        *raw_limit / 1000,
                        *all_rate,
                        crystal_count,
                    ),
                    crystal_rate_career_scaled(behavior.spec.kind, false),
                ));
            }
            if *focus_rate != 0
                && crystal_count > 0
                && let Some(target_uid) = first_enemy_with_highest_buff_amount(
                    context.pool,
                    context.managers,
                    context.source_uid,
                    *buff_id,
                )
            {
                context.modifiers.rates.push(SkillRateModifier::new(
                    target_uid,
                    behavior.spec.key.opcode,
                    crate::engine::skill::action::SkillRateAmount::gauge_current(
                        gauge_key,
                        *raw_limit / 1000,
                        *focus_rate,
                        crystal_count,
                    ),
                    crystal_rate_career_scaled(behavior.spec.kind, true),
                ));
            }
            if crystal_count > 0 {
                context.modifiers.post_immediate_target_buffs.push(
                    PostImmediateTargetBuffModifier {
                        origin: super::command_origin(behavior)?,
                        buff_id: *buff_id,
                        amount: crystal_count.saturating_mul(*buff_layer),
                    },
                );
            }
            return Some(Vec::new());
        }
        if behavior.spec.kind == BehaviorKind::CrystalAddCardRank {
            let (all_rate, focus_rate) =
                crystal_fixed_skill_rates(context.managers, context.source_uid, &behavior.args)?;
            if all_rate != 0 {
                context.modifiers.rates.push(SkillRateModifier::fixed(
                    0,
                    behavior.spec.key.opcode,
                    all_rate,
                    crystal_rate_career_scaled(behavior.spec.kind, false),
                ));
            }
            if focus_rate != 0 && context.target.runtime_target_uid != 0 {
                context.modifiers.rates.push(SkillRateModifier::fixed(
                    context.target.runtime_target_uid,
                    behavior.spec.key.opcode,
                    focus_rate,
                    crystal_rate_career_scaled(behavior.spec.kind, true),
                ));
            }
            return Some(Vec::new());
        }
        if behavior.spec.kind == BehaviorKind::HeatScaleAddSkillRate {
            let [divisor, rate, limit] = behavior.args.as_slice() else {
                return None;
            };
            if context.active_skill_id != 0 && *divisor > 0 && *rate > 0 && *limit > 0 {
                context.modifiers.rates.push(SkillRateModifier::new(
                    if context.target_uid == context.source_uid {
                        0
                    } else {
                        context.target_uid
                    },
                    behavior.spec.key.opcode,
                    crate::engine::skill::action::SkillRateAmount::gauge_scaled(
                        crate::engine::mechanic::lingering_glow::key(context.source_team),
                        *limit,
                        *rate,
                        *divisor,
                    ),
                    true,
                ));
            }
            return Some(Vec::new());
        }
        if behavior.spec.kind == BehaviorKind::SkillRateUpBySelfBuffType
            && behavior
                .spec
                .is(crate::engine::skill::behavior::registry::SKILL_RATE_UP_BY_SELF_BUFF_TYPE_KEY)
        {
            let [buff_type, rate] = behavior.args.as_slice() else {
                return None;
            };
            if context.active_skill_id != 0 && *buff_type > 0 && *rate > 0 {
                context.modifiers.rates.push(SkillRateModifier::new(
                    if context.target_uid == context.source_uid {
                        0
                    } else {
                        context.target_uid
                    },
                    behavior.spec.key.opcode,
                    crate::engine::skill::action::SkillRateAmount::self_buff_type_amount(
                        context.source_uid,
                        *buff_type,
                        *rate,
                    ),
                    true,
                ));
            }
            return Some(Vec::new());
        }
        if behavior.spec.kind == BehaviorKind::AddSkillRateByTargetCount {
            let rate = behavior.arg(0)?;
            let enemy_count = i32::try_from(
                context
                    .pool
                    .enemies(context.source_uid, false)
                    .iter()
                    .filter(|enemy| context.managers.hp.current(enemy.uid) > 0)
                    .count(),
            )
            .ok()?;
            if context.active_skill_id != 0 && rate != 0 && enemy_count > 0 {
                context.modifiers.rates.push(SkillRateModifier::fixed(
                    0,
                    behavior.spec.key.opcode,
                    rate.saturating_mul(enemy_count),
                    true,
                ));
            }
            return Some(Vec::new());
        }
        if behavior.spec.kind == BehaviorKind::SkillRateUp2 {
            if context.active_skill_id == 0 {
                return Some(Vec::new());
            }
            let runtime_target = context.target.runtime_target_uid;
            let mut targets = context
                .pool
                .field_enemies(context.source_uid)
                .into_iter()
                .map(|enemy| enemy.uid)
                .collect::<Vec<_>>();
            if runtime_target != 0 && !targets.contains(&runtime_target) {
                targets.insert(0, runtime_target);
            }
            for target_uid in targets {
                let delta = status_skill_rate(&context.managers.buff, target_uid, behavior);
                if delta != 0 {
                    context.modifiers.rates.push(SkillRateModifier::fixed(
                        target_uid,
                        behavior.spec.key.opcode,
                        delta,
                        true,
                    ));
                }
            }
            return Some(Vec::new());
        }
        if behavior.spec.kind == BehaviorKind::ConsumeExPointAddAttr {
            return consume_ex_point_ops(context, behavior);
        }
        let additional_moxie = context.target.additional_moxie;
        emit(
            context.modifiers,
            context.source_uid,
            context.target_uid,
            Some(context.managers),
            context.active_skill_id,
            additional_moxie,
            behavior,
        )
        .then(Vec::new)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        _: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        if slot.behavior.spec.kind == BehaviorKind::AttrFix
            && let Some(op) = opening_might::operation(&context, slot)
        {
            return Some(vec![op]);
        }
        Self::emit_ops(context, &slot.behavior)
    }

    fn collect_attack_modifier(
        context: AttackModifierContext<'_>,
        behavior: &ParsedBehavior,
    ) -> bool {
        if behavior
            .spec
            .is(crate::engine::skill::behavior::registry::ATTR_FIX_KEY)
        {
            let op = context.operation;
            attr_fix(
                op.modifiers,
                op.active_skill_id,
                behavior,
                context.targets_caster,
            );
            return true;
        }
        if behavior.spec.kind == BehaviorKind::ConsumeExPointAddAttr
            && context.owner_skill_id != context.operation.active_skill_id
        {
            return false;
        }
        if behavior.spec.kind != BehaviorKind::BulletCritRateAlter {
            return Self::emit_ops(context.operation, behavior).is_some();
        }
        let [base_rate, bonus_rate, max_count] = behavior.args.as_slice() else {
            return false;
        };
        let Some(group_ids) = bullet_groups(context.conditions) else {
            return false;
        };
        let count = context
            .operation
            .managers
            .buff
            .buff_group_type_count(context.operation.source_uid, group_ids)
            .min(*max_count);
        context.operation.modifiers.bullet_crit_conversion_rate += base_rate + bonus_rate * count;
        true
    }

    fn validate_slot(
        slot: &SkillEffectSlot,
        _: &str,
    ) -> Result<(), crate::engine::skill::behavior::registry::BehaviorConfigError> {
        if round_start::supports_slot(slot) {
            Ok(())
        } else {
            Err(crate::engine::skill::behavior::registry::BehaviorConfigError::Unsupported)
        }
    }

    fn supports_slot(slot: &SkillEffectSlot) -> bool {
        if !round_start::supports_slot(slot) {
            return false;
        }
        slot.behavior.spec.kind != BehaviorKind::ConsumeExPointAddAttr
            || (slot.target.code == crate::engine::skill::target::request::SOURCE_TARGET_CODE
                && slot.condition_target.code
                    == crate::engine::skill::target::request::SOURCE_TARGET_CODE
                && slot.target.raw.is_empty()
                && slot.condition_target.raw.is_empty()
                && !slot.target_from_condition
                && matches!(
                    slot.conditions.as_slice(),
                    [condition]
                        if crate::engine::skill::condition::registry::SKILL_ACTION_START_KEY
                            .matches(condition.opcode, &condition.type_name)
                            && condition.raw_args.is_empty()
                            && matches!(
                                condition.kind,
                                ParsedConditionKind::None(
                                    crate::engine::skill::condition::none::NoneMode::SkillActionStart
                                )
                            )
                ) && slot.compiled_route.as_ref().is_ok_and(|route| {
                matches!(route.branches.as_slice(), [branch] if {
                    matches!(
                        branch.driver,
                        Some(crate::engine::skill::rule::route::ConditionDriver::Trigger(
                            trigger
                        )) if trigger.key
                            == crate::engine::skill::condition::registry::SKILL_ACTION_START_KEY
                            && trigger.event
                                == crate::engine::event::kind::EventKind::SkillAction
                            && trigger.phase
                                == Some(crate::engine::skill::action::SkillPhase::Immediate)
                    )
                        && branch.conditions.as_slice()
                            == [crate::engine::skill::rule::RuleDescriptor::new(
                                crate::engine::skill::rule::RuleDomain::Condition,
                                crate::engine::skill::condition::registry::SKILL_ACTION_START_KEY,
                            )]
                })
            }))
    }

    fn matches_attack_context(conditions: &[ParsedCondition]) -> bool {
        bullet_groups(conditions).is_some()
    }
}

fn bullet_groups(conditions: &[ParsedCondition]) -> Option<&[i32]> {
    conditions
        .iter()
        .find_map(|condition| match &condition.kind {
            ParsedConditionKind::BuffGroup(ids) => Some(ids.as_slice()),
            _ => None,
        })
}

pub(super) fn supports_bullet_crit_rate(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [base_rate, bonus_rate, max_count]
            if *base_rate >= 0 && *bonus_rate >= 0 && *max_count > 0
    )
}

use crate::engine::{entity::passive::PassiveSourceKind, skill::behavior::magic_circle};

mod target_buff;
pub(crate) use target_buff::OpeningTargetBuffs;

#[derive(Clone, Copy)]
pub struct RateRuntime<'a> {
    pub effects: &'a SkillEffectCatalog,
    pub managers: &'a BattleManagers,
    pub pool: &'a TargetPool,
    pub context: TargetContext,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ModifierRoute {
    SourceHit,
    ActiveSourceHit,
    IncomingTarget,
    InjuryOpening,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct PassiveHitScope<'a> {
    pub(crate) active_attack_targets: &'a [i64],
    pub(crate) opening_target_buffs: Option<&'a OpeningTargetBuffs>,
}

#[derive(Clone, Copy)]
struct ModifierOwner<'a> {
    uid: i64,
    skill_id: i32,
    hit_scope: PassiveHitScope<'a>,
}

pub fn emit(
    modifiers: &mut crate::engine::skill::action::SkillModifiers,
    source_uid: i64,
    target_uid: i64,
    managers: Option<&BattleManagers>,
    active_skill_id: i32,
    additional_moxie: i32,
    behavior: &ParsedBehavior,
) -> bool {
    let opcode = behavior.spec.key.opcode;
    let amount = match behavior.spec.kind {
        BehaviorKind::CritRateAlter
            if behavior
                .spec
                .is(crate::engine::skill::behavior::registry::CRIT_RATE_ALTER_KEY) =>
        {
            modifiers.standard_crit_conversion_rate = modifiers
                .standard_crit_conversion_rate
                .saturating_add(behavior.arg(0).unwrap_or_default());
            return true;
        }
        BehaviorKind::CritRateAlter2
            if crate::engine::skill::behavior::registry::find(behavior).is_some() =>
        {
            modifiers.excess_crit_conversion_rate = modifiers
                .excess_crit_conversion_rate
                .saturating_add(behavior.arg(0).unwrap_or_default());
            return true;
        }
        BehaviorKind::AttrFix
            if behavior
                .spec
                .is(crate::engine::skill::behavior::registry::ATTR_FIX_KEY) =>
        {
            attr_fix(
                modifiers,
                active_skill_id,
                behavior,
                source_uid != 0 && target_uid == source_uid,
            );
            return true;
        }
        BehaviorKind::SkillRateUp
            if behavior
                .spec
                .is(crate::engine::skill::behavior::registry::SKILL_RATE_UP_KEY) =>
        {
            behavior.args.first().copied().unwrap_or_default()
        }
        BehaviorKind::SkillRateUp1
            if behavior
                .spec
                .is(crate::engine::skill::behavior::registry::SKILL_RATE_UP1_KEY) =>
        {
            managers
                .map(|managers| status_skill_rate(&managers.buff, source_uid, behavior))
                .unwrap_or_default()
        }
        BehaviorKind::SkillRateUpCardLevel
            if behavior
                .spec
                .is(crate::engine::skill::behavior::registry::SKILL_RATE_UP_CARD_LEVEL_KEY) =>
        {
            managers
                .map(|managers| card_rank_skill_rate(managers, behavior))
                .unwrap_or_default()
        }
        BehaviorKind::AddSkillRateByTargetCount
            if behavior.spec.is(
                crate::engine::skill::behavior::registry::ADD_SKILL_RATE_BY_TARGET_COUNT_KEY,
            ) =>
        {
            behavior.arg(0).unwrap_or_default()
        }
        BehaviorKind::SkillRateUpByQteActionCount
            if behavior.spec.is(
                crate::engine::skill::behavior::registry::SKILL_RATE_UP_BY_QTE_ACTION_COUNT_KEY,
            ) =>
        {
            let rate = behavior.args.first().copied().unwrap_or_default();
            let team_type = managers
                .and_then(|managers| managers.entity.team_type(source_uid))
                .unwrap_or(1);
            let count = managers
                .map(|managers| managers.qte.action_count(team_type))
                .unwrap_or_default();
            rate.saturating_mul(count)
        }
        BehaviorKind::ConsumeExPointAddAttr
            if behavior
                .spec
                .is(crate::engine::skill::behavior::registry::CONSUME_EX_POINT_ADD_ATTR_KEY) =>
        {
            let [
                attr_id,
                per_point,
                _ally_gain,
                double_at,
                multiplier_attr,
                multiplier,
            ] = behavior.args.as_slice()
            else {
                return true;
            };
            let Some(attr_id) = AttrId::from_raw(*attr_id) else {
                return true;
            };
            let delta = per_point * additional_moxie;
            if active_skill_id != 0 && delta != 0 {
                modifiers.attack_attributes.push((attr_id, delta));
                if additional_moxie >= *double_at
                    && *multiplier != 0
                    && let Some(multiplier_attr) = AttrId::from_raw(*multiplier_attr)
                {
                    modifiers
                        .attack_attributes
                        .push((multiplier_attr, *multiplier));
                }
            }
            return true;
        }
        _ => return false,
    };

    if active_skill_id != 0 && amount != 0 {
        let modifier_target = if target_uid == source_uid
            || matches!(
                behavior.spec.kind,
                BehaviorKind::SkillRateUp1
                    | BehaviorKind::SkillRateUpCardLevel
                    | BehaviorKind::SkillRateUpByQteActionCount
            ) {
            0
        } else {
            target_uid
        };
        modifiers.rates.push(SkillRateModifier::fixed(
            modifier_target,
            opcode,
            amount,
            true,
        ));
    }
    true
}

fn attr_fix(
    modifiers: &mut SkillModifiers,
    active_skill_id: i32,
    behavior: &ParsedBehavior,
    caster_owned: bool,
) {
    let [attr_id, delta] = behavior.args.as_slice() else {
        return;
    };
    let Some(attr_id) = AttrId::from_raw(*attr_id) else {
        return;
    };
    if active_skill_id == 0 || *delta == 0 {
        return;
    }
    if caster_owned && attr_id == AttrId::Penetration {
        modifiers.caster_penetration += delta;
    } else {
        modifiers.attack_attributes.push((attr_id, *delta));
    }
}

fn first_enemy_with_highest_buff_amount(
    pool: &TargetPool,
    managers: &BattleManagers,
    source_uid: i64,
    buff_id: i32,
) -> Option<i64> {
    pool.field_enemies(source_uid)
        .into_iter()
        .filter_map(|enemy| {
            let current_hp = managers.hp.current(enemy.uid);
            (current_hp > 0).then(|| {
                (
                    enemy.uid,
                    (
                        managers.buff.buff_id_amount(enemy.uid, buff_id),
                        pool.is_boss_model(enemy.model_id),
                        std::cmp::Reverse(current_hp),
                    ),
                )
            })
        })
        .reduce(|best, candidate| {
            if candidate.1 > best.1 {
                candidate
            } else {
                best
            }
        })
        .map(|(uid, _)| uid)
}

pub(super) fn supports_attr_fix(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [attr_id, _] if AttrId::from_raw(*attr_id).is_some())
}

pub(super) fn supports_self_buff_type_rate(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [buff_type, rate] if *buff_type > 0 && *rate > 0)
}

pub(super) fn supports_target_count_rate(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [rate] if *rate > 0)
}

pub(super) fn supports_status_skill_rate(behavior: &ParsedBehavior) -> bool {
    behavior.arg(0).is_some_and(|rate| rate > 0)
        && behavior.arg(1).is_some_and(|limit| limit > 0)
        && behavior
            .arg_list(2)
            .is_some_and(|statuses| statuses.iter().all(|status| *status > 0))
}

pub(super) fn supports_card_rank_skill_rate(behavior: &ParsedBehavior) -> bool {
    let Some(ranks) = behavior.arg_list(0) else {
        return false;
    };
    let Some(rates) = behavior.arg_list(1) else {
        return false;
    };
    !ranks.is_empty()
        && ranks.len() == rates.len()
        && ranks.iter().all(|rank| (1..=3).contains(rank))
        && rates.iter().all(|rate| *rate > 0)
        && behavior.arg(2).is_some_and(|cap| cap > 0)
}

pub(super) fn supports_crit_rate_alter(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [rate] if *rate >= 0)
}

pub(super) fn supports_heat_scale_rate(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [divisor, rate, limit]
        if *divisor > 0 && *rate > 0 && *limit > 0)
}

pub(super) fn supports_crystal_skill_rate(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [all_rate, raw_limit, focus_rate, buff_id, buff_layer]
        if *all_rate > 0
            && *raw_limit > 0
            && *focus_rate > 0
            && *buff_id > 0
            && *buff_layer > 0)
}

pub(super) fn supports_crystal_card_rank(behavior: &ParsedBehavior) -> bool {
    (behavior.raw_args.is_empty() || behavior.raw_args.len() == 3)
        && matches!(
            behavior.args.as_slice(),
            [all_rate, focus_rate, crystal_type]
                if *all_rate > 0
                    && *focus_rate > 0
                    && crate::engine::manager::emanation::EmanationKind::from_id(*crystal_type)
                        .is_some()
        )
}

fn status_skill_rate(
    buffs: &crate::engine::manager::buff::BuffManager,
    source_uid: i64,
    behavior: &ParsedBehavior,
) -> i32 {
    let Some(rate) = behavior.arg(0) else {
        return 0;
    };
    let Some(limit) = behavior.arg(1) else {
        return 0;
    };
    let Some(statuses) = behavior.arg_list(2) else {
        return 0;
    };
    buffs
        .count_status_category(source_uid, &statuses)
        .min(limit)
        .saturating_mul(rate)
}

fn card_rank_skill_rate(managers: &BattleManagers, behavior: &ParsedBehavior) -> i32 {
    let Some(ranks) = behavior.arg_list(0) else {
        return 0;
    };
    let Some(rates) = behavior.arg_list(1) else {
        return 0;
    };
    let Some(cap) = behavior.arg(2) else {
        return 0;
    };
    if ranks.len() != rates.len() {
        return 0;
    }
    let total = managers
        .card
        .ap_area_ranks(&managers.buff)
        .filter_map(|rank| {
            ranks
                .iter()
                .position(|configured| *configured == rank)
                .map(|index| rates[index])
        })
        .fold(0_i32, i32::saturating_add);
    total.min(cap)
}

fn crystal_rate_career_scaled(kind: BehaviorKind, _focus: bool) -> bool {
    matches!(
        kind,
        BehaviorKind::CrystalAddSkillRate | BehaviorKind::CrystalAddCardRank
    )
}

fn crystal_fixed_skill_rates(
    managers: &BattleManagers,
    source_uid: i64,
    args: &[i32],
) -> Option<(i32, i32)> {
    let [all_rate, focus_rate, crystal_type] = args else {
        return None;
    };
    let count = managers.emanation.count(
        source_uid,
        crate::engine::manager::emanation::EmanationKind::from_id(*crystal_type)?,
    );
    Some((
        all_rate.saturating_mul(count),
        focus_rate.saturating_mul(count),
    ))
}

#[cfg(test)]
mod tests;

mod attack_modifier;
mod injury_count;
pub(crate) use injury_count::consume as consume_team_injury_count;
mod conduit;
mod ex_point;
mod passive_hit;
mod round_start;

pub(crate) use attack_modifier::active_modifiers;
use attack_modifier::collect_attack_modifier_slot;
pub(crate) use attack_modifier::collect_incoming_target_attack_modifiers;
pub use attack_modifier::emit_active_target_attack_attributes;
pub use attack_modifier::emit_passive_attack_attributes;
pub(crate) use attack_modifier::incoming_target_attack_modifiers;
use conduit::conduit_power_up_ops;
pub(super) use conduit::supports_conduit_power_up;
pub(super) use conduit::supports_conduit_rate;
use ex_point::consume_ex_point_ops;
pub(super) use ex_point::supports_consume_ex_point_add_attr;
pub(crate) use passive_hit::emit_passive_hit_attributes;
pub(crate) use round_start::{damage_heal_attribute_delta, is_round_start_attribute_slot};
