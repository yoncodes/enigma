use rand::Rng;
use sonettobuf::{CardInfo, Fight};

use crate::engine::{
    manager::{
        BattleManagers,
        eureka::{EurekaManager, PowerType},
        ex_point::{ExPointKind, ExPointManager},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool, TargetResolver},
    },
};

use super::pool::{active_enemy_entities, active_player_uids, card_for};

pub fn generate_ai_deck<R: Rng + ?Sized>(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
    rng: &mut R,
) -> Vec<CardInfo> {
    let target_count = generated_ai_action_count(fight, ex_point, eureka, extra_actions);
    if target_count == 0 {
        return Vec::new();
    }
    let enemies = active_enemy_entities(fight);
    let target_uids = active_player_uids(fight);
    let mut cards = Vec::with_capacity(target_count);
    let mut has_ult = vec![false; enemies.len()];
    let mut queued_count = vec![0_usize; enemies.len()];
    let mut used_normals = vec![Vec::<i32>::new(); enemies.len()];

    // Phase 1: Queue at most one ready Ultimate per enemy, ordered before normal actions.
    for (idx, entity) in enemies.iter().enumerate() {
        if cards.len() == target_count {
            break;
        }
        let Some(ult) = ready_ultimate(entity, ex_point, eureka) else {
            continue;
        };
        if let Some(mut card) = card_for(entity, Some(ult)) {
            card.target_uid = random_player_target(&target_uids, rng);
            cards.push(card);
            has_ult[idx] = true;
            queued_count[idx] += 1;
        }
    }

    // Phase 2: Fill remaining slots with normal skills (drawing without replacement per enemy).
    for (idx, entity) in enemies.iter().enumerate() {
        if cards.len() == target_count {
            break;
        }
        if has_ult[idx] {
            continue;
        }
        if let Some(skill_id) = pick_normal_skill(entity, &mut used_normals[idx], rng)
            && let Some(mut card) = card_for(entity, Some(skill_id))
        {
            card.target_uid = random_player_target(&target_uids, rng);
            cards.push(card);
            queued_count[idx] += 1;
        }
    }

    while cards.len() < target_count {
        let normal_indices = (0..enemies.len())
            .filter(|&idx| !normal_skills(enemies[idx]).is_empty())
            .collect::<Vec<_>>();
        let Some(min_queued) = normal_indices.iter().map(|&idx| queued_count[idx]).min() else {
            break;
        };
        let tied = normal_indices
            .into_iter()
            .filter(|&idx| queued_count[idx] == min_queued)
            .collect::<Vec<_>>();
        let chosen_idx = tied[rng.random_range(0..tied.len())];
        let Some(skill_id) =
            pick_normal_skill(enemies[chosen_idx], &mut used_normals[chosen_idx], rng)
        else {
            break;
        };
        if let Some(mut card) = card_for(enemies[chosen_idx], Some(skill_id)) {
            card.target_uid = random_player_target(&target_uids, rng);
            cards.push(card);
            queued_count[chosen_idx] += 1;
        }
    }

    cards
}

pub(crate) fn generated_ai_action_count(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
) -> usize {
    if active_player_uids(fight).is_empty() {
        return 0;
    }
    let enemies = active_enemy_entities(fight);
    let enemy_count = enemies.len();
    let ready_ult_count = enemies
        .iter()
        .filter(|entity| ready_ultimate(entity, ex_point, eureka).is_some())
        .count();
    let normal_capable_count = enemies
        .iter()
        .filter(|entity| !normal_skills(entity).is_empty())
        .count();
    let base = action_count(
        enemy_count,
        ready_ult_count + normal_capable_count,
        extra_actions,
    );
    if normal_capable_count == 0 {
        base.min(ready_ult_count)
    } else {
        base
    }
}

#[cfg(test)]
pub(crate) fn resolve_configured_targets(
    fight: &Fight,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
    cards: &mut [CardInfo],
) -> Result<(), String> {
    let pool = TargetPool::from_fight_with_catalog(managers.catalog(), fight);
    resolve_targets_inner(
        &pool,
        managers,
        catalog,
        determinism,
        TargetContext {
            battle_id: fight.battle_id.unwrap_or_default(),
            current_round: fight.cur_round.unwrap_or_default(),
            ..Default::default()
        },
        cards,
        None::<&mut rand::rngs::StdRng>,
    )
}

pub(crate) fn resolve_configured_targets_with_rng<R: Rng + ?Sized>(
    fight: &Fight,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
    cards: &mut [CardInfo],
    rng: &mut R,
) -> Result<(), String> {
    let pool = TargetPool::from_fight_with_catalog(managers.catalog(), fight);
    resolve_targets_inner(
        &pool,
        managers,
        catalog,
        determinism,
        TargetContext {
            battle_id: fight.battle_id.unwrap_or_default(),
            current_round: fight.cur_round.unwrap_or_default(),
            ..Default::default()
        },
        cards,
        Some(rng),
    )
}

