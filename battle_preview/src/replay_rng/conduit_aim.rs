use std::collections::HashSet;

use battle::tooling::replay::{ConduitAimChoice, ConduitAimSlot};
use sonettobuf::{
    FightRound, FightStep, effect_type_enum::EffectType, fight_hurt_info::DamageFromType,
    fight_step::ActType,
};

#[cfg(test)]
mod tests;

pub(super) fn choices(round: &FightRound) -> Vec<ConduitAimChoice> {
    let mut choices = Vec::new();
    let mut unverified_owners = HashSet::new();
    let mut unverified_slots = HashSet::new();
    for device in round.fight_step.iter().filter(|step| {
        step.act_type == Some(ActType::Device as i32) && step.act_id.unwrap_or_default() == 0
    }) {
        let Some(source_uid) = device.from_id.filter(|uid| *uid != 0) else {
            return Vec::new();
        };
        let Some((device_index, skill_position)) = device
            .card_index
            .filter(|index| *index > 0)
            .zip(device.support_hero_id.filter(|position| *position > 0))
        else {
            unverified_owners.insert(source_uid);
            continue;
        };
        let slot = ConduitAimSlot {
            source_uid,
            device_index,
            skill_position,
        };
        if let Some(choice) = choice(device, slot) {
            choices.push(choice);
        } else {
            unverified_slots.insert(slot);
        }
    }
    choices.retain(|choice| {
        !unverified_owners.contains(&choice.slot.source_uid)
            && !unverified_slots.contains(&choice.slot)
    });
    choices
}

pub(super) fn device_casts(device: &FightStep) -> impl Iterator<Item = &FightStep> {
    device
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .filter(|step| {
            step.act_type == Some(ActType::Device as i32)
                && step.from_id == device.from_id
                && step.card_index == device.card_index
                && step.act_id.is_some_and(|id| id > 0)
        })
}

fn choice(device: &FightStep, slot: ConduitAimSlot) -> Option<ConduitAimChoice> {
    if let [effect] = device.act_effect.as_slice()
        && effect.effect_type == Some(EffectType::Devicerunning as i32)
        && effect.effect_num.unwrap_or_default() == 0
    {
        return Some(ConduitAimChoice {
            slot,
            skill_id: None,
            targets: Vec::new(),
        });
    }
    let mut casts = device_casts(device);
    let cast = casts.next()?;
    if casts.next().is_some() {
        return None;
    }
    let targets = cast
        .act_effect
        .iter()
        .filter(|effect| {
            effect.hurt_info.as_ref().is_some_and(|hurt| {
                hurt.damage_from_type == Some(DamageFromType::Skill as i32)
                    && hurt.from_uid == Some(slot.source_uid)
            })
        })
        .filter_map(|effect| effect.target_id.filter(|target| *target != 0))
        .collect::<Vec<_>>();
    Some(ConduitAimChoice {
        slot,
        skill_id: cast.act_id,
        targets: if cast.to_id == device.to_id && targets.first() == cast.to_id.as_ref() {
            targets
        } else {
            Vec::new()
        },
    })
}
