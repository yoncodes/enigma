use std::collections::{BTreeMap, BTreeSet};

use battle::tooling::{
    replay::{BulletCharge, BulletConditionRoll, ConditionRandomChoice, counted_bullet_act},
    scan::{
        ParsedConditionKind, SkillEffectCatalog, SkillEffectSlot, behavior::registry::BehaviorKind,
    },
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<BulletConditionRoll> {
    let mut observed = BTreeMap::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut observed);
    }
    observed.into_values().flatten().flatten().collect()
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    observed: &mut BTreeMap<BulletCharge, Option<Vec<BulletConditionRoll>>>,
) {
    let children = step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref());
    let charges = children
        .clone()
        .filter_map(|child| observed_charge(step, child))
        .collect::<Vec<_>>();
    for &charge in &charges {
        let rolls = (charges.len() == 1).then(|| {
            children
                .clone()
                .filter_map(|child| observed_roll(catalog, child, charge))
                .collect()
        });
        observed
            .entry(charge)
            .and_modify(|earlier| *earlier = None)
            .or_insert(rolls);
    }
    for child in children {
        visit(catalog, child, observed);
    }
}

fn observed_charge(parent: &FightStep, child: &FightStep) -> Option<BulletCharge> {
    if parent.act_type != Some(ActType::Skill as i32)
        || child.act_type != Some(ActType::Effect as i32)
    {
        return None;
    }
    let action_skill_id = parent.act_id.filter(|&id| id > 0)?;
    let owner_uid = parent.from_id.filter(|&uid| uid != 0)?;
    let target_uid = parent.to_id.filter(|&uid| uid != 0 && uid != owner_uid)?;
    if child.from_id != Some(owner_uid) || child.to_id != Some(owner_uid) {
        return None;
    }
    let buff_id = child.act_id.filter(|&id| id > 0)?;
    let act_id = counted_bullet_act(config::configs::get(), buff_id)?;
    let [change] = child.act_effect.as_slice() else {
        return None;
    };
    let buff = change.buff.as_ref()?;
    if change.target_id != Some(owner_uid)
        || buff.from_uid != Some(owner_uid)
        || buff.buff_id != Some(buff_id)
        || !matches!(
            change
                .effect_type
                .and_then(|value| EffectType::try_from(value).ok()),
            Some(EffectType::Buffupdate | EffectType::Buffdel)
        )
    {
        return None;
    }
    Some(BulletCharge {
        action_skill_id,
        owner_uid,
        target_uid,
        buff_id,
        act_id,
    })
}

fn observed_roll(
    catalog: &SkillEffectCatalog,
    child: &FightStep,
    charge: BulletCharge,
) -> Option<BulletConditionRoll> {
    if child.act_type != Some(ActType::Skill as i32)
        || child.from_id != Some(charge.owner_uid)
        || child.to_id != Some(charge.target_uid)
        || child.card_index.unwrap_or_default() != 0
    {
        return None;
    }
    let skill_id = child.act_id?;
    let effect = catalog.get(skill_id)?;
    if !catalog.issues(skill_id).is_empty() {
        return None;
    }
    let opcodes = effect.slots.iter()
        .filter(|slot| slot.conditions.iter().any(|condition| {
            matches!(condition.kind, ParsedConditionKind::BuffFeatureTriggered { act_id } if act_id == charge.act_id)
        }) && has_reward(child, slot, charge.owner_uid))
        .flat_map(|slot| slot.conditions.iter())
        .filter_map(|condition| match condition.kind {
            ParsedConditionKind::Random { threshold } if (1..1000).contains(&threshold) => Some(condition.opcode),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    if opcodes.len() != 1 {
        return None;
    }
    Some(BulletConditionRoll {
        charge,
        reaction: ConditionRandomChoice {
            skill_id,
            source_uid: charge.owner_uid,
            opcode: opcodes.into_iter().next()?,
            roll: 0,
        },
    })
}

fn has_reward(child: &FightStep, slot: &SkillEffectSlot, owner: i64) -> bool {
    child.act_effect.iter().any(|effect| {
        if effect.target_id != Some(owner) {
            return false;
        }
        match slot.behavior.spec.kind {
            BehaviorKind::AddExPoint => {
                effect.effect_type == Some(EffectType::Expointchange as i32)
                    && effect.config_effect == Some(slot.behavior.config_effect)
                    && effect.effect_num == slot.behavior.arg(0)
            }
            BehaviorKind::AddBuff => {
                matches!(
                    effect
                        .effect_type
                        .and_then(|value| EffectType::try_from(value).ok()),
                    Some(EffectType::Buffadd | EffectType::Buffupdate)
                ) && effect.buff.as_ref().is_some_and(|buff| {
                    buff.from_uid == Some(owner) && buff.buff_id == slot.behavior.arg(0)
                })
            }
            _ => false,
        }
    })
}

#[cfg(test)]
#[path = "bullet_chance/tests.rs"]
mod tests;