pub(crate) fn resolve_targets(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
    context: TargetContext,
    cards: &mut [CardInfo],
) -> Result<(), String> {
    resolve_targets_inner(
        pool,
        managers,
        catalog,
        determinism,
        context,
        cards,
        None::<&mut rand::rngs::StdRng>,
    )
}

fn resolve_targets_inner<R: Rng + ?Sized>(
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
    context: TargetContext,
    cards: &mut [CardInfo],
    mut rng: Option<&mut R>,
) -> Result<(), String> {
    for card in cards {
        let source_uid = card
            .uid
            .filter(|uid| *uid != 0)
            .ok_or_else(|| "generated AI card has no owner".to_owned())?;
        let runtime_pool = pool.runtime_view_including(managers, Some(source_uid));
        let skill_id = card
            .skill_id
            .filter(|skill_id| *skill_id > 0)
            .ok_or_else(|| "generated AI card has no skill".to_owned())?;
        if catalog.get(skill_id).is_none() {
            return Err(format!(
                "generated AI skill {skill_id} is missing from the effect catalog"
            ));
        }
        let request = catalog.logic_request(skill_id);
        if request.code == 0 {
            return Err(format!(
                "generated AI skill {skill_id} has no configured target"
            ));
        }
        let code = request.code;
        let attack = catalog.is_attack(skill_id);
        let candidates = TargetResolver::resolve_primary_candidates(
            request,
            skill_id,
            source_uid,
            &runtime_pool,
            determinism,
            Some(managers),
            TargetContext {
                runtime_target_uid: card.target_uid.unwrap_or_default(),
                active_skill_id: skill_id,
                active_skill_source_uid: source_uid,
                active_skill_is_attack: attack,
                active_skill_rank: managers.catalog().skill_rank(skill_id),
                active_skill_type: managers.catalog().damage_target_count_kind(code),
                active_skill_effect_tag: catalog.effect_tag(skill_id),
                damage_target_count_kind: managers.catalog().damage_target_count_kind(code),
                ..context
            },
        );
        let target_uid = if crate::engine::skill::target::prefers_random_ai_target(code) {
            card.target_uid
                .filter(|target_uid| candidates.contains(target_uid))
                .or_else(|| {
                    if let Some(rng) = rng.as_deref_mut() {
                        (!candidates.is_empty())
                            .then(|| candidates[rng.random_range(0..candidates.len())])
                    } else {
                        candidates.first().copied()
                    }
                })
        } else {
            candidates.first().copied()
        }
        .ok_or_else(|| {
            format!("generated AI skill {skill_id} has no configured target for owner {source_uid}")
        })?;
        card.target_uid = Some(target_uid);
    }
    Ok(())
}

fn random_player_target<R: Rng + ?Sized>(target_uids: &[i64], rng: &mut R) -> Option<i64> {
    target_uids
        .get(rng.random_range(0..target_uids.len()))
        .copied()
}

fn normal_skills(entity: &sonettobuf::FightEntityInfo) -> Vec<i32> {
    let mut skills = Vec::new();
    for skill_id in [entity.skill_group1.first(), entity.skill_group2.first()]
        .into_iter()
        .flatten()
        .copied()
        .filter(|id| *id > 0)
    {
        if !skills.contains(&skill_id) {
            skills.push(skill_id);
        }
    }
    skills
}

fn pick_normal_skill<R: Rng + ?Sized>(
    entity: &sonettobuf::FightEntityInfo,
    used: &mut Vec<i32>,
    rng: &mut R,
) -> Option<i32> {
    let skills = normal_skills(entity);
    if skills.is_empty() {
        return None;
    }
    let unused = skills
        .iter()
        .copied()
        .filter(|skill_id| !used.contains(skill_id))
        .collect::<Vec<_>>();
    let chosen = if unused.is_empty() {
        used.clear();
        skills[rng.random_range(0..skills.len())]
    } else {
        unused[rng.random_range(0..unused.len())]
    };
    used.push(chosen);
    Some(chosen)
}

fn action_count(enemy_count: usize, candidate_count: usize, extra_actions: i32) -> usize {
    if candidate_count == 0 {
        return 0;
    }
    i32::try_from(enemy_count)
        .unwrap_or(i32::MAX)
        .saturating_add(extra_actions)
        .max(0) as usize
}

fn ready_ultimate(
    entity: &sonettobuf::FightEntityInfo,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
) -> Option<i32> {
    let ultimate = entity.ex_skill.filter(|skill_id| *skill_id > 0)?;
    let uid = entity.uid.unwrap_or_default();
    let boss_power = eureka.get(uid, PowerType::ZongMaoBossEnergy.id());
    if boss_power.max > 0 {
        return boss_power.is_full().then_some(ultimate);
    }

    let base_max = ex_point
        .base_maximum(uid)
        .unwrap_or_else(|| ExPointKind::Common.default_max());
    if base_max > 0 {
        let required = base_max
            .saturating_add(entity.ex_skill_point_change.unwrap_or_default())
            .max(0);
        if ex_point.get(uid) >= required {
            return Some(ultimate);
        }
    }

    None
}
