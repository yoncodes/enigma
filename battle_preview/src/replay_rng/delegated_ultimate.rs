use battle::tooling::{
    replay::{DelegatedCasterChoice, SkillRequest, delegates_ultimate},
    scan::SkillEffectCatalog,
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<DelegatedCasterChoice> {
    round
        .fight_step
        .iter()
        .filter_map(|step| {
            let source_uid = step.from_id?;
            let skill_id = step.act_id?;
            let card_index = step.card_index.filter(|index| *index > 0)?;
            (step.act_type == Some(ActType::Skill as i32) && delegates_ultimate(catalog, skill_id))
                .then(|| DelegatedCasterChoice {
                    source_uid,
                    skill_id,
                    card_index,
                    child: observed_child(catalog, step),
                })
        })
        .collect()
}

fn observed_child(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<SkillRequest> {
    let mut markers = step
        .act_effect
        .iter()
        .enumerate()
        .filter(|(_, effect)| effect.effect_type == Some(EffectType::Directuseexskill as i32));
    let (index, marker) = markers.next()?;
    if markers.next().is_some() {
        return None;
    }
    let source_uid = marker.target_id.filter(|uid| *uid != 0)?;
    let frame = step.act_effect.get(index + 1)?;
    let child = frame.fight_step.as_ref()?;
    let skill_id = child.act_id?;
    (frame.effect_type == Some(EffectType::Fightstep as i32)
        && child.act_type == Some(ActType::Skill as i32)
        && child.from_id == Some(source_uid)
        && catalog.is_big_skill(skill_id))
    .then_some(SkillRequest {
        source_uid,
        skill_id,
    })
}
