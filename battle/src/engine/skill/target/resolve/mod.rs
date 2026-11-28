use crate::engine::{
    fight::rules::BattleRuleSide,
    manager::{BattleManagers, buff::BuffStatus, emitter},
    runtime::determinism::RoundDeterminism,
    skill::target::{
        BehaviorTargetOrder, TargetContext, TargetEntity, TargetPool, request::TargetRequest,
    },
};

mod battle_tag;
mod burn_priority;
mod highest_moxie;
mod self_anchor;

pub struct TargetResolver;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetRule {
    Logic,
    Fixed(i64),
    EventSubject,
    EventSource,
    Source,
    AllActiveEntities,
    AlliedSide,
    Allies,
    AlliesPreservingSelection,
    AssistBoss,
    BossAllies,
    MainAllies,
    OtherAllies,
    BoundAlly,
    RandomAllyByRng,
    RandomOtherAllyByRng,
    LowestHpPercentageAlly,
    HighestAttackAlly,
    LowestExPointAlly,
    HighestExPointAlly,
    AllyPosition(i32),
    AdjacentAllies,
    AdjacentAlly(i32),
    RelativeAllies { before: bool, include_source: bool },
    AlliesWithBattleTag,
    AlliesWithMonsterLabel(i32),
    AlliesWithCareer(i32),
    Runtime,
    SynchronizationTarget,
    SingleOrRandomEnemy,
    RandomEnemyByRng,
    EnemiesIncludingSpecial,
    PriorityBossEnemy,
    LowestHpPercentageEnemy,
    HighestAttackEnemy,
    HighestHpEnemy,
    SecondaryEnemies,
    EnemyMostShell,
    EnemyMostQueuedAttacks,
    EnemyPosition(i32),
    BurnPriorityEnemy,
    RandomEnemy,
    EnemyWithSourceModelLabel,
    PriorityEnemyWithBuffType,
    Enemies,
    EnemyWithBuffAct,
    EnemiesWithMonsterLabel(i32),
    AlliesWithBuff,
    AlliesWithStatus,
    AlliesWithoutStatus,
    SelectedTarget,
    PriorityEnemyWithMonsterLabel(i32),
}

pub fn is_random_other_ally(target_code: i32) -> bool {
    matches!(
        target_rule(target_code),
        Some(TargetRule::RandomOtherAllyByRng)
    )
}

pub(crate) fn is_random_enemy_by_rng(target_code: i32) -> bool {
    matches!(target_rule(target_code), Some(TargetRule::RandomEnemyByRng))
}

pub(crate) fn is_fixed_ally(code: i32) -> bool {
    matches!(
        target_rule(code),
        Some(TargetRule::Source | TargetRule::AllyPosition(_))
    )
}

pub(crate) fn uses_rng(target_code: i32) -> bool {
    matches!(
        target_rule(target_code),
        Some(
            TargetRule::SingleOrRandomEnemy
                | TargetRule::RandomEnemyByRng
                | TargetRule::RandomAllyByRng
                | TargetRule::RandomOtherAllyByRng
                | TargetRule::RandomEnemy
                | TargetRule::BurnPriorityEnemy
        )
    )
}

impl TargetResolver {
    pub(crate) fn preferred_enemy(
        source: i64,
        marker: i32,
        pool: &TargetPool,
        managers: &BattleManagers,
    ) -> Option<i64> {
        pool.enemies(source, true)
            .iter()
            .find(|enemy| managers.buff.has_active_buff_id(enemy.uid, marker))
            .map(|enemy| enemy.uid)
    }

    pub fn order_behavior_candidates(
        targets: &mut [i64],
        order: BehaviorTargetOrder,
        managers: &BattleManagers,
    ) {
        if order == BehaviorTargetOrder::Resolved {
            return;
        }
        let identity_order = managers
            .entity
            .registration_ordered_uids()
            .collect::<Vec<_>>();
        let mut bucket_count = 16;
        while identity_order.len() > bucket_count * 3 / 4 {
            bucket_count *= 2;
        }
        targets.sort_by_key(|uid| {
            let bits = *uid as u64;
            let hash = (bits ^ (bits >> 32)) as u32;
            let bucket = (hash ^ (hash >> 16)) as usize & (bucket_count - 1);
            let inserted = identity_order
                .iter()
                .position(|known_uid| known_uid == uid)
                .unwrap_or(usize::MAX);
            (bucket, inserted)
        });
    }

    pub fn retarget_stale_explicit(
        source_uid: i64,
        target_uid: i64,
        pool: &TargetPool,
        managers: &BattleManagers,
    ) -> Option<i64> {
        let current = pool.runtime_view(managers);
        if current.entity(target_uid).is_some() {
            return Some(target_uid);
        }

        let source_team = pool.team_type(source_uid)?;
        let target_team = pool.team_type(target_uid)?;
        if source_team == target_team {
            current
                .field_allies(source_uid)
                .first()
                .map(|entity| entity.uid)
        } else {
            current
                .field_enemies(source_uid)
                .first()
                .map(|entity| entity.uid)
        }
    }

