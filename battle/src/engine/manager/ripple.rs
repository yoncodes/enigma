use std::collections::HashMap;

use super::{BattleManagers, buff::BuffPlan, hp};
use crate::engine::skill::buff_act::{self, registry::BuffActKind};

pub(super) struct BalancePlan {
    pub reset: BuffPlan,
    pub remove: BuffPlan,
    pub marker: super::buff::BuffActInfoMarkerResult,
}

pub(super) enum Preparation {
    Unchanged,
    Immune,
    ConsumeSkill(Box<BalancePlan>),
    ConsumeBuffLoss(Box<BalancePlan>),
}

pub(super) fn prepare(
    managers: &BattleManagers,
    hp: &hp::HpManager,
    target_count: usize,
    shared_values: &HashMap<i64, i32>,
    share_spent: &HashMap<i64, i32>,
    command: &mut hp::HpCommand,
) -> Result<Preparation, hp::HpCommandError> {
    let (target_uid, amount, has_other_mitigation, is_buff_loss) = match command {
        hp::HpCommand::Damage(hit) | hp::HpCommand::PreCappedMultiHitDamage(hit)
            if hit.hurt.damage_from == hp::HurtDamageFromType::Skill
                && matches!(
                    hit.effect_kind,
                    hp::DamageEffectKind::Normal | hp::DamageEffectKind::Critical
                )
                || is_proven_skill_effect_genesis(&hit.origin, hit.hurt) =>
        {
            (
                hit.target_uid,
                hit.amount,
                other_mitigation(managers, hp, hit, target_count, shared_values, share_spent),
                false,
            )
        }
        hp::HpCommand::Damage(hit) | hp::HpCommand::PreCappedMultiHitDamage(hit)
            if is_proven_buff_genesis_dot(&hit.origin, hit.hurt) =>
        {
            (
                hit.target_uid,
                hit.amount,
                other_mitigation(managers, hp, hit, target_count, shared_values, share_spent),
                true,
            )
        }
        hp::HpCommand::Lose(loss) if is_proven_buff_genesis_dot_loss(loss) => (
            loss.target_uid,
            loss.amount,
            other_loss_mitigation(managers, hp, loss.target_uid, loss.amount),
            true,
        ),
        _ => return Ok(Preparation::Unchanged),
    };
    // Active LockHp (796) suppresses RippleBalance (1153) on Skill and SkillEffect Genesis hits
    // even when incoming damage stays above the LockHp floor.
    if !is_buff_loss
        && managers
            .buff
            .has_buff_act_kind(target_uid, BuffActKind::LockHp)
        && buff_act::lock_hp::max_loss(&managers.buff, hp, target_uid).is_some()
    {
        return Ok(Preparation::Unchanged);
    }
    let Some(mitigation) = buff_act::ripple_balance::mitigate(managers, target_uid, amount)
        .map_err(|_| hp::HpCommandError::InvalidRippleBalance)?
    else {
        return Ok(Preparation::Unchanged);
    };
    if has_other_mitigation {
        return Err(hp::HpCommandError::UnsupportedRippleInteraction(target_uid));
    }
    match command {
        hp::HpCommand::Damage(hit) | hp::HpCommand::PreCappedMultiHitDamage(hit) => {
            hit.amount = mitigation.damage;
            if hit.hurt.display_amount.is_some() {
                hit.hurt.display_amount = Some(mitigation.damage);
            }
        }
        hp::HpCommand::Lose(loss) => {
            loss.amount = mitigation.damage;
            if let Some(hurt) = &mut loss.hurt {
                hurt.display_amount = Some(mitigation.damage);
            }
        }
        _ => unreachable!("filtered command must remain Damage or Lose"),
    }
    let Some(clear) = mitigation.clear else {
        return Ok(Preparation::Immune);
    };
    let plan = |command| {
        managers
            .plan_buff(command, None)
            .map_err(|_| hp::HpCommandError::InvalidRippleBalance)
    };
    let balance = Box::new(BalancePlan {
        reset: plan(clear.reset)?,
        remove: plan(clear.remove)?,
        marker: clear.marker,
    });
    if is_buff_loss {
        Ok(Preparation::ConsumeBuffLoss(balance))
    } else {
        Ok(Preparation::ConsumeSkill(balance))
    }
}

