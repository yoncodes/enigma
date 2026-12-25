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

#[cfg(test)]
pub fn generate_ai_deck<R: Rng + ?Sized>(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
    rng: &mut R,
) -> Vec<CardInfo> {
    generate_ai_deck_with_enemy_floor(fight, ex_point, eureka, extra_actions, 0, rng)
}

pub(crate) fn generate_ai_deck_with_enemy_floor<R: Rng + ?Sized>(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
    enemy_count_floor: usize,
    rng: &mut R,
) -> Vec<CardInfo> {
    let target_count = generated_ai_action_count_with_enemy_floor(
        fight,
        ex_point,
        eureka,
        extra_actions,
        enemy_count_floor,
    );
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

#[cfg(test)]
pub(crate) fn generated_ai_action_count(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
) -> usize {
    generated_ai_action_count_with_enemy_floor(fight, ex_point, eureka, extra_actions, 0)
}

pub(crate) fn generated_ai_action_count_with_enemy_floor(
    fight: &Fight,
    ex_point: &ExPointManager,
    eureka: &EurekaManager,
    extra_actions: i32,
    enemy_count_floor: usize,
) -> usize {
    if active_player_uids(fight).is_empty() {
        return 0;
    }
    let enemies = active_enemy_entities(fight);
    if enemies.is_empty() {
        return 0;
    }
    let enemy_count = enemies.len().max(enemy_count_floor);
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

pub(crate) fn living_enemy_normal_cards(
    fight: &Fight,
    hp: &crate::engine::manager::hp::HpManager,
) -> Vec<CardInfo> {
    let mut cards = Vec::new();
    for entity in fight
        .defender
        .iter()
        .flat_map(|team| &team.entitys)
        .filter(|entity| entity.uid.is_some_and(|uid| hp.current(uid) > 0))
    {
        for skill_id in normal_skills(entity) {
            if let Some(card) = card_for(entity, Some(skill_id)) {
                cards.push(card);
            }
        }
    }
    cards
}

pub(crate) fn deal_opening_ai_hand(
    fight: &Fight,
    managers: &BattleManagers,
    required_queue: &[CardInfo],
    determinism: &mut RoundDeterminism,
) -> Vec<CardInfo> {
    let candidates = living_enemy_normal_cards(fight, &managers.hp);
    if candidates.is_empty() {
        return Vec::new();
    }
    let target_size = super::DEFENDER_HAND_SIZE;
    let rank_up = managers.card.rank_up_map();
    if let Some(seeded) = determinism.take_opening_ai_hand()
        && let Some(validated) =
            validate_seeded_ai_hand(&seeded, &candidates, required_queue, target_size, rank_up)
    {
        return validated;
    }
    let mut hand = Vec::with_capacity(target_size);
    for card in required_queue {
        let Some(candidate) = candidates
            .iter()
            .find(|candidate| candidate.uid == card.uid && candidate.skill_id == card.skill_id)
        else {
            continue;
        };
        if hand.last().is_some_and(|prev: &CardInfo| {
            prev.uid == candidate.uid
                && prev.skill_id == candidate.skill_id
                && can_merge(candidate, rank_up)
        }) && let Some(separator) = candidates
            .iter()
            .find(|other| other.uid != candidate.uid || other.skill_id != candidate.skill_id)
            && hand.len() + 1 < target_size
        {
            hand.push(separator.clone());
        }
        if hand.len() < target_size {
            hand.push(candidate.clone());
        }
    }
    while hand.len() < target_size {
        let non_merging: Vec<CardInfo> = candidates
            .iter()
            .filter(|candidate| {
                !hand.last().is_some_and(|prev| {
                    prev.uid == candidate.uid
                        && prev.skill_id == candidate.skill_id
                        && can_merge(candidate, rank_up)
                })
            })
            .cloned()
            .collect();
        let draw_pool = if non_merging.is_empty() {
            &candidates
        } else {
            &non_merging
        };
        let Some(card) = determinism.draw_random_ai_card(draw_pool) else {
            break;
        };
        hand.push(card);
    }
    hand
}

fn validate_seeded_ai_hand(
    seeded: &[CardInfo],
    candidates: &[CardInfo],
    required_queue: &[CardInfo],
    target_size: usize,
    rank_up: &std::collections::HashMap<(i64, i32), i32>,
) -> Option<Vec<CardInfo>> {
    if seeded.len() != target_size {
        return None;
    }
    let validated = seeded
        .iter()
        .map(|card| {
            candidates
                .iter()
                .find(|candidate| candidate.uid == card.uid && candidate.skill_id == card.skill_id)
                .cloned()
        })
        .collect::<Option<Vec<_>>>()?;
    let mut deck = super::CardDeck::new(validated.clone());
    deck.compose_adjacent(rank_up);
    let mut remaining = deck.hand().to_vec();
    for required in required_queue {
        let is_normal = candidates.iter().any(|candidate| {
            candidate.uid == required.uid && candidate.skill_id == required.skill_id
        }) || rank_up.iter().any(|(&(uid, _), &upgraded)| {
            Some(uid) == required.uid && Some(upgraded) == required.skill_id
        });
        if !is_normal {
            continue;
        }
        let pos = remaining
            .iter()
            .position(|card| card.uid == required.uid && card.skill_id == required.skill_id)?;
        remaining.remove(pos);
    }
    Some(validated)
}

fn can_merge(card: &CardInfo, rank_up: &std::collections::HashMap<(i64, i32), i32>) -> bool {
    card.uid
        .zip(card.skill_id)
        .is_some_and(|key| rank_up.contains_key(&key))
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