    pub(crate) fn is_highest_moxie(request: &TargetRequest) -> bool {
        target_rule(request.code) == Some(TargetRule::HighestExPointAlly)
            && highest_moxie::supports(&request.raw)
    }

    pub fn resolve(
        request: &TargetRequest,
        skill_id: i32,
        source_uid: i64,
        pool: &TargetPool,
        determinism: &mut RoundDeterminism,
    ) -> Vec<i64> {
        Self::resolve_with_context(
            request,
            skill_id,
            source_uid,
            pool,
            determinism,
            TargetContext::default(),
        )
    }

    pub fn resolve_with_context(
        request: &TargetRequest,
        skill_id: i32,
        source_uid: i64,
        pool: &TargetPool,
        determinism: &mut RoundDeterminism,
        context: TargetContext,
    ) -> Vec<i64> {
        Self::resolve_with_managers_and_context(
            request,
            skill_id,
            source_uid,
            pool,
            determinism,
            None,
            context,
        )
    }

    pub fn resolve_with_managers_and_context(
        request: &TargetRequest,
        skill_id: i32,
        source_uid: i64,
        pool: &TargetPool,
        determinism: &mut RoundDeterminism,
        managers: Option<&BattleManagers>,
        context: TargetContext,
    ) -> Vec<i64> {
        Self::resolve_request(
            request,
            crate::engine::skill::action::SkillRequest {
                skill_id,
                source_uid,
            },
            pool,
            determinism,
            managers,
            context,
            false,
        )
    }

