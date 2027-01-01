use super::*;

pub(super) fn round_used_minimum_rank(
    minimum_rank: &i32,
    threshold: &i32,
    source_uid: i64,
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
) -> bool {
    managers.is_some_and(|managers| {
        let allies = pool.allies(source_uid);
        managers
            .card
            .completed_cast_ranks()
            .iter()
            .filter(|cast| allies.iter().any(|ally| ally.uid == cast.caster_uid))
            .filter(|cast| cast.ultimate_rank.unwrap_or(cast.judged_rank) >= *minimum_rank)
            .count()
            >= *threshold as usize
    })
}

pub(super) fn can_use_skill(skill_ids: &[i32], context: TargetContext) -> bool {
    // A SkillAction is published only after the cast is accepted. At that
    // boundary the committed active skill is the server-side proof that
    // this configured skill was usable.
    context.active_skill_id != 0 && skill_ids.contains(&context.active_skill_id)
}

pub(super) fn active_use_skill(
    slot: &i32,
    scope: crate::engine::skill::condition::parse::ActiveUseScope,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    use crate::engine::skill::{action::SkillExecutionMode, condition::parse::ActiveUseScope};

    let active = match context.active_skill_mode {
        SkillExecutionMode::Active | SkillExecutionMode::DirectBig | SkillExecutionMode::Device => {
            true
        }
        SkillExecutionMode::DeviceCard => scope == ActiveUseScope::Action,
        _ => false,
    };
    context.direct_skill_body
        && active
        && context.extra_skill_kind == 0
        && active_skill_has_real_source(pool, context)
        && active_use_slot_matches(*slot, context.active_skill_slot)
}

// Arg 0 is any active skill slot (1, 2, or 3); arg 4 is "Incantation 1, Incantation 2, or a
// Conduit skill" (Resonance Energy), i.e. any non-Ultimate slot.
fn active_use_slot_matches(slot: i32, active_slot: i32) -> bool {
    match slot {
        0 => matches!(active_slot, 1..=3),
        4 => matches!(active_slot, 1 | 2),
        slot => active_slot == slot,
    }
}

pub(super) fn active_use_skill_by_source(
    slot: &i32,
    condition_targets: &[i64],
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    context.direct_skill_body
        && matches!(
            context.active_skill_mode,
            crate::engine::skill::action::SkillExecutionMode::Active
                | crate::engine::skill::action::SkillExecutionMode::DirectBig
                | crate::engine::skill::action::SkillExecutionMode::Device
        )
        && context.extra_skill_kind == 0
        && active_skill_has_real_source(pool, context)
        && (*slot == 0 || context.active_skill_slot == *slot)
        && condition_targets.contains(&context.active_skill_source_uid)
}

pub(super) fn attack_target_buff_group(
    group_id: i32,
    condition_targets: &[i64],
    managers: Option<&BattleManagers>,
    context: TargetContext,
) -> bool {
    use crate::engine::skill::action::SkillExecutionMode;

    let Some(target_uid) = context.active_skill_primary_target else {
        return false;
    };
    let caster_uid = context.active_skill_source_uid;
    context.direct_skill_body
        && context.active_skill_mode == SkillExecutionMode::Active
        && context.extra_skill_kind == 0
        && context.active_skill_is_attack
        && condition_targets.contains(&caster_uid)
        && managers.is_some_and(|managers| {
            managers.buff.buff_group_type_count(target_uid, &[group_id]) > 0
        })
}

pub(super) fn use_skill_rank(ranks: &[i32], source_uid: i64, context: TargetContext) -> bool {
    if context.active_skill_source_uid != source_uid {
        return false;
    }
    if ranks.contains(&0) {
        context.extra_skill_kind == 0
    } else {
        context.active_skill_rank != 0 && ranks.contains(&context.active_skill_rank)
    }
}

pub(super) fn received_skill_rank(ranks: &[i32], context: TargetContext) -> bool {
    context.active_skill_rank != 0 && ranks.contains(&context.active_skill_rank)
}

