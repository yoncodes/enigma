use std::collections::BTreeMap;

use battle::tooling::{
    replay::{ConditionRandomChoice, ConduitConditionRoll, SkillRequest},
    scan::SkillEffectCatalog,
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

#[cfg(test)]
mod tests;

pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<ConduitConditionRoll> {
    let mut casts = BTreeMap::new();
    for device in round.fight_step.iter().filter(|step| {
        step.act_type == Some(ActType::Device as i32)
            && step.act_id.unwrap_or_default() == 0
            && step.from_id.is_some_and(|uid| uid != 0)
            && step.card_index.is_some_and(|index| index > 0)
    }) {
        for cast in super::conduit_aim::device_casts(device) {
            let key = (
                cast.from_id.unwrap_or_default(),
                cast.act_id.unwrap_or_default(),
            );
            casts
                .entry(key)
                .and_modify(|first| *first = None)
                .or_insert(Some(cast));
        }
    }
    casts
        .into_values()
        .flatten()
        .flat_map(|cast| grants(catalog, cast))
        .collect()
}

fn grants<'a>(
    catalog: &'a SkillEffectCatalog,
    cast: &'a FightStep,
) -> impl Iterator<Item = ConduitConditionRoll> + 'a {
    let source_uid = cast.from_id.unwrap_or_default();
    let parent = SkillRequest {
        source_uid,
        skill_id: cast.act_id.unwrap_or_default(),
    };
    let target_uid = cast.to_id.filter(|uid| *uid != 0);
    cast.act_effect.iter().filter_map(move |effect| {
        let child = effect.fight_step.as_ref()?;
        if child.act_type != Some(ActType::Skill as i32)
            || child.from_id != Some(source_uid)
            || child.card_index.unwrap_or_default() != 0
        {
            return None;
        }
        let skill_id = child.act_id.filter(|id| *id > 0)?;
        let (opcode, buff_id) = catalog.incantation_chance_grant(skill_id)?;
        let was_granted = child.act_effect.iter().any(|effect| {
            (effect.effect_type == Some(EffectType::Buffadd as i32)
                || effect.effect_type == Some(EffectType::Buffupdate as i32))
                && effect.target_id == Some(source_uid)
                && effect.buff_act_id.unwrap_or_default() == 0
                && effect.config_effect.unwrap_or_default() == 0
                && effect.buff.as_ref().is_some_and(|buff| {
                    buff.from_uid == Some(source_uid) && buff.buff_id == Some(buff_id)
                })
        });
        if !was_granted
            || cast
                .act_effect
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
                .filter(|step| step.act_id == Some(skill_id) && step.from_id == Some(source_uid))
                .count()
                != 1
        {
            return None;
        }
        Some(ConduitConditionRoll {
            cast: parent,
            target_uid: target_uid?,
            reaction: ConditionRandomChoice {
                skill_id,
                source_uid,
                opcode,
                roll: 0,
            },
        })
    })
}