    fn resolve_request(
        request: &TargetRequest,
        actor: crate::engine::skill::action::SkillRequest,

        pool: &TargetPool,
        determinism: &mut RoundDeterminism,
        managers: Option<&BattleManagers>,
        context: TargetContext,
        action: bool,
    ) -> Vec<i64> {
        let crate::engine::skill::action::SkillRequest {
            skill_id,
            source_uid,
        } = actor;
        let rule = target_rule(request.code);
        if rule.is_none() {
            eprintln!(
                "unsupported target: code={} raw={:?} skill={} source={}",
                request.code, request.raw, skill_id, source_uid,
            );
        }
        let Some(rule) = rule else {
            return Vec::new();
        };
        if matches!(
            rule,
            TargetRule::RandomAllyByRng
                | TargetRule::RandomOtherAllyByRng
                | TargetRule::SingleOrRandomEnemy
                | TargetRule::RandomEnemyByRng
                | TargetRule::RandomEnemy
                | TargetRule::BurnPriorityEnemy
        ) && (action || rule != TargetRule::BurnPriorityEnemy)
            && let Some(targets) =
                determinism.take_skill_targets(skill_id, source_uid, request.code)
        {
            let candidates = match rule {
                TargetRule::BurnPriorityEnemy => {
                    burn_priority::candidates(pool, source_uid, managers)
                }
                TargetRule::RandomAllyByRng => pool.field_allies(source_uid),
                TargetRule::RandomOtherAllyByRng => pool
                    .field_allies(source_uid)
                    .into_iter()
                    .filter(|entity| entity.uid != source_uid)
                    .collect(),
                _ => pool.field_enemies(source_uid),
            };
            if !targets.is_empty()
                && targets
                    .iter()
                    .all(|uid| candidates.iter().any(|candidate| candidate.uid == *uid))
            {
                return targets;
            }
            eprintln!(
                "invalid captured target: code={} skill={} source={} captured={targets:?}",
                request.code, skill_id, source_uid,
            );
        }

        let mut targets = match rule {
            TargetRule::Logic => {
                logic_target(source_uid, skill_id, pool, determinism, managers, context)
            }
            TargetRule::Fixed(uid) => vec![uid],
            TargetRule::EventSubject => runtime_target(context),
            TargetRule::EventSource => event_source(context),
            TargetRule::Source => vec![source_uid],
            TargetRule::AllActiveEntities => {
                pool.active_entities().map(|entity| entity.uid).collect()
            }
            TargetRule::AlliedSide => pool
                .team_type(source_uid)
                .and_then(BattleRuleSide::from_id)
                .map_or_else(Vec::new, |side| side.owner_uids().to_vec()),
            TargetRule::Allies | TargetRule::AlliesPreservingSelection => {
                if crate::engine::fight::rules::is_side_uid(source_uid) {
                    vec![source_uid]
                } else {
                    uids(pool.allies(source_uid))
                }
            }
            TargetRule::AssistBoss => pool.assist_boss(source_uid),
            TargetRule::BossAllies => pool.boss_allies(source_uid),
            TargetRule::MainAllies => uids(pool.main_allies(source_uid)),
            TargetRule::OtherAllies => other_allies(pool, source_uid, context),
            TargetRule::BoundAlly => managers
                .and_then(|managers| managers.contract.bound_uid(source_uid))
                .into_iter()
                .collect(),
            TargetRule::RandomAllyByRng => {
                random_ally_by_rng(&pool.field_allies(source_uid), determinism)
            }
            TargetRule::RandomOtherAllyByRng => random_ally_by_rng(
                &pool
                    .field_allies(source_uid)
                    .into_iter()
                    .filter(|entity| entity.uid != source_uid)
                    .collect::<Vec<_>>(),
                determinism,
            ),
            TargetRule::LowestHpPercentageAlly => {
                lowest_hp_percentage(&pool.field_allies(source_uid))
            }
            TargetRule::HighestAttackAlly => {
                highest_attack(&pool.field_allies(source_uid), managers)
            }
            TargetRule::LowestExPointAlly => lowest_ex_point(&pool.field_allies(source_uid)),
            TargetRule::HighestExPointAlly if !action && !request.raw.is_empty() => Vec::new(),
            TargetRule::HighestExPointAlly => highest_moxie::select(
                &request.raw,
                pool.main_allies(source_uid),
                source_uid,
                managers,
                action.then_some(context.runtime_target_uid),
            ),
            TargetRule::AllyPosition(position) => at_position(pool.allies(source_uid), position),
            TargetRule::AdjacentAllies => adjacent_allies(pool.allies(source_uid), source_uid),
            TargetRule::AdjacentAlly(offset) => {
                adjacent_ally(pool.allies(source_uid), source_uid, offset)
            }
            TargetRule::RelativeAllies {
                before,
                include_source,
            } => {
                allies_before_or_after(pool.allies(source_uid), source_uid, before, include_source)
            }
            TargetRule::AlliesWithBattleTag => request
                .raw
                .first()
                .map_or_else(Vec::new, |&tag| battle_tag::allies(pool, source_uid, tag)),
            TargetRule::AlliesWithMonsterLabel(label) => {
                entities_with_monster_label(pool.allies(source_uid), label)
            }
            TargetRule::AlliesWithCareer(career) => pool
                .allies(source_uid)
                .iter()
                .filter(|entity| entity.has_career(career))
                .map(|entity| entity.uid)
                .collect(),
            TargetRule::Runtime => runtime_target(context),
            TargetRule::SelectedTarget => selected_target(pool, source_uid, context),
            TargetRule::SynchronizationTarget => runtime_target(context),
            TargetRule::SingleOrRandomEnemy => {
                single_and_random_enemy(&pool.field_enemies(source_uid), context)
            }
            TargetRule::RandomEnemyByRng => {
                random_enemy_by_rng(&pool.field_enemies(source_uid), context, determinism)
            }
            TargetRule::EnemiesIncludingSpecial => uids(pool.enemies(source_uid, true)),
            TargetRule::PriorityBossEnemy => pool.first_boss_enemy(source_uid),
            TargetRule::LowestHpPercentageEnemy => {
                lowest_hp_percentage(&pool.field_enemies(source_uid))
            }
            TargetRule::HighestAttackEnemy => {
                highest_attack(&pool.field_enemies(source_uid), managers)
            }
            TargetRule::HighestHpEnemy => highest_hp(source_uid, pool, managers),
            TargetRule::SecondaryEnemies => {
                secondary_targets(&pool.field_enemies(source_uid), context)
            }
            TargetRule::EnemyMostShell => enemy_with_most_shell(
                &pool.field_enemies(source_uid),
                source_uid,
                managers,
                context,
            ),
            TargetRule::EnemyMostQueuedAttacks => {
                enemy_with_most_queued_attacks(&pool.field_enemies(source_uid), managers)
            }
            // "If the target has ..." checks read the enemy the action hit.
            TargetRule::BurnPriorityEnemy if !action && context.runtime_target_uid != 0 => {
                vec![context.runtime_target_uid]
            }
            TargetRule::BurnPriorityEnemy => burn_priority::select(
                &burn_priority::candidates(pool, source_uid, managers),
                determinism,
            ),
            TargetRule::EnemyPosition(position) => {
                at_position(&pool.field_enemies(source_uid), position)
            }
            TargetRule::RandomEnemy => random_enemy(&pool.field_enemies(source_uid), context),
            TargetRule::EnemyWithSourceModelLabel => enemy_with_source_model_label(
                &pool.field_enemies(source_uid),
                pool.entity(source_uid),
            ),
            TargetRule::PriorityEnemyWithBuffType => match request.raw.as_slice() {
                [buff_type] => priority_enemy_with_buff_type(pool, source_uid, *buff_type),
                _ => Vec::new(),
            },
            TargetRule::Enemies => uids(&pool.field_enemies(source_uid)),
            TargetRule::EnemyWithBuffAct => enemy_with_buff_act_kind(
                &pool.field_enemies(source_uid),
                crate::engine::skill::buff_act::registry::BuffActKind::TargetingTag,
                context,
            ),
            TargetRule::EnemiesWithMonsterLabel(label) => {
                entities_with_monster_label(&pool.field_enemies(source_uid), label)
            }
            TargetRule::PriorityEnemyWithMonsterLabel(label) => {
                priority_enemy_with_monster_label(&pool.field_enemies(source_uid), label, context)
            }
            TargetRule::AlliesWithBuff => match request.raw.as_slice() {
                &[buff_id] if buff_id > 0 => pool
                    .main_allies(source_uid)
                    .iter()
                    .filter(|ally| ally.has_buff_id(buff_id))
                    .map(|ally| ally.uid)
                    .collect(),
                _ => Vec::new(),
            },
            TargetRule::AlliesWithStatus => allies_by_status(pool, source_uid, request, true),
            TargetRule::AlliesWithoutStatus => allies_by_status(pool, source_uid, request, false),
        };
        if rule == TargetRule::EnemiesIncludingSpecial
            && let Some(priority_uid) = if context.active_skill_is_attack
                && (context.causing_skill_target_uid != 0
                    || managers.is_none_or(|managers| managers.catalog().skill_is_attack(skill_id)))
            {
                Some(if context.causing_skill_target_uid != 0 {
                    context.causing_skill_target_uid
                } else {
                    context.runtime_target_uid
                })
            } else {
                (context.card_selected_target_uid != 0).then_some(context.card_selected_target_uid)
            }
            && let Some(index) = targets.iter().position(|uid| *uid == priority_uid)
        {
            let primary = targets.remove(index);
            targets.insert(0, primary);
        }
        targets
    }

