use std::collections::BTreeMap;

use battle::tooling::{
    replay::SkillTargetChoice,
    scan::{
        ConditionDriver, SetupStage, SkillEffectCatalog, behavior,
        behavior::classify::BehaviorKind, is_random_enemy_by_rng,
    },
};
use sonettobuf::{Fight, FightRound, FightStep, FightTeam, fight_step::ActType};

pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    fight: &Fight,
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::new();
    for step in &round.fight_step {
        visit(catalog, fight, step, &mut observations);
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

type Key = (i32, i64, i32);

fn visit(
    catalog: &SkillEffectCatalog,
    fight: &Fight,
    step: &FightStep,
    observations: &mut BTreeMap<Key, Option<i64>>,
) {
    if let Some((key, target)) = observed_choice(catalog, fight, step) {
        observations
            .entry(key)
            .and_modify(|previous| *previous = None)
            .or_insert(target);
    }
    for child in children(step) {
        visit(catalog, fight, child, observations);
    }
}

fn observed_choice(
    catalog: &SkillEffectCatalog,
    fight: &Fight,
    step: &FightStep,
) -> Option<(Key, Option<i64>)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let source_uid = step.from_id?;
    let mut slots = catalog.get(skill_id)?.slots.iter().filter_map(|slot| {
        let definition = behavior::registry::find(&slot.behavior)?;
        let [route] = slot.compiled_route.as_ref().ok()?.branches.as_slice() else {
            return None;
        };
        (matches!(
            route.driver,
            Some(ConditionDriver::Setup(setup))
                if matches!(setup.stage, SetupStage::EnterFight | SetupStage::RoundStartLate)
        ) && matches!(
            definition.kind,
            BehaviorKind::DirectUseSkill | BehaviorKind::DirectUseSkillNoAct
        ) && behavior::is_slot_supported(slot)
            && is_random_enemy_by_rng(slot.target.code)
            && slot.target.raw.is_empty()
            && slot.condition_target.code != slot.target.code
            && !slot.target_from_condition)
            .then_some((slot, definition))
    });
    let (Some((slot, definition)), None) = (slots.next(), slots.next()) else {
        return None;
    };
    let references = (definition.references)(&slot.behavior);
    let [child_skill_id] = references.skills.as_slice() else {
        return None;
    };
    let target = child_target(fight, step, source_uid, *child_skill_id);
    Some(((skill_id, source_uid, slot.target.code), target))
}

fn child_target(
    fight: &Fight,
    step: &FightStep,
    source_uid: i64,
    child_skill_id: i32,
) -> Option<i64> {
    let mut matching = children(step).filter(|child| child.act_id == Some(child_skill_id));
    let (Some(child), None) = (matching.next(), matching.next()) else {
        return None;
    };
    let target = child.to_id?;
    let opposing = (has_live_uid(fight.attacker.as_ref(), source_uid)
        && has_live_uid(fight.defender.as_ref(), target))
        || (has_live_uid(fight.defender.as_ref(), source_uid)
            && has_live_uid(fight.attacker.as_ref(), target));
    (child.act_type == Some(ActType::Skill as i32) && child.from_id == Some(source_uid) && opposing)
        .then_some(target)
}

fn children(step: &FightStep) -> impl Iterator<Item = &FightStep> {
    step.act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
}

fn has_live_uid(team: Option<&FightTeam>, uid: i64) -> bool {
    uid != 0
        && team.is_some_and(|team| {
            team.entitys
                .iter()
                .any(|entity| entity.uid == Some(uid) && entity.current_hp.is_some_and(|hp| hp > 0))
        })
}

#[cfg(test)]
mod tests;
