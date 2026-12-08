use std::collections::HashMap;

use battle::tooling::{
    replay::{CatapultChoice, CatapultSpec, ConfiguredRuleKey},
    scan::SkillEffectCatalog,
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

type Cast = (ConfiguredRuleKey, i64, i64);

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<CatapultChoice> {
    let mut choices = HashMap::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices.into_values().flatten().collect()
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    choices: &mut HashMap<Cast, Option<CatapultChoice>>,
) {
    if let Some((spec, source, target)) = cast(catalog, step) {
        choices
            .entry((spec.rule, source, target))
            .and_modify(|choice| *choice = None)
            .or_insert_with(|| observation(step, &spec, source, target));
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit(catalog, child, choices);
    }
}

fn cast(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<(CatapultSpec, i64, i64)> {
    (step.act_type == Some(ActType::Skill as i32)).then_some(())?;
    let from = step.from_id.filter(|uid| *uid != 0)?;
    let to = step.to_id.filter(|uid| *uid != 0)?;
    let mut specs = catalog
        .get(step.act_id?)?
        .slots
        .iter()
        .filter_map(|slot| CatapultSpec::parse(&slot.behavior));
    let spec = specs.next()?;
    specs.next().is_none().then_some((spec, from, to))
}

fn observation(
    step: &FightStep,
    spec: &CatapultSpec,
    source_uid: i64,
    initial_target: i64,
) -> Option<CatapultChoice> {
    let mut records = step
        .act_effect
        .iter()
        .filter(|effect| effect.effect_type == Some(EffectType::Catapultbuff as i32));
    let initial = records.next()?;
    if initial.target_id != Some(initial_target)
        || initial.effect_num != Some(1)
        || initial.reserve_id != Some(i64::from(spec.initial_instances))
    {
        return None;
    }
    let hops = records
        .zip(2..)
        .map(|(record, ordinal)| {
            (record.effect_num == Some(ordinal)
                && record.reserve_id == Some(i64::from(spec.hop_instances)))
            .then_some(())?;
            record.target_id.filter(|uid| *uid != 0)
        })
        .collect::<Option<Vec<_>>>()?;
    (spec.hop_count > 0 && hops.len() == spec.hop_count).then_some(CatapultChoice {
        rule: spec.rule,
        source_uid,
        initial_target,
        hops,
    })
}

#[cfg(test)]
mod tests;