    pub fn resolve_action_targets(
        request: &TargetRequest,
        skill_id: i32,
        source_uid: i64,
        pool: &TargetPool,
        determinism: &mut RoundDeterminism,
        managers: Option<&BattleManagers>,
        context: TargetContext,
    ) -> Vec<i64> {
        let targets = Self::resolve_request(
            request,
            crate::engine::skill::action::SkillRequest {
                skill_id,
                source_uid,
            },
            pool,
            determinism,
            managers,
            context,
            true,
        );
        let targets = prioritize_provoked_target(targets, source_uid, pool, context);
        let targets = redirect_taunted_single_target(targets, source_uid, pool, context);
        redirect_mock_taunted_single_target(targets, source_uid, pool, context)
    }

    pub fn resolve_primary_candidates(
        request: &TargetRequest,
        skill_id: i32,
        source_uid: i64,
        pool: &TargetPool,
        determinism: &RoundDeterminism,
        managers: Option<&BattleManagers>,
        context: TargetContext,
    ) -> Vec<i64> {
        let targets_enemy = targets_enemy(request.code).or_else(|| {
            matches!(target_rule(request.code), Some(TargetRule::SelectedTarget)).then_some(
                context.active_skill_is_attack
                    || context.active_skill_effect_tag
                        == crate::engine::skill::effect::catalog::SkillEffectTag::Debuff as i32,
            )
        });
        let mut resolved = Vec::new();
        for runtime_target_uid in pool.entities().filter_map(|entity| {
            let source_team = pool.team_type(source_uid)?;
            let target_team = pool.team_type(entity.uid)?;
            targets_enemy
                .is_none_or(|enemy| (source_team != target_team) == enemy)
                .then_some(entity.uid)
        }) {
            let mut determinism = determinism.clone();
            let targets = Self::resolve_action_targets(
                request,
                skill_id,
                source_uid,
                pool,
                &mut determinism,
                managers,
                TargetContext {
                    runtime_target_uid,
                    ..context
                },
            );
            if let Some(target_uid) = targets
                .iter()
                .copied()
                .find(|target_uid| {
                    *target_uid == runtime_target_uid && pool.entity(*target_uid).is_some()
                })
                .or_else(|| {
                    targets
                        .into_iter()
                        .find(|target_uid| pool.entity(*target_uid).is_some())
                })
                && !resolved.contains(&target_uid)
            {
                resolved.push(target_uid);
            }
        }
        resolved
    }
}

