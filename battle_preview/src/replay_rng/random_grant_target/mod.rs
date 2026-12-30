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
type Grant = fn(&SkillEffectCatalog, &FightStep) -> Option<(CastKey, Option<i64>)>;
type StageCast = fn(&SkillEffectCatalog, &FightStep) -> Option<(CastKey, Option<Vec<i64>>)>;

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<SkillTargetChoice> {
    let mut choices = collect(catalog, round, grant);
    choices.extend(collect_ordered(catalog, round, status_copy_grant));
    choices.extend(collect_ordered(catalog, round, dead_owner_grant));
    choices.extend(collect(catalog, round, logic_target_grant));
    choices.extend(move_front_choices(catalog, round));
    choices
}

pub(super) fn opening_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    collect_stage_choices(catalog, round, opening_cast)
}

pub(super) fn round_start_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    collect_stage_choices(catalog, round, round_start_cast)
}

fn collect_stage_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    select: StageCast,
) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::new();
    for step in &round.fight_step {
        visit_stage(catalog, step, select, &mut observations);
    }
    observations
        .into_iter()
        .filter_map(|((skill_id, source_uid, target_code), targets)| {
            Some(
                targets?
                    .into_iter()
                    .map(move |target| choice(skill_id, source_uid, target_code, target)),
            )
        })
        .flatten()
        .collect()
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
            Some(choice(skill_id, source_uid, target_code, target?))
        })
        .collect()
}

fn collect_ordered(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    select: Grant,
) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::<CastKey, Option<Vec<i64>>>::new();
    for step in &round.fight_step {
        visit_ordered(catalog, step, select, &mut observations);
    }
    observations
        .into_iter()
        .filter_map(|((skill_id, source_uid, target_code), targets)| {
            Some(
                targets?
                    .into_iter()
                    .map(move |target| choice(skill_id, source_uid, target_code, target)),
            )
        })
        .flatten()
        .collect()
}

