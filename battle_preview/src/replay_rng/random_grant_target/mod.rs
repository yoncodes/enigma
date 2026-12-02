use std::collections::BTreeMap;

use battle::tooling::{
    replay::SkillTargetChoice,
    scan::{
        ConditionDriver, SetupStage, SkillEffectCatalog, SkillEffectSlot, behavior,
        behavior::classify::BehaviorKind, is_random_ally_by_rng, is_random_enemy_by_rng,
    },
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

type CastKey = (i32, i64, i32);
type Grant = fn(&SkillEffectCatalog, &FightStep) -> Option<(CastKey, i32)>;

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<SkillTargetChoice> {
    collect(catalog, round, grant)
}

pub(super) fn opening_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    collect(catalog, round, opening_grant)
}

fn collect(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    select: Grant,
) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::new();
    for step in &round.fight_step {
        visit(catalog, step, select, &mut observations);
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
    select: Grant,
    observations: &mut BTreeMap<CastKey, Option<i64>>,
) {
    if let Some(((skill_id, source_uid, target_code), buff_id)) = select(catalog, step) {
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
        visit(catalog, child, select, observations);
    }
}

fn grant(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<(CastKey, i32)> {
    let [slot] = catalog.get(step.act_id?)?.slots.as_slice() else {
        return None;
    };
    is_random_enemy_by_rng(slot.target.code).then_some(())?;
    checked_grant(catalog, step, slot)
}

fn opening_grant(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<(CastKey, i32)> {
    let slots = &catalog.get(step.act_id?)?.slots;
    let mut random_slots = slots
        .iter()
        .filter(|slot| is_random_ally_by_rng(slot.target.code));
    let slot = random_slots.next()?;
    if random_slots.next().is_some() {
        return None;
    }
    let [branch] = slot.compiled_route.as_ref().ok()?.branches.as_slice() else {
        return None;
    };
    if !matches!(branch.driver, Some(ConditionDriver::Setup(setup)) if setup.stage == SetupStage::RoundStart)
    {
        return None;
    }
    let choice = checked_grant(catalog, step, slot)?;
    let target_code = slot.target.code;
    let buff_id = choice.1;
    slots
        .iter()
        .all(|other| {
            std::ptr::eq(other, slot)
                || (other.compiled_route == slot.compiled_route
                    && other.condition_target.code != target_code
                    && !other.target_from_condition
                    && grant_id(other).is_some_and(|id| id != buff_id))
        })
        .then_some(choice)
}

fn checked_grant(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    slot: &SkillEffectSlot,
) -> Option<(CastKey, i32)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    let target = &slot.target;
    let buff_id = grant_id(slot)?;
    (slot
        .compiled_route
        .as_ref()
        .is_ok_and(|route| route.branches.len() == 1)
        && !slot.target_from_condition
        && slot.condition_target.code != target.code
        && catalog.issues(skill_id).is_empty()
        && !catalog.is_attack(skill_id)
        && catalog.damage_rate(skill_id) == 0
        && catalog.logic_target(skill_id) != target.code
        && target.raw.is_empty())
    .then_some(((skill_id, source_uid, target.code), buff_id))
}

fn grant_id(slot: &SkillEffectSlot) -> Option<i32> {
    let [buff_id] = slot.behavior.args.as_slice() else {
        return None;
    };
    let definition = behavior::registry::find(&slot.behavior)?;
    (definition.kind == BehaviorKind::AddBuff && behavior::is_slot_supported(slot) && *buff_id > 0)
        .then_some(*buff_id)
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
