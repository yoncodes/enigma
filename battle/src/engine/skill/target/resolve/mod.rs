use crate::engine::{
    fight::{rules::BattleRuleSide, versions::FightVersion},
    manager::{BattleManagers, buff::BuffStatus, emitter},
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillRequest,
        target::{
            BehaviorTargetOrder, TargetContext, TargetEntity, TargetPool,
            request::{ALL_ENEMIES_TARGET_CODE, TargetRequest},
        },
    },
};

mod battle_tag;
mod burn_priority;
mod highest_moxie;
mod lowest_moxie;
mod mass_enemies;
mod self_anchor;

pub struct TargetResolver;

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

    pub(crate) fn is_assist_boss(request: &TargetRequest) -> bool {
        target_rule(request.code) == Some(TargetRule::AssistBoss) && request.raw.is_empty()
    }

    pub(crate) fn is_highest_moxie(request: &TargetRequest) -> bool {
        target_rule(request.code) == Some(TargetRule::HighestExPointAlly)
            && highest_moxie::supports(&request.raw)
    }

    pub(crate) fn tied_highest_moxie(
        request: &TargetRequest,
        source_uid: i64,
        current_uid: i64,
        observed_uid: i64,
        pool: &TargetPool,
        managers: &BattleManagers,
    ) -> bool {
        let allies = pool.main_allies(source_uid);
        current_uid != observed_uid
            && [current_uid, observed_uid].into_iter().all(|uid| {
                highest_moxie::best(&request.raw, allies, Some(managers), Some(uid)) == Some(uid)
            })
    }

    pub fn resolve(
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

    pub(crate) fn resolve_behavior_target(
        request: &TargetRequest,
        actor: SkillRequest,
        pool: &TargetPool,
        determinism: &mut RoundDeterminism,
        managers: &BattleManagers,
        context: TargetContext,
    ) -> Vec<i64> {
        let use_action_rule = request.code == ALL_ENEMIES_TARGET_CODE && request.raw.is_empty();
        Self::resolve_request(
            request,
            actor,
            pool,
            determinism,
            Some(managers),
            context,
            use_action_rule,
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
        let rule = match target_rule(request.code) {
            // A delegated ultimate whose card selected no enemy: the server draws one at random.
            Some(TargetRule::SelectedTarget)
                if action
                    && context.active_skill_mode
                        == crate::engine::skill::action::SkillExecutionMode::DirectBig
                    && context.active_skill_is_attack
                    && context.active_skill_id == skill_id
                    && context.active_skill_source_uid == source_uid
                    && !pool
                        .field_enemies(source_uid)
                        .iter()
                        .any(|entity| entity.uid == context.runtime_target_uid) =>
            {
                Some(TargetRule::RandomEnemyByRng)
            }
            // An unselected queued active attack card has no chosen target: draw an enemy at random.
            Some(TargetRule::SelectedTarget)
                if action
                    && context.active_skill_mode
                        == crate::engine::skill::action::SkillExecutionMode::Active
                    && context.active_card_index > 0
                    && context.runtime_target_uid == 0
                    && context.active_skill_is_attack
                    && context.active_skill_id == skill_id
                    && context.active_skill_source_uid == source_uid =>
            {
                Some(TargetRule::RandomEnemyByRng)
            }
            rule => rule,
        };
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
                TargetRule::RandomAllyByRng => living_field_allies(pool, source_uid),
                _ => pool.field_enemies(source_uid),
            };
            let mut targets = targets;
            if matches!(
                rule,
                TargetRule::RandomAllyByRng | TargetRule::RandomEnemyByRng
            ) {
                targets.truncate(1);
            }
            if !targets.is_empty()
                && targets
                    .iter()
                    .all(|uid| candidates.iter().any(|candidate| candidate.uid == *uid))
            {
                return targets;
            }
            if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Target) {
                eprintln!(
                    "invalid captured target: code={} skill={} source={} captured={targets:?}",
                    request.code, skill_id, source_uid,
                );
            }
        }

        let mut targets = match rule {
            TargetRule::Logic => {
                logic_target(source_uid, skill_id, pool, determinism, managers, context)
            }
            TargetRule::Fixed(uid) => vec![uid],
            TargetRule::Emitter => managers
                .filter(|managers| managers.emitter.is_enabled())
                .map(|_| vec![emitter::UID])
                .unwrap_or_default(),
            TargetRule::EventSource => event_source(context)
                .into_iter()
                .filter(|uid| !pool.is_assist_boss(*uid))
                .collect(),
            TargetRule::Source => vec![source_uid],
            TargetRule::AllActiveEntities => {
                pool.active_entities().map(|entity| entity.uid).collect()
            }
            TargetRule::AlliedSide => pool
                .team_type(source_uid)
                .and_then(BattleRuleSide::from_id)
                .map_or_else(Vec::new, |side| side.owner_uids().to_vec()),
            TargetRule::Allies => {
                if crate::engine::fight::rules::is_side_uid(source_uid) {
                    vec![source_uid]
                } else {
                    uids(pool.allies(source_uid))
                }
            }
            TargetRule::AlliesPreservingSelection => {
                if crate::engine::fight::rules::is_side_uid(source_uid) {
                    vec![source_uid]
                } else {
                    pool.allies(source_uid)
                        .iter()
                        .filter(|entity| {
                            !pool.is_special(entity.uid) && !pool.is_reserve(entity.uid)
                        })
                        .map(|entity| entity.uid)
                        .collect()
                }
            }
            TargetRule::AssistBoss => {
                pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID)
            }
            TargetRule::BossAllies => pool.boss_allies(source_uid),
            TargetRule::MainAllies => uids(pool.main_allies(source_uid)),
            TargetRule::OtherAllies => other_allies(pool, source_uid, context),
            TargetRule::BoundAlly => managers
                .and_then(|managers| managers.contract.bound_uid(source_uid))
                .into_iter()
                .collect(),
            TargetRule::RandomAllyByRng => {
                random_ally_by_rng(&living_field_allies(pool, source_uid), determinism)
            }
            TargetRule::LowestHpPercentageAlly { include_source } => {
                let mut allies = pool.field_allies(source_uid);
                if !include_source
                    && managers.is_some_and(|m| m.fight_version() == FightVersion::V7)
                {
                    allies.retain(|ally| ally.uid != source_uid);
                }
                lowest_hp_percentage(&allies)
            }
            TargetRule::HighestAttackAlly => {
                let mut allies = pool.field_allies(source_uid);
                if managers.is_some_and(|m| m.fight_version() == FightVersion::V7) {
                    allies.retain(|ally| ally.uid != source_uid);
                }
                highest_attack(&allies, managers)
            }
            TargetRule::LowestExPointAlly => lowest_moxie::select(
                &request.raw,
                &pool.field_allies(source_uid),
                source_uid,
                managers,
            ),
            TargetRule::HighestExPointAlly if !action && !request.raw.is_empty() => Vec::new(),
            TargetRule::HighestExPointAlly => highest_moxie::select(
                &request.raw,
                pool.main_allies(source_uid),
                source_uid,
                managers,
                action.then_some(context.runtime_target_uid),
            ),
            TargetRule::AllyPosition(position) => at_position(pool.allies(source_uid), position),
            TargetRule::LivingAllyOrdinal(ordinal) => {
                living_ally_ordinal(pool.main_allies(source_uid), ordinal)
            }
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
            TargetRule::AlliesWithBattleTag => request.raw.first().map_or_else(Vec::new, |&tag| {
                battle_tag::allies(pool, source_uid, tag, managers)
            }),
            TargetRule::AlliesWithMonsterLabel(label) => {
                entities_with_monster_label(&pool.field_allies(source_uid), label)
            }
            TargetRule::AlliesWithCareer(career) => pool
                .allies(source_uid)
                .iter()
                .filter(|entity| entity.has_career(career))
                .map(|entity| entity.uid)
                .collect(),
            TargetRule::AttackTargets | TargetRule::Runtime => runtime_target(context),
            TargetRule::SelectedTarget
                if !context.active_skill_is_attack
                    && managers.is_some_and(|managers| {
                        managers.catalog().skill_target_limit(skill_id) == 2
                    }) =>
            {
                selected_ally_target(pool, source_uid, context)
            }
            TargetRule::SelectedTarget => selected_target(pool, source_uid, context),
            TargetRule::SynchronizationTarget => runtime_target(context),
            TargetRule::SingleOrRandomEnemy => {
                single_and_random_enemy(&pool.field_enemies(source_uid), context)
            }
            TargetRule::RandomEnemyByRng => {
                random_enemy_by_rng(&pool.field_enemies(source_uid), determinism)
            }
            TargetRule::EnemiesIncludingSpecial
                if action && managers.is_some_and(|m| m.fight_version() == FightVersion::V7) =>
            {
                mass_enemies::targets(pool, source_uid)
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
            TargetRule::LeftmostEnemy => pool
                .field_enemies(source_uid)
                .into_iter()
                .min_by_key(|enemy| enemy.position)
                .map(|enemy| enemy.uid)
                .into_iter()
                .collect(),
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
            TargetRule::EnemyWithBuffAct => {
                let enemies = pool
                    .field_enemies(source_uid)
                    .into_iter()
                    .filter(|enemy| managers.is_none_or(|state| state.hp.current(enemy.uid) > 0))
                    .collect::<Vec<_>>();
                let tagged = enemy_with_buff_act_kind(
                    &enemies,
                    crate::engine::skill::buff_act::registry::BuffActKind::TargetingTag,
                    context,
                );
                if !tagged.is_empty()
                    || !action
                    || context.active_skill_mode
                        != crate::engine::skill::action::SkillExecutionMode::Active
                    || !context.active_skill_is_attack
                    || context.active_skill_id != skill_id
                    || context.active_skill_source_uid != source_uid
                {
                    tagged
                } else if enemies
                    .iter()
                    .any(|enemy| enemy.uid == context.runtime_target_uid)
                {
                    random_enemy(&enemies, context)
                } else if let Some(uid) = determinism
                    .take_skill_targets(skill_id, source_uid, request.code)
                    .and_then(|targets| targets.into_iter().next())
                    .filter(|uid| enemies.iter().any(|enemy| enemy.uid == *uid))
                {
                    vec![uid]
                } else {
                    random_enemy_by_rng(&enemies, determinism)
                }
            }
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
        if rule == TargetRule::EnemiesIncludingSpecial {
            let is_attack = (context.active_skill_is_attack || context.causing_skill_is_attack)
                && (context.causing_skill_target_uid != 0
                    || managers
                        .is_none_or(|managers| managers.catalog().skill_is_attack(skill_id)));
            if !is_attack
                && context.card_selected_target_uid != 0
                && let Some(managers) = managers
            {
                let order = managers
                    .entity
                    .registration_ordered_uids()
                    .enumerate()
                    .map(|(index, uid)| (uid, index))
                    .collect::<std::collections::HashMap<_, _>>();
                targets.sort_by_key(|uid| order.get(uid).copied().unwrap_or(usize::MAX));
            }
            let priority_uid = if is_attack {
                Some(if context.causing_skill_target_uid != 0 {
                    context.causing_skill_target_uid
                } else {
                    context.runtime_target_uid
                })
            } else {
                (context.card_selected_target_uid != 0
                    && pool
                        .enemies(source_uid, true)
                        .iter()
                        .any(|enemy| enemy.uid == context.card_selected_target_uid))
                .then_some(context.card_selected_target_uid)
            };
            if let Some(priority_uid) = priority_uid
                && let Some(index) = targets.iter().position(|uid| *uid == priority_uid)
            {
                let primary = targets.remove(index);
                targets.insert(0, primary);
            }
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

#[cfg(test)]
mod tests;

mod pickers;
mod rule;
mod taunt;

use pickers::adjacent_allies;
use pickers::adjacent_ally;
use pickers::allies_before_or_after;
use pickers::allies_by_status;
use pickers::enemy_with_buff_act_kind;
use pickers::enemy_with_most_queued_attacks;
use pickers::enemy_with_most_shell;
use pickers::enemy_with_source_model_label;
use pickers::entities_with_monster_label;
use pickers::event_source;
use pickers::highest_attack;
use pickers::highest_hp;
use pickers::logic_target;
use pickers::lowest_hp_percentage;
use pickers::other_allies;
use pickers::priority_enemy_with_buff_type;
use pickers::priority_enemy_with_monster_label;
use pickers::random_ally_by_rng;
use pickers::random_enemy;
use pickers::random_enemy_by_rng;
use pickers::runtime_target;
use pickers::secondary_targets;
use pickers::selected_ally_target;
use pickers::selected_target;
use pickers::single_and_random_enemy;
use pickers::uids;
fn living_field_allies(pool: &TargetPool, source_uid: i64) -> Vec<TargetEntity> {
    pool.field_allies(source_uid)
        .into_iter()
        .filter(|entity| entity.current_hp > 0)
        .collect()
}

use pickers::{at_position, living_ally_ordinal};
use rule::TargetRule;
pub(crate) use rule::compile_logic_target;
pub(crate) use rule::is_fixed_ally;
pub use rule::is_mapped_target_code;
pub use rule::is_supported_target;
pub(crate) use rule::prefers_random_ai_target;
use rule::target_rule;
pub(crate) use rule::{is_burn_priority_enemy, is_random_ally_by_rng, is_random_enemy_by_rng};
pub use rule::{targets_enemy, uses_explicit_target};
pub(crate) use rule::{
    targets_event_source, uses_active_attack_targets, uses_ally_aim_roll, uses_rng,
};
pub(crate) use taunt::confused_target;
pub(crate) use taunt::preserves_selected_frame_target;
use taunt::prioritize_provoked_target;
pub(crate) use taunt::provoke_target;
use taunt::redirect_mock_taunted_single_target;
use taunt::redirect_taunted_single_target;
pub(crate) use taunt::taunt_target;