fn choice(skill_id: i32, source_uid: i64, target_code: i32, target: i64) -> SkillTargetChoice {
    SkillTargetChoice {
        skill_id,
        source_uid,
        target_code,
        targets: vec![target],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    select: Grant,
    observations: &mut BTreeMap<CastKey, Option<i64>>,
) {
    if let Some((key, target)) = select(catalog, step) {
        observations
            .entry(key)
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

fn visit_stage(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    select: StageCast,
    observations: &mut BTreeMap<CastKey, Option<Vec<i64>>>,
) {
    if let Some((key, targets)) = select(catalog, step) {
        observations
            .entry(key)
            .and_modify(|prior| *prior = None)
            .or_insert(targets);
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit_stage(catalog, child, select, observations);
    }
}

fn visit_ordered(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    select: Grant,
    observations: &mut BTreeMap<CastKey, Option<Vec<i64>>>,
) {
    if let Some((key, target)) = select(catalog, step) {
        let entry = observations.entry(key).or_insert_with(|| Some(Vec::new()));
        match (entry.as_mut(), target) {
            (Some(targets), Some(target)) => targets.push(target),
            _ => *entry = None,
        }
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit_ordered(catalog, child, select, observations);
    }
}

fn grant(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<(CastKey, Option<i64>)> {
    let [slot] = catalog.get(step.act_id?)?.slots.as_slice() else {
        return None;
    };
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    if is_random_enemy_by_rng(slot.target.code)
        && let Some((key, buff_id)) = checked_grant(catalog, step, slot, source_uid)
    {
        return Some((key, direct_target(step, source_uid, buff_id)));
    }
    None
}

fn status_copy_grant(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
) -> Option<(CastKey, Option<i64>)> {
    let [slot] = catalog.get(step.act_id?)?.slots.as_slice() else {
        return None;
    };
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    if is_random_grant_target(slot.target.code)
        && let Some(key) = checked_status_copy(catalog, step, slot, source_uid)
    {
        return Some((key, copied_buff_target(step, source_uid)));
    }
    None
}

fn dead_owner_grant(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
) -> Option<(CastKey, Option<i64>)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let from_id = step.from_id?;
    if from_id.abs() != 99_999 {
        return None;
    }
    let source_uid = step.to_id.filter(|uid| *uid != 0 && uid.abs() != 99_999)?;
    let skill_id = step.act_id?;
    let slots = &catalog.get(skill_id)?.slots;
    let mut matched = None;
    for slot in slots {
        if !is_random_grant_target(slot.target.code) {
            continue;
        }
        let Some((key, buff_id)) = checked_grant(catalog, step, slot, source_uid) else {
            continue;
        };
        if slots
            .iter()
            .filter(|other| grant_id(other) == Some(buff_id))
            .count()
            != 1
        {
            continue;
        }
        if step.act_effect.iter().any(|effect| {
            effect
                .buff
                .as_ref()
                .is_some_and(|buff| buff.buff_id == Some(buff_id))
        }) {
            if matched.is_some() {
                return None;
            }
            matched = Some((key, direct_target(step, source_uid, buff_id)));
        }
    }
    matched
}

fn logic_target_grant(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
) -> Option<(CastKey, Option<i64>)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let [slot] = catalog.get(skill_id)?.slots.as_slice() else {
        return None;
    };
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    let logic_target = catalog.logic_target(skill_id);
    if slot.target.code != 0 || !is_random_grant_target(logic_target) {
        return None;
    }
    let buff_id = grant_id(slot)?;
    if !(slot
        .compiled_route
        .as_ref()
        .is_ok_and(|route| route.branches.len() == 1)
        && !slot.target_from_condition
        && slot.condition_target.code != logic_target
        && catalog.issues(skill_id).is_empty()
        && !catalog.is_attack(skill_id)
        && catalog.damage_rate(skill_id) == 0
        && slot.target.raw.is_empty())
    {
        return None;
    }
    Some((
        (skill_id, source_uid, logic_target),
        logic_grant_target(step, source_uid, buff_id),
    ))
}

fn logic_grant_target(step: &FightStep, source_uid: i64, buff_id: i32) -> Option<i64> {
    let mut target = None;
    for effect in &step.act_effect {
        let Ok(kind) = effect
            .effect_type
            .ok_or(())
            .and_then(|value| EffectType::try_from(value).map_err(|_| ()))
        else {
            continue;
        };
        if !matches!(kind, EffectType::Buffadd | EffectType::Buffupdate)
            || effect.buff.as_ref()?.buff_id != Some(buff_id)
        {
            continue;
        }
        if effect.buff_act_id.unwrap_or_default() != 0
            || effect.config_effect.unwrap_or_default() != 0
            || (kind == EffectType::Buffadd
                && effect.buff.as_ref()?.from_uid.unwrap_or_default() != source_uid)
        {
            return None;
        }
        let target_uid = effect.target_id.filter(|uid| *uid != 0)?;
        if let Some(existing) = target {
            if existing != target_uid {
                return None;
            }
        } else {
            target = Some(target_uid);
        }
    }
    target
}

fn is_setup_stage_slot(slot: &SkillEffectSlot, stage: SetupStage) -> bool {
    let Ok(route) = slot.compiled_route.as_ref() else {
        return false;
    };
    matches!(
        route.branches.as_slice(),
        [branch] if matches!(branch.driver, Some(ConditionDriver::Setup(setup)) if setup.stage == stage)
    )
}

fn is_random_grant_target(code: i32) -> bool {
    is_random_ally_by_rng(code) || is_random_enemy_by_rng(code)
}

fn move_front_choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<SkillTargetChoice> {
    let mut observations = BTreeMap::new();
    for step in &round.fight_step {
        visit_move_front(catalog, round, step, &mut observations);
    }
    observations
        .into_iter()
        .filter_map(|((skill_id, source_uid, target_code), target)| {
            Some(choice(skill_id, source_uid, target_code, target?))
        })
        .collect()
}

fn visit_move_front(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    step: &FightStep,
    observations: &mut BTreeMap<CastKey, Option<i64>>,
) {
    if let Some((key, target)) = move_front_target(catalog, round, step) {
        observations
            .entry(key)
            .and_modify(|prior| *prior = None)
            .or_insert(target);
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit_move_front(catalog, round, child, observations);
    }
}

fn move_front_target(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    step: &FightStep,
) -> Option<(CastKey, Option<i64>)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    let slot = catalog.get(skill_id)?.slots.iter().find(|slot| {
        slot.behavior.spec.kind == BehaviorKind::MoveFront
            && behavior::is_slot_supported(slot)
            && is_random_enemy_by_rng(slot.target.code)
            && slot.target.raw.is_empty()
    })?;
    let key = (skill_id, source_uid, slot.target.code);
    if let Some(moved) = step.act_effect.iter().find_map(|effect| {
        (effect.effect_type == Some(EffectType::Movefront as i32))
            .then_some(effect.target_id.unwrap_or_default())
            .filter(|uid| *uid != 0)
    }) {
        return Some((key, Some(moved)));
    }
    let front_enemy = round.ex_point_info.iter().find_map(|info| {
        let uid = info.uid.filter(|uid| *uid != 0)?;
        let opposite_team = (source_uid < 0) != (uid < 0);
        opposite_team.then_some(uid)
    });
    Some((key, front_enemy))
}

fn stage_opening_cast(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    stage: SetupStage,
) -> Option<(CastKey, Option<Vec<i64>>)> {
    let skill_id = step.act_id?;
    let slots = &catalog.get(skill_id)?.slots;
    let random = slots
        .iter()
        .filter(|slot| is_setup_stage_slot(slot, stage) && is_random_grant_target(slot.target.code))
        .collect::<Vec<_>>();
    let first = *random.first()?;
    let target_code = first.target.code;
    let source_uid = step.from_id.unwrap_or_default();
    let mut buff_ids = Vec::new();
    for slot in &random {
        if slot.target.code != target_code || slot.compiled_route != first.compiled_route {
            return None;
        }
        let (_, buff_id) = checked_grant(catalog, step, slot, source_uid)?;
        if buff_ids.contains(&buff_id) {
            return None;
        }
        buff_ids.push(buff_id);
    }
    if slots.iter().any(|other| {
        !random.iter().any(|slot| std::ptr::eq(*slot, other))
            && is_setup_stage_slot(other, stage)
            && (other.condition_target.code == target_code
                || other.target_from_condition
                || grant_id(other).is_some_and(|id| buff_ids.contains(&id)))
    }) {
        return None;
    }
    let targets = buff_ids
        .iter()
        .map(|buff_id| direct_target(step, source_uid, *buff_id))
        .collect();
    Some(((skill_id, source_uid, target_code), targets))
}

fn round_start_cast(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
) -> Option<(CastKey, Option<Vec<i64>>)> {
    if grant(catalog, step).is_some() {
        return None;
    }
    let round_start = stage_opening_cast(catalog, step, SetupStage::RoundStart);
    let round_start_late = stage_opening_cast(catalog, step, SetupStage::RoundStartLate);
    match (round_start, round_start_late) {
        (Some(choice), None) | (None, Some(choice)) => Some(choice),
        (Some(round_start), Some(round_start_late)) if round_start == round_start_late => {
            Some(round_start)
        }
        _ => None,
    }
}

fn opening_cast(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
) -> Option<(CastKey, Option<Vec<i64>>)> {
    if grant(catalog, step).is_some() {
        return None;
    }
    let enter = stage_opening_cast(catalog, step, SetupStage::EnterFight);
    let round_start = stage_opening_cast(catalog, step, SetupStage::RoundStart);
    match (enter, round_start) {
        (Some(choice), None) | (None, Some(choice)) => Some(choice),
        (Some(enter), Some(round_start)) if enter == round_start => Some(enter),
        _ => None,
    }
}

fn checked_grant(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    slot: &SkillEffectSlot,
    source_uid: i64,
) -> Option<(CastKey, i32)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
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

fn checked_status_copy(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    slot: &SkillEffectSlot,
    source_uid: i64,
) -> Option<CastKey> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let definition = behavior::registry::find(&slot.behavior)?;
    let target = &slot.target;
    (definition.kind == BehaviorKind::SelfRandomCopyBuffs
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
        && target.raw.is_empty())
    .then_some((skill_id, source_uid, target.code))
}

fn copied_buff_target(step: &FightStep, source_uid: i64) -> Option<i64> {
    let mut target = None;
    for effect in &step.act_effect {
        let Ok(kind) = effect
            .effect_type
            .ok_or(())
            .and_then(|value| EffectType::try_from(value).map_err(|_| ()))
        else {
            continue;
        };
        if !matches!(kind, EffectType::Buffadd | EffectType::Buffupdate) {
            continue;
        }
        if effect.buff_act_id.unwrap_or_default() != 0
            || effect.config_effect.unwrap_or_default() != 0
            || (kind == EffectType::Buffadd
                && effect.buff.as_ref()?.from_uid.unwrap_or_default() != source_uid)
        {
            return None;
        }
        let target_uid = effect.target_id.filter(|uid| *uid != 0)?;
        if let Some(existing) = target {
            if existing != target_uid {
                return None;
            }
        } else {
            target = Some(target_uid);
        }
    }
    target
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
        || kind == EffectType::Buffadd
            && change.buff.as_ref()?.from_uid.unwrap_or_default() != source_uid
    {
        return None;
    }
    change.target_id.filter(|uid| *uid != 0)
}

#[cfg(test)]
mod tests;
