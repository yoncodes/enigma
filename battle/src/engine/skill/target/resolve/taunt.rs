use super::*;

pub(crate) fn taunt_target(
    source_uid: i64,
    current_target: Option<i64>,
    pool: &TargetPool,
    active_skill_is_attack: bool,
    extra_skill_kind: i32,
) -> Option<i64> {
    if !active_skill_is_attack || extra_skill_kind != 0 {
        return None;
    }
    let taunted = pool
        .field_enemies(source_uid)
        .into_iter()
        .filter(|entity| {
            entity.has_buff_act_kind(crate::engine::skill::buff_act::registry::BuffActKind::Taunt)
        })
        .collect::<Vec<_>>();
    if taunted.is_empty()
        || taunted
            .iter()
            .any(|entity| Some(entity.uid) == current_target)
    {
        return None;
    }
    Some(taunted[0].uid)
}

pub(super) fn redirect_taunted_single_target(
    targets: Vec<i64>,
    source_uid: i64,
    pool: &TargetPool,
    context: TargetContext,
) -> Vec<i64> {
    if targets.len() != 1 {
        return targets;
    }
    taunt_target(
        source_uid,
        targets.first().copied(),
        pool,
        context.active_skill_is_attack,
        context.extra_skill_kind,
    )
    .map(|uid| vec![uid])
    .unwrap_or(targets)
}

pub(super) fn redirect_mock_taunted_single_target(
    targets: Vec<i64>,
    source_uid: i64,
    pool: &TargetPool,
    context: TargetContext,
) -> Vec<i64> {
    if !context.active_skill_is_attack || targets.len() != 1 {
        return targets;
    }
    let priority_targets = pool
        .field_enemies(source_uid)
        .into_iter()
        .filter(|entity| {
            entity
                .has_buff_act_kind(crate::engine::skill::buff_act::registry::BuffActKind::MockTaunt)
        })
        .collect::<Vec<_>>();
    if priority_targets.is_empty()
        || priority_targets
            .iter()
            .any(|entity| Some(entity.uid) == targets.first().copied())
    {
        return targets;
    }
    vec![priority_targets[0].uid]
}

pub(super) fn prioritize_provoked_target(
    mut targets: Vec<i64>,
    source_uid: i64,
    pool: &TargetPool,
    context: TargetContext,
) -> Vec<i64> {
    if targets.is_empty() {
        return targets;
    }
    let Some(provoke_source) = provoke_target(source_uid, pool, context.active_skill_is_attack)
    else {
        return targets;
    };
    if targets.len() == 1 {
        return vec![provoke_source];
    }
    if let Some(index) = targets.iter().position(|uid| *uid == provoke_source) {
        let primary = targets.remove(index);
        targets.insert(0, primary);
    }
    targets
}

pub(crate) fn provoke_target(
    source_uid: i64,
    pool: &TargetPool,
    active_skill_is_attack: bool,
) -> Option<i64> {
    if !active_skill_is_attack {
        return None;
    }
    let provoke_source = pool
        .entity(source_uid)?
        .buff_source_for_kind(crate::engine::skill::buff_act::registry::BuffActKind::Provoke)?;
    pool.field_enemies(source_uid)
        .iter()
        .any(|enemy| enemy.uid == provoke_source)
        .then_some(provoke_source)
}

pub(crate) fn confused_target(
    source_uid: i64,
    skill_id: i32,
    card_index: i32,
    pool: &TargetPool,
    catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
) -> Option<i64> {
    let source = pool.entity(source_uid)?;
    if !source.has_buff_act_kind(crate::engine::skill::buff_act::registry::BuffActKind::Confusion) {
        return None;
    }
    let target_limit = catalog.target_limit(skill_id);
    let candidates: Vec<i64> = if target_limit == 2 {
        pool.field_allies(source_uid)
            .into_iter()
            .filter(|entity| entity.current_hp > 0)
            .map(|entity| entity.uid)
            .collect()
    } else if target_limit == 1 {
        pool.field_enemies(source_uid)
            .into_iter()
            .filter(|entity| entity.current_hp > 0 && entity.can_receive_enemy_aim(pool.catalog()))
            .map(|entity| entity.uid)
            .collect()
    } else {
        return None;
    };
    determinism.choose_confused_target(source_uid, skill_id, card_index, &candidates)
}

pub(crate) fn preserves_selected_frame_target(
    code: i32,
    source_uid: i64,
    selected_uid: i64,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    if pool.entity(selected_uid).is_none() {
        return false;
    }
    matches!(
        target_rule(code),
        Some(
            TargetRule::AlliesPreservingSelection
                | TargetRule::MainAllies
                | TargetRule::EnemiesIncludingSpecial
        )
    ) || target_rule(code) == Some(TargetRule::SelectedTarget)
        && context.active_skill_is_attack
        && pool
            .team_type(source_uid)
            .is_some_and(|source_team| pool.team_type(selected_uid) == Some(source_team))
        // The highest-Moxie ally casts the delegated Ultimate; the action
        // itself stays on the unit the player selected.
        || target_rule(code) == Some(TargetRule::HighestExPointAlly)
            && pool.team_type(selected_uid).is_some()
}