fn redirect_taunted_single_target(
    targets: Vec<i64>,
    source_uid: i64,
    pool: &TargetPool,
    context: TargetContext,
) -> Vec<i64> {
    if !context.active_skill_is_attack || targets.len() != 1 {
        return targets;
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
            .any(|entity| Some(entity.uid) == targets.first().copied())
    {
        return targets;
    }
    vec![taunted[0].uid]
}

fn redirect_mock_taunted_single_target(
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

fn prioritize_provoked_target(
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

pub fn is_mapped_target_code(code: i32) -> bool {
    target_rule(code).is_some()
}

pub fn is_supported_target(request: &TargetRequest) -> bool {
    target_rule(request.code).is_some_and(|rule| match rule {
        TargetRule::AlliesWithBuff | TargetRule::PriorityEnemyWithBuffType => {
            matches!(request.raw.as_slice(), [buff] if *buff > 0)
        }
        TargetRule::HighestExPointAlly => request.raw.is_empty(),
        _ => true,
    })
}

pub(crate) fn compile_logic_target(mut request: TargetRequest) -> Option<TargetRequest> {
    match target_rule(request.code)? {
        TargetRule::HighestExPointAlly => {
            return highest_moxie::supports(&request.raw).then_some(request);
        }
        TargetRule::PriorityEnemyWithBuffType => {}
        _ => request.raw.clear(),
    }
    is_supported_target(&request).then_some(request)
}

pub(crate) fn preserves_selected_frame_target(
    code: i32,
    source_uid: i64,
    selected_uid: i64,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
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

pub fn targets_enemy(code: i32) -> Option<bool> {
    match target_rule(code)? {
        TargetRule::Source
        | TargetRule::AlliedSide
        | TargetRule::Allies
        | TargetRule::AlliesPreservingSelection
        | TargetRule::AssistBoss
        | TargetRule::BossAllies
        | TargetRule::MainAllies
        | TargetRule::OtherAllies
        | TargetRule::BoundAlly
        | TargetRule::RandomAllyByRng
        | TargetRule::RandomOtherAllyByRng
        | TargetRule::LowestHpPercentageAlly
        | TargetRule::HighestAttackAlly
        | TargetRule::LowestExPointAlly
        | TargetRule::HighestExPointAlly
        | TargetRule::AllyPosition(_)
        | TargetRule::AdjacentAllies
        | TargetRule::AdjacentAlly(_)
        | TargetRule::RelativeAllies { .. }
        | TargetRule::AlliesWithBattleTag
        | TargetRule::AlliesWithMonsterLabel(_)
        | TargetRule::AlliesWithCareer(_)
        | TargetRule::AlliesWithBuff
        | TargetRule::AlliesWithStatus
        | TargetRule::AlliesWithoutStatus => Some(false),
        TargetRule::SingleOrRandomEnemy
        | TargetRule::RandomEnemyByRng
        | TargetRule::EnemiesIncludingSpecial
        | TargetRule::PriorityBossEnemy
        | TargetRule::LowestHpPercentageEnemy
        | TargetRule::HighestAttackEnemy
        | TargetRule::HighestHpEnemy
        | TargetRule::SecondaryEnemies
        | TargetRule::EnemyMostShell
        | TargetRule::EnemyMostQueuedAttacks
        | TargetRule::EnemyPosition(_)
        | TargetRule::BurnPriorityEnemy
        | TargetRule::RandomEnemy
        | TargetRule::EnemyWithSourceModelLabel
        | TargetRule::PriorityEnemyWithBuffType
        | TargetRule::Enemies
        | TargetRule::EnemyWithBuffAct
        | TargetRule::PriorityEnemyWithMonsterLabel(_)
        | TargetRule::EnemiesWithMonsterLabel(_) => Some(true),
        TargetRule::Logic
        | TargetRule::Fixed(_)
        | TargetRule::EventSubject
        | TargetRule::EventSource
        | TargetRule::AllActiveEntities
        | TargetRule::Runtime
        | TargetRule::SelectedTarget
        | TargetRule::SynchronizationTarget => None,
    }
}

fn target_rule(code: i32) -> Option<TargetRule> {
    Some(match code {
        0 => TargetRule::Logic,
        6 => TargetRule::Fixed(emitter::UID),
        8 => TargetRule::Fixed(crate::engine::fight::rules::ATTACKER_SIDE_UID),
        super::request::SOURCE_TARGET_CODE => TargetRule::Source,
        super::request::ALLIED_SIDE_TARGET_CODE => TargetRule::AlliedSide,
        5 | 104 | 105 => TargetRule::Allies,
        130 => TargetRule::AlliesPreservingSelection,
        1005 => TargetRule::BossAllies,
        super::request::MAIN_ALLIES_TARGET_CODE => TargetRule::MainAllies,
        102 => TargetRule::OtherAllies,
        309 => TargetRule::BoundAlly,
        310 => TargetRule::AlliesWithBuff,
        106 => TargetRule::RandomAllyByRng,
        131 => TargetRule::RandomOtherAllyByRng,
        107 | 109 => TargetRule::LowestHpPercentageAlly,
        108 => TargetRule::HighestAttackAlly,
        111 => TargetRule::LowestExPointAlly,
        112 => TargetRule::HighestExPointAlly,
        113..=116 => TargetRule::AllyPosition(code - 112),
        117 => TargetRule::AdjacentAllies,
        118 => TargetRule::AdjacentAlly(1),
        119 | 128 => TargetRule::AdjacentAlly(-1),
        129 => TargetRule::AdjacentAlly(1),
        120 => TargetRule::RelativeAllies {
            before: true,
            include_source: true,
        },
        121 => TargetRule::RelativeAllies {
            before: true,
            include_source: false,
        },
        122 => TargetRule::RelativeAllies {
            before: false,
            include_source: true,
        },
        123 => TargetRule::RelativeAllies {
            before: false,
            include_source: false,
        },
        124 => TargetRule::AllyPosition(1),
        125 => TargetRule::AllyPosition(2),
        127 => TargetRule::AllyPosition(4),
        132 => TargetRule::AlliesWithBattleTag,
        1001 => TargetRule::AlliesWithMonsterLabel(1),
        1002 => TargetRule::AlliesWithMonsterLabel(2),
        1003 => TargetRule::AlliesWithMonsterLabel(3),
        1004 => TargetRule::AlliesWithMonsterLabel(4),
        1007 => TargetRule::AlliesWithMonsterLabel(7),
        1008 => TargetRule::AlliesWithMonsterLabel(8),
        1009 => TargetRule::AlliesWithMonsterLabel(9),
        1010 => TargetRule::AlliesWithMonsterLabel(10),
        3101..=3106 => TargetRule::AlliesWithCareer(code - 3100),
        1 => TargetRule::SelectedTarget,
        203 => TargetRule::EventSource,
        204 | 205 | 233 | 303 => TargetRule::Runtime,
        7 => TargetRule::SynchronizationTarget,
        201 => TargetRule::SingleOrRandomEnemy,
        206 => TargetRule::RandomEnemyByRng,
        super::request::ALL_ENEMIES_TARGET_CODE => TargetRule::EnemiesIncludingSpecial,
        221 => TargetRule::PriorityBossEnemy,
        210 => TargetRule::LowestHpPercentageEnemy,
        207 => TargetRule::HighestAttackEnemy,
        208 => TargetRule::HighestHpEnemy,
        216 | 252 => TargetRule::SecondaryEnemies,
        235 => TargetRule::EnemyMostShell,
        244 => TargetRule::EnemyMostQueuedAttacks,
        222..=225 => TargetRule::EnemyPosition(code - 221),
        231 => TargetRule::BurnPriorityEnemy,
        232 => TargetRule::EnemyPosition(7),
        226..=229 => TargetRule::EnemyPosition(code - 225),
        230 => TargetRule::PriorityEnemyWithMonsterLabel(3097),
        234 => TargetRule::AssistBoss,
        236 => TargetRule::RandomEnemy,
        245 => TargetRule::EnemyWithSourceModelLabel,
        247 => TargetRule::PriorityEnemyWithBuffType,
        249 => TargetRule::AlliesWithStatus,
        250 => TargetRule::AlliesWithoutStatus,
        301 => TargetRule::AllActiveEntities,
        302 => TargetRule::Enemies,
        307 => TargetRule::EnemyWithBuffAct,
        2001 => TargetRule::EnemiesWithMonsterLabel(1),
        4101 => TargetRule::EnemiesWithMonsterLabel(101),
        _ => return None,
    })
}

fn allies_by_status(
    pool: &TargetPool,
    source_uid: i64,
    request: &TargetRequest,
    present: bool,
) -> Vec<i64> {
    let status = request
        .raw
        .first()
        .copied()
        .map(BuffStatus::from_id)
        .unwrap_or(BuffStatus::Unknown);
    pool.field_allies(source_uid)
        .iter()
        .filter(|entity| entity.has_buff_status(status) == present)
        .map(|entity| entity.uid)
        .collect()
}

fn logic_target(
    source_uid: i64,
    skill_id: i32,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    managers: Option<&BattleManagers>,
    context: TargetContext,
) -> Vec<i64> {
    if context.logic_target != 0 {
        let mut nested = context;
        nested.logic_target = 0;
        return TargetResolver::resolve_with_managers_and_context(
            &TargetRequest {
                code: context.logic_target,
                raw: Vec::new(),
            },
            skill_id,
            source_uid,
            pool,
            determinism,
            managers,
            nested,
        );
    }

    if context.runtime_target_uid != 0 {
        return vec![context.runtime_target_uid];
    }

    vec![source_uid]
}

fn runtime_target(context: TargetContext) -> Vec<i64> {
    if context.runtime_target_uid == 0 {
        Vec::new()
    } else {
        vec![context.runtime_target_uid]
    }
}

fn event_source(context: TargetContext) -> Vec<i64> {
    (context.event_source_uid != 0)
        .then_some(context.event_source_uid)
        .into_iter()
        .collect()
}

fn selected_target(pool: &TargetPool, source_uid: i64, context: TargetContext) -> Vec<i64> {
    let selected = runtime_target(context);
    let enemies = pool.field_enemies(source_uid);
    if !context.active_skill_is_attack
        || selected
            .first()
            .is_some_and(|selected_uid| enemies.iter().any(|enemy| enemy.uid == *selected_uid))
    {
        return selected;
    }
    enemies
        .first()
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn uids(entities: &[TargetEntity]) -> Vec<i64> {
    entities.iter().map(|entity| entity.uid).collect()
}

fn other_allies(pool: &TargetPool, source_uid: i64, context: TargetContext) -> Vec<i64> {
    let mut targets = pool
        .field_allies(source_uid)
        .iter()
        .filter(|entity| entity.uid != source_uid)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    let runtime_target = context.runtime_target_uid;
    if runtime_target != 0
        && runtime_target != source_uid
        && pool.entity(runtime_target).is_none()
        && pool
            .team_type(source_uid)
            .is_some_and(|team| pool.team_type(runtime_target) == Some(team))
        && !targets.contains(&runtime_target)
    {
        targets.push(runtime_target);
    }
    targets
}

fn at_position(entities: &[TargetEntity], position: i32) -> Vec<i64> {
    entities
        .iter()
        .filter(|entity| entity.position == position)
        .map(|entity| entity.uid)
        .collect()
}

fn adjacent_ally(entities: &[TargetEntity], source_uid: i64, offset: i32) -> Vec<i64> {
    let target_position = position_of(entities, source_uid) + offset;
    if target_position <= 0 {
        return Vec::new();
    }

    at_position(entities, target_position)
}

fn adjacent_allies(entities: &[TargetEntity], source_uid: i64) -> Vec<i64> {
    let source_position = position_of(entities, source_uid);
    entities
        .iter()
        .filter(|entity| entity.uid != source_uid)
        .filter(|entity| {
            entity.position > 0
                && (entity.position == source_position - 1
                    || entity.position == source_position + 1)
        })
        .map(|entity| entity.uid)
        .collect()
}

fn allies_before_or_after(
    entities: &[TargetEntity],
    source_uid: i64,
    before: bool,
    include_source: bool,
) -> Vec<i64> {
    let source_position = position_of(entities, source_uid);
    let mut output: Vec<i64> = entities
        .iter()
        .filter(|entity| entity.uid != source_uid)
        .filter(|entity| {
            if before {
                entity.position > 0 && entity.position < source_position
            } else {
                entity.position > source_position
            }
        })
        .map(|entity| entity.uid)
        .collect();

    if include_source {
        output.insert(0, source_uid);
    }

    output
}

fn position_of(entities: &[TargetEntity], uid: i64) -> i32 {
    entities
        .iter()
        .find(|entity| entity.uid == uid)
        .map(|entity| entity.position)
        .unwrap_or_default()
}

fn random_ally_by_rng(entities: &[TargetEntity], determinism: &mut RoundDeterminism) -> Vec<i64> {
    determinism
        .lua_random_index(entities.len())
        .map(|index| vec![entities[index].uid])
        .unwrap_or_default()
}

fn lowest_hp_percentage(entities: &[TargetEntity]) -> Vec<i64> {
    entities
        .iter()
        .min_by(|left, right| {
            compare_hp_percentage(left.current_hp, left.max_hp, right.current_hp, right.max_hp)
                .then_with(|| left.position.cmp(&right.position))
                .then_with(|| left.uid.cmp(&right.uid))
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn compare_hp_percentage(
    left_current: i32,
    left_max: i32,
    right_current: i32,
    right_max: i32,
) -> std::cmp::Ordering {
    (i64::from(left_current) * i64::from(right_max.max(1)))
        .cmp(&(i64::from(right_current) * i64::from(left_max.max(1))))
}

fn highest_attack(entities: &[TargetEntity], managers: Option<&BattleManagers>) -> Vec<i64> {
    entities
        .iter()
        .max_by_key(|entity| {
            let attack = managers
                .map(|managers| {
                    managers
                        .origin_attribute(entity.uid, crate::engine::entity::attr::AttrId::Attack)
                })
                .unwrap_or(entity.attack);
            (
                attack,
                std::cmp::Reverse(entity.position),
                std::cmp::Reverse(entity.uid),
            )
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn enemy_with_most_shell(
    enemies: &[TargetEntity],
    source_uid: i64,
    managers: Option<&BattleManagers>,
    context: TargetContext,
) -> Vec<i64> {
    let Some(managers) = managers else {
        return Vec::new();
    };
    let deployed_buff_id = (context.shell_deployed_buff_id > 0)
        .then_some(context.shell_deployed_buff_id)
        .or_else(|| {
            crate::engine::skill::buff_act::shell::caster_shell_spec(managers, source_uid)
                .map(|spec| spec.deployed_buff_id)
        });
    let Some(deployed_buff_id) = deployed_buff_id else {
        return Vec::new();
    };

    enemies
        .iter()
        .filter(|enemy| managers.hp.current(enemy.uid) > 0)
        .map(|enemy| {
            let amount = managers.buff.buff_id_amount(enemy.uid, deployed_buff_id);
            (enemy, amount)
        })
        .min_by_key(|(enemy, amount)| (-*amount, enemy.position, enemy.uid))
        .map(|(enemy, _)| vec![enemy.uid])
        .unwrap_or_default()
}

fn lowest_ex_point(entities: &[TargetEntity]) -> Vec<i64> {
    entities
        .iter()
        .filter(|entity| entity.current_hp > 0)
        .min_by_key(|entity| (entity.ex_point, entity.position, entity.uid))
        .map(|entity| entity.uid)
        .into_iter()
        .collect()
}

fn highest_hp(source_uid: i64, pool: &TargetPool, managers: Option<&BattleManagers>) -> Vec<i64> {
    pool.field_enemies(source_uid)
        .iter()
        .min_by(|left, right| {
            let left_current = managers
                .map(|managers| managers.hp.current(left.uid))
                .unwrap_or(left.current_hp);
            let left_max = managers
                .map(|managers| managers.hp.max(left.uid))
                .unwrap_or(left.max_hp);
            let right_current = managers
                .map(|managers| managers.hp.current(right.uid))
                .unwrap_or(right.current_hp);
            let right_max = managers
                .map(|managers| managers.hp.max(right.uid))
                .unwrap_or(right.max_hp);
            compare_hp_percentage(right_current, right_max, left_current, left_max)
                .then_with(|| left.position.cmp(&right.position))
                .then_with(|| left.uid.cmp(&right.uid))
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn enemy_with_most_queued_attacks(
    entities: &[TargetEntity],
    managers: Option<&BattleManagers>,
) -> Vec<i64> {
    entities
        .iter()
        .min_by_key(|entity| {
            let count = managers
                .into_iter()
                .flat_map(|managers| managers.card.ai_queue())
                .filter(|card| {
                    card.uid == Some(entity.uid)
                        && card.skill_id.is_some_and(
                            crate::engine::skill::effect::catalog::configured_is_attack,
                        )
                })
                .count();
            (std::cmp::Reverse(count), entity.position, entity.uid)
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn single_and_random_enemy(entities: &[TargetEntity], context: TargetContext) -> Vec<i64> {
    let Some(selected) = select_runtime_or_first_enemy(entities, context) else {
        return Vec::new();
    };
    let mut output = vec![selected.uid];
    if let Some(next) = entities
        .iter()
        .skip_while(|entity| entity.uid != selected.uid)
        .skip(1)
        .find(|entity| entity.uid != selected.uid)
    {
        output.push(next.uid);
    }
    output
}

fn random_enemy(entities: &[TargetEntity], context: TargetContext) -> Vec<i64> {
    select_runtime_or_first_enemy(entities, context)
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn random_enemy_by_rng(
    entities: &[TargetEntity],
    context: TargetContext,
    determinism: &mut RoundDeterminism,
) -> Vec<i64> {
    if let Some(target) = entities
        .iter()
        .find(|entity| entity.uid == context.runtime_target_uid)
    {
        return vec![target.uid];
    }
    determinism
        .lua_random_index(entities.len())
        .map(|index| vec![entities[index].uid])
        .unwrap_or_default()
}

fn secondary_targets(entities: &[TargetEntity], context: TargetContext) -> Vec<i64> {
    entities
        .iter()
        .filter(|entity| entity.uid != context.runtime_target_uid)
        .map(|entity| entity.uid)
        .collect()
}

fn select_runtime_or_first_enemy(
    entities: &[TargetEntity],
    context: TargetContext,
) -> Option<&TargetEntity> {
    entities
        .iter()
        .find(|entity| entity.uid == context.runtime_target_uid)
        .or_else(|| entities.first())
}

fn enemy_with_source_model_label(
    entities: &[TargetEntity],
    source: Option<&TargetEntity>,
) -> Vec<i64> {
    let Some(label) = source
        .map(|entity| entity.model_id)
        .filter(|label| *label != 0)
    else {
        return Vec::new();
    };
    entities
        .iter()
        .find(|entity| entity.has_monster_label(label))
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn priority_enemy_with_buff_type(pool: &TargetPool, source_uid: i64, type_id: i32) -> Vec<i64> {
    let living = || {
        pool.enemies(source_uid, true)
            .iter()
            .filter(|entity| entity.current_hp > 0)
    };
    living()
        .find(|entity| entity.has_buff_type(type_id))
        .or_else(|| living().find(|entity| pool.is_boss_model(entity.model_id)))
        .or_else(|| living().min_by_key(|entity| entity.current_hp))
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn enemy_with_buff_act_kind(
    entities: &[TargetEntity],
    kind: crate::engine::skill::buff_act::registry::BuffActKind,
    context: TargetContext,
) -> Vec<i64> {
    let matches: Vec<_> = entities
        .iter()
        .filter(|entity| entity.has_buff_act_kind(kind))
        .collect();

    if matches.is_empty() {
        return Vec::new();
    }

    matches
        .iter()
        .copied()
        .find(|entity| entity.uid == context.runtime_target_uid)
        .or_else(|| matches.first().copied())
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn entities_with_monster_label(entities: &[TargetEntity], label: i32) -> Vec<i64> {
    entities
        .iter()
        .filter(|entity| entity.has_monster_label(label))
        .map(|entity| entity.uid)
        .collect()
}

fn priority_enemy_with_monster_label(
    entities: &[TargetEntity],
    label: i32,
    context: TargetContext,
) -> Vec<i64> {
    entities
        .iter()
        .find(|entity| {
            entity.has_monster_label(label)
                && (context.runtime_target_uid == 0 || entity.uid == context.runtime_target_uid)
        })
        .or_else(|| {
            entities
                .iter()
                .find(|entity| entity.has_monster_label(label))
        })
        .or_else(|| {
            entities
                .iter()
                .find(|entity| entity.uid == context.runtime_target_uid)
        })
        .or_else(|| entities.first())
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
