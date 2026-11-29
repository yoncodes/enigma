use std::collections::BTreeMap;

use battle::tooling::{
    replay::SkillTargetChoice,
    scan::{
        SkillEffectCatalog, behavior, behavior::classify::BehaviorKind, is_random_enemy_by_rng,
    },
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

type CastKey = (i32, i64, i32);

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut observations);
    }
    observations
        .into_iter()
        .filter_map(|((skill_id, source_uid, target_code), target)| {
            Some(SkillTargetChoice {
                skill_id,
                source_uid,
                target_code,
                targets: vec![target?],
                additional_targets: Vec::new(),
                crit_targets: Vec::new(),
                additional_crit_targets: Vec::new(),
            })
        })
        .collect()
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    observations: &mut BTreeMap<CastKey, Option<i64>>,
) {
    if let Some(((skill_id, source_uid, target_code), buff_id)) = grant(catalog, step) {
        let target = direct_target(step, source_uid, buff_id);
        observations
            .entry((skill_id, source_uid, target_code))
            .and_modify(|prior| *prior = None)
            .or_insert(target);
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit(catalog, child, observations);
    }
}

fn grant(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<(CastKey, i32)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    let [slot] = catalog.get(skill_id)?.slots.as_slice() else {
        return None;
    };
    let target = &slot.target;
    let definition = behavior::registry::find(&slot.behavior)?;
    let [buff_id] = slot.behavior.args.as_slice() else {
        return None;
    };
    (definition.kind == BehaviorKind::AddBuff
        && behavior::is_slot_supported(slot)
        && slot
            .compiled_route
            .as_ref()
            .is_ok_and(|route| route.branches.len() == 1)
        && !slot.target_from_condition
        && slot.condition_target.code != target.code
        && catalog.issues(skill_id).is_empty()
        && !catalog.is_attack(skill_id)
        && catalog.damage_rate(skill_id) == 0
        && catalog.logic_target(skill_id) != target.code
        && target.raw.is_empty()
        && is_random_enemy_by_rng(target.code)
        && *buff_id > 0)
        .then_some(((skill_id, source_uid, target.code), *buff_id))
}

fn direct_target(step: &FightStep, source_uid: i64, buff_id: i32) -> Option<i64> {
    let mut mutations = step.act_effect.iter().filter_map(|effect| {
        let kind = EffectType::try_from(effect.effect_type?).ok()?;
        (matches!(
            kind,
            EffectType::Buffadd
                | EffectType::Buffupdate
                | EffectType::Buffdel
                | EffectType::Buffdelnoeffect
        ) && effect.buff.as_ref()?.buff_id == Some(buff_id))
        .then_some((kind, effect))
    });
    let (kind, change) = mutations.next()?;
    if mutations.next().is_some()
        || !matches!(kind, EffectType::Buffadd | EffectType::Buffupdate)
        || change.buff_act_id.unwrap_or_default() != 0
        || change.config_effect.unwrap_or_default() != 0
        || kind == EffectType::Buffadd && change.buff.as_ref()?.from_uid != Some(source_uid)
    {
        return None;
    }
    change.target_id.filter(|uid| *uid != 0)
}

#[cfg(test)]
mod tests;
