use std::collections::HashMap;

use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffConsume, BuffManager, BuffSelector, DepletedBuff},
        entity::EntityManager,
        hp::{HpDamage, HpLoss, HpManager, HurtDamageFromType, HurtInfoData},
    },
    skill::buff_act::{feature_command_origin, is_kind, registry::BuffActKind},
};

/// How one attack hit on a ShareHurt holder is split before it lands.
#[derive(Debug, Clone, PartialEq)]
pub struct SharePlan {
    pub buff_uid: i64,
    pub consume: BuffCommand,
    pub shares: Vec<HpLoss>,
    pub holder_amount: i32,
    pub damage_from: HurtDamageFromType,
}

/// Plans the split of an attack hit on a ShareHurt holder: one stack is consumed, every other
/// living main ally loses an equal share, and the holder keeps the same share. `spent` counts
/// stacks already planned for consumption earlier in the same HP batch.
pub fn plan(
    buffs: &BuffManager,
    hp: &HpManager,
    entities: &EntityManager,
    damage: &HpDamage,
    spent: &HashMap<i64, i32>,
) -> Option<SharePlan> {
    // Captures prove the split for skill hits and their skill-effect damage only.
    let hurt = damage.hurt;
    if damage.amount <= 0
        || !matches!(
            hurt.damage_from,
            HurtDamageFromType::Skill | HurtDamageFromType::SkillEffect
        )
    {
        return None;
    }
    plan_parts(
        buffs,
        hp,
        entities,
        ShareTarget {
            source_uid: damage.source_uid,
            target_uid: damage.target_uid,
            amount: damage.amount,
            config_effect: damage.config_effect,
            hurt,
        },
        spent,
    )
}

// Only attack-skill Genesis losses (e.g., 30015 OriginDamageCanCrit,
// 60040 ClearInjuryBankBuffOriginDamage) split; passive non-attack Genesis losses
// (e.g., 60052 OriginDamageFromInjuryBankBuff) and plain HP costs stay whole.
pub fn plan_loss(
    buffs: &BuffManager,
    hp: &HpManager,
    entities: &EntityManager,
    loss: &HpLoss,
    spent: &HashMap<i64, i32>,
) -> Option<SharePlan> {
    let hurt = loss.hurt?;
    if loss.amount <= 0
        || hurt.damage_from != HurtDamageFromType::SkillEffect
        || (hurt.hurt_effect_type != EffectType::Origindamage as i32
            && hurt.hurt_effect_type != EffectType::Origincrit as i32)
        || !crate::engine::skill::effect::catalog::configured_is_attack(hurt.skill_id)
    {
        return None;
    }
    plan_parts(
        buffs,
        hp,
        entities,
        ShareTarget {
            source_uid: loss.source_uid,
            target_uid: loss.target_uid,
            amount: loss.amount,
            config_effect: loss.config_effect,
            hurt,
        },
        spent,
    )
}

struct ShareTarget {
    source_uid: i64,
    target_uid: i64,
    amount: i32,
    config_effect: i32,
    hurt: HurtInfoData,
}

fn plan_parts(
    buffs: &BuffManager,
    hp: &HpManager,
    entities: &EntityManager,
    target: ShareTarget,
    spent: &HashMap<i64, i32>,
) -> Option<SharePlan> {
    let hurt = target.hurt;
    let feature = buffs.active_features(hp).into_iter().find(|feature| {
        feature.owner_uid == target.target_uid
            && is_kind(feature, BuffActKind::ShareHurt)
            && feature.amount > spent.get(&feature.buff_uid).copied().unwrap_or_default()
    })?;
    let allies = entities
        .alive_combatants(entities.team_type(target.target_uid)?, hp)
        .into_iter()
        .filter(|uid| *uid != target.target_uid)
        .collect::<Vec<_>>();
    let share = target.amount / (allies.len() as i32 + 1);
    let origin = feature_command_origin(&feature)?;
    // Skill hits share with zero effect and skill ids; skill-effect damage keeps its own.
    let (effect_id, skill_id) = if hurt.damage_from == HurtDamageFromType::SkillEffect {
        (hurt.effect_id, hurt.skill_id)
    } else {
        (0, 0)
    };
    let shares = allies
        .into_iter()
        .map(|ally_uid| HpLoss {
            origin,
            source_uid: target.source_uid,
            target_uid: ally_uid,
            amount: share,
            config_effect: target.config_effect,
            hurt: Some(HurtInfoData {
                from_uid: hurt.from_uid,
                is_crit: false,
                career_restraint: hurt.career_restraint,
                reduce_hp: 0,
                effect_id,
                skill_id,
                damage_from: HurtDamageFromType::ShareHurt,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Sharehurt as i32,
                display_amount: None,
            }),
        })
        .collect();
    Some(SharePlan {
        buff_uid: feature.buff_uid,
        consume: BuffCommand::Consume(BuffConsume {
            origin,
            target_uid: target.target_uid,
            selector: BuffSelector::Uid(feature.buff_uid),
            // Consume plans store the resulting layer, so count stacks planned earlier in the batch.
            amount: 1 + spent.get(&feature.buff_uid).copied().unwrap_or_default(),
            depleted: DepletedBuff::RemoveWithZeroLayer,
        }),
        shares,
        holder_amount: share,
        damage_from: hurt.damage_from,
    })
}

#[cfg(test)]
mod tests;