fn is_proven_skill_effect_genesis(
    origin: &crate::engine::skill::rule::CommandOrigin,
    hurt: hp::HurtInfoData,
) -> bool {
    origin.domain == crate::engine::skill::rule::RuleDomain::Behavior
        && crate::engine::skill::behavior::classify::classify(
            origin.key.opcode,
            origin.key.type_name,
        ) == crate::engine::skill::behavior::classify::BehaviorKind::OriginDamage
        && hurt.damage_from == hp::HurtDamageFromType::SkillEffect
        && matches!(
            hurt.hurt_effect_type,
            x if x == sonettobuf::effect_type_enum::EffectType::Origindamage as i32
                || x == sonettobuf::effect_type_enum::EffectType::Origincrit as i32
        )
}

fn is_proven_buff_genesis_dot(
    origin: &crate::engine::skill::rule::CommandOrigin,
    hurt: hp::HurtInfoData,
) -> bool {
    origin.domain == crate::engine::skill::rule::RuleDomain::BuffAct
        && matches!(
            buff_act::registry::kind(origin.key.opcode, origin.key.type_name),
            Some(BuffActKind::Dot | BuffActKind::DotNoLimit | BuffActKind::Poison)
        )
        && hurt.damage_from == hp::HurtDamageFromType::Buff
        && matches!(
            hurt.hurt_effect_type,
            x if x == sonettobuf::effect_type_enum::EffectType::Origindamage as i32
                || x == sonettobuf::effect_type_enum::EffectType::Origincrit as i32
        )
}

fn is_proven_buff_genesis_dot_loss(loss: &hp::HpLoss) -> bool {
    loss.hurt
        .is_some_and(|hurt| is_proven_buff_genesis_dot(&loss.origin, hurt))
}

fn other_loss_mitigation(
    managers: &BattleManagers,
    hp: &hp::HpManager,
    target_uid: i64,
    amount: i32,
) -> bool {
    managers
        .buff
        .has_buff_act_kind(target_uid, BuffActKind::LockHp)
        && buff_act::lock_hp::max_loss(&managers.buff, hp, target_uid)
            .is_some_and(|limit| limit < amount)
}

fn other_mitigation(
    managers: &BattleManagers,
    hp: &hp::HpManager,
    hit: &hp::HpDamage,
    target_count: usize,
    shared_values: &HashMap<i64, i32>,
    share_spent: &HashMap<i64, i32>,
) -> bool {
    let uid = hit.target_uid;
    let active = |kind| managers.buff.has_buff_act_kind(uid, kind);
    managers
        .team_shared_shield_for_hit(hp, uid, target_count, shared_values)
        .and_then(|shield| shield.absorption(hit.amount))
        .is_some()
        || (active(BuffActKind::ShareHurt)
            && buff_act::share_hurt::plan(&managers.buff, hp, &managers.entity, hit, share_spent)
                .is_some())
        || (active(BuffActKind::DamageNotMoreThan)
            && managers
                .damage_cap(hp, uid)
                .is_some_and(|cap| cap < hit.amount))
        || (active(BuffActKind::FoundationShield)
            && buff_act::foundation::mitigate(managers, uid, hit.amount).map_or(true, |result| {
                result.is_some_and(|change| change.prevented > 0)
            }))
        || (active(BuffActKind::LockHp)
            && buff_act::lock_hp::max_loss(&managers.buff, hp, uid)
                .is_some_and(|limit| limit < hit.amount))
        || (active(BuffActKind::LostHpToFakeHp)
            && hit.amount >= hp.current(uid)
            && buff_act::lost_hp_to_fake_hp::plan_damage(managers, uid, hit.amount)
                .map_or(true, |result| {
                    result.is_some_and(|plan| plan.update.is_some())
                }))
}