pub(super) fn device_cast(source_uid: i64, context: TargetContext) -> bool {
    context.active_skill_source_uid == source_uid
        && context.active_skill_mode == crate::engine::skill::action::SkillExecutionMode::Device
}

pub(super) fn use_device_skill(pool: &TargetPool, context: TargetContext) -> bool {
    context.active_skill_is_attack
        && matches!(
            context.active_skill_mode,
            crate::engine::skill::action::SkillExecutionMode::Device
                | crate::engine::skill::action::SkillExecutionMode::DeviceCard
        )
        && active_skill_has_real_source(pool, context)
}

pub(super) fn specific_skill(
    group: &i32,
    rank: &i32,
    source_uid: i64,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    specific_skill_matches(source_uid, *group, *rank, pool, context)
}

pub(super) fn received_specific_skill(
    group: &i32,
    rank: &i32,
    condition_targets: &[i64],
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    if context.hit_target_uid == 0 {
        return false;
    }
    if !condition_targets.contains(&context.hit_target_uid) {
        return false;
    }
    specific_skill_matches(
        context.active_skill_source_uid,
        *group,
        *rank,
        pool,
        context,
    )
}

pub(super) fn use_ex_skill(
    slot: &i32,
    source_uid: i64,
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    (*slot == 0 || context.active_skill_slot == *slot)
        && (card_ultimate(source_uid, pool, managers, context)
            || active_assist_ultimate(action_owner(source_uid, context), managers, pool, context))
}

pub(super) fn action_ultimate(
    source_uid: i64,
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    card_ultimate(source_uid, pool, managers, context)
        || active_assist_ultimate(context.active_skill_source_uid, managers, pool, context)
}

pub(super) fn cast_ultimate(
    source_uid: i64,
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    use crate::engine::skill::action::SkillExecutionMode;

    if context.active_skill_mode == SkillExecutionMode::Device {
        let caster_uid = action_owner(source_uid, context);
        managers.is_some_and(|managers| {
            managers
                .conduit
                .is_unique_skill(caster_uid, context.active_skill_id)
        })
    } else {
        card_ultimate(source_uid, pool, managers, context)
    }
}

pub(super) fn after_ultimate(
    source_uid: i64,
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    cast_ultimate(source_uid, managers, pool, context)
        || active_assist_ultimate(action_owner(source_uid, context), managers, pool, context)
}

fn active_assist_ultimate(
    caster_uid: i64,
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    use crate::engine::{fight::versions::FightVersion, skill::action::SkillExecutionMode};

    context.active_skill_mode == SkillExecutionMode::Active
        && pool.is_assist_boss(caster_uid)
        && managers.is_some_and(|managers| {
            managers.fight_version() == FightVersion::V7
                && managers.catalog().skill_is_big(context.active_skill_id)
        })
}

pub(super) fn teammate_use_ex_skill(
    source_uid: i64,
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    let caster_uid = context.active_skill_source_uid;
    if caster_uid == 0 || caster_uid == source_uid {
        return false;
    }

    pool.allies(source_uid).iter().any(|ally| {
        ally.uid == caster_uid
            && ally.ex_skill != 0
            && managers.is_some_and(|managers| {
                crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
                    managers,
                    context.active_skill_id,
                    ally,
                )
            })
    }) || active_assist_ultimate(caster_uid, managers, pool, context)
        && pool.team_type(caster_uid) == pool.team_type(source_uid)
}

pub(super) fn active_skill_rank(
    compare: &ConditionCompare,
    ranks: &[i32],
    skill_rank: i32,
) -> bool {
    if skill_rank == 0 || ranks.is_empty() {
        return false;
    }
    match compare {
        ConditionCompare::NotEqual => !ranks.contains(&skill_rank),
        _ => ranks
            .iter()
            .any(|rank| compare_value(skill_rank, *compare, *rank)),
    }
}
