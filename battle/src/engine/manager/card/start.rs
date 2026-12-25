use crate::engine::fight::versions::FightVersion;
use rand::{SeedableRng, rngs::StdRng};
use sonettobuf::{CardInfo, Fight};

use crate::engine::manager::card::{
    ai::{
        generate_ai_deck_with_enemy_floor, generated_ai_action_count_with_enemy_floor,
        resolve_configured_targets_with_rng,
    },
    draw::{draw_guaranteed_by_uid, same_card},
    pool::{
        active_enemy_entities, active_player_uids, card_for, normal_player_candidate_pool_with,
    },
};

const CARDS_PER_HERO: i32 = 16;
pub(super) const MAX_NORMAL_HAND_SIZE: usize = 8;

pub fn deck_size(fight: &Fight) -> i32 {
    let normal_uids =
        crate::engine::manager::card::pool::normal_player_candidate_pool_with(fight, |_| false)
            .into_iter()
            .filter_map(|card| card.uid)
            .collect::<std::collections::HashSet<_>>();
    i32::try_from(normal_uids.len())
        .unwrap_or(i32::MAX)
        .saturating_mul(CARDS_PER_HERO)
}

pub fn hand_size(fight: &Fight, fight_version: FightVersion) -> usize {
    hand_size_from_count(active_player_uids(fight).len(), fight_version)
}

pub fn hand_size_from_count(characters: usize, fight_version: FightVersion) -> usize {
    match characters {
        0 => 0,
        characters if fight_version == FightVersion::V7 => {
            (characters * 2 + 1).clamp(4, MAX_NORMAL_HAND_SIZE)
        }
        characters => (characters * 2 + 1).min(MAX_NORMAL_HAND_SIZE),
    }
}

pub(crate) fn generated_deal_basics(fight: &Fight, fight_version: FightVersion) -> Vec<CardInfo> {
    if fight_version != FightVersion::V7 {
        return Vec::new();
    }
    normal_player_candidate_pool_with(fight, |_| false)
}

#[cfg(test)]
pub fn configured_opening_deal(
    game_data: &config::GameDB,
    fight: &Fight,
) -> Result<Option<Vec<CardInfo>>, String> {
    opening_deal_from(
        fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
        |episode_id| crate::catalog::configured_teaching_cards(game_data, episode_id),
    )
}

pub(crate) fn opening_deal(
    catalog: crate::catalog::BattleCatalog,
    fight: &Fight,
    fight_version: FightVersion,
) -> Result<Option<Vec<CardInfo>>, String> {
    opening_deal_from(fight, fight_version, |episode_id| {
        catalog.teaching_cards(episode_id)
    })
}

fn opening_deal_from(
    fight: &Fight,
    fight_version: FightVersion,
    configured: impl FnOnce(i32) -> Option<crate::catalog::ConfiguredTeachingCards>,
) -> Result<Option<Vec<CardInfo>>, String> {
    let Some(config) = teaching_card_config(fight, fight_version, configured) else {
        return Ok(None);
    };
    let cards = resolve_configured_cards(fight, &config.opening_cards)?;
    if cards.is_empty() {
        return Err("teaching-card opening deal is empty".into());
    }
    Ok(Some(cards))
}

#[cfg(test)]
pub fn configured_refill_draws(
    game_data: &config::GameDB,
    fight: &Fight,
) -> Result<Vec<CardInfo>, String> {
    refill_draws_from(
        fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
        |episode_id| crate::catalog::configured_teaching_cards(game_data, episode_id),
    )
}

pub(crate) fn refill_draws(
    catalog: crate::catalog::BattleCatalog,
    fight: &Fight,
    fight_version: FightVersion,
) -> Result<Vec<CardInfo>, String> {
    refill_draws_from(fight, fight_version, |episode_id| {
        catalog.teaching_cards(episode_id)
    })
}

fn refill_draws_from(
    fight: &Fight,
    fight_version: FightVersion,
    configured: impl FnOnce(i32) -> Option<crate::catalog::ConfiguredTeachingCards>,
) -> Result<Vec<CardInfo>, String> {
    let Some(config) = teaching_card_config(fight, fight_version, configured) else {
        return Ok(Vec::new());
    };
    resolve_configured_cards(fight, &config.refill_cards)
}

fn teaching_card_config(
    fight: &Fight,
    fight_version: FightVersion,
    configured: impl FnOnce(i32) -> Option<crate::catalog::ConfiguredTeachingCards>,
) -> Option<crate::catalog::ConfiguredTeachingCards> {
    if fight_version != FightVersion::V7 {
        return None;
    }
    configured(fight.episode_id.unwrap_or_default())
}

fn resolve_configured_cards(fight: &Fight, entries: &str) -> Result<Vec<CardInfo>, String> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let attacker = fight
        .attacker
        .as_ref()
        .ok_or_else(|| "teaching-card battle has no attacker team".to_string())?;
    entries
        .split('|')
        .map(|entry| {
            let mut fields = entry.split('#');
            let model_id = fields
                .next()
                .and_then(|value| value.parse::<i32>().ok())
                .filter(|value| *value > 0)
                .ok_or_else(|| format!("invalid teaching-card owner `{entry}`"))?;
            let group = fields
                .next()
                .and_then(|value| value.parse::<u8>().ok())
                .filter(|value| matches!(value, 1 | 2))
                .ok_or_else(|| format!("invalid teaching-card skill group `{entry}`"))?;
            if fields.next().is_some() {
                return Err(format!("invalid teaching-card entry `{entry}`"));
            }
            let entity = attacker
                .entitys
                .iter()
                .find(|entity| {
                    entity.model_id == Some(model_id) && entity.current_hp.unwrap_or(1) > 0
                })
                .ok_or_else(|| format!("teaching-card owner {model_id} is not in the fight"))?;
            let skill_id = match group {
                1 => entity.skill_group1.first(),
                2 => entity.skill_group2.first(),
                _ => unreachable!(),
            }
            .copied()
            .ok_or_else(|| format!("teaching-card owner {model_id} has no skill group {group}"))?;
            card_for(entity, Some(skill_id))
                .ok_or_else(|| format!("invalid teaching-card skill {skill_id}"))
        })
        .collect()
}

#[cfg(test)]
pub fn draw_bag(game_data: &config::GameDB, fight: &Fight) -> Vec<CardInfo> {
    draw_bag_from(fight, |fight| {
        crate::engine::manager::card::pool::device_draw_bag(game_data, fight)
    })
}

pub(crate) fn configured_draw_bag(
    catalog: crate::catalog::BattleCatalog,
    fight: &Fight,
) -> Vec<CardInfo> {
    draw_bag_from(fight, |fight| {
        crate::engine::manager::card::pool::device_draw_bag_from(fight, |entity| {
            catalog.device_card_weights(entity)
        })
    })
}

fn draw_bag_from(
    fight: &Fight,
    device_cards: impl FnOnce(&Fight) -> Vec<CardInfo>,
) -> Vec<CardInfo> {
    let candidates =
        crate::engine::manager::card::pool::normal_player_candidate_pool_with(fight, |_| false);
    let mut cards = active_player_uids(fight)
        .into_iter()
        .flat_map(|uid| {
            let owner = candidates
                .iter()
                .filter(|card| card.uid == Some(uid))
                .cloned()
                .collect::<Vec<_>>();
            (0..CARDS_PER_HERO)
                .filter_map(move |index| owner.get(index as usize % owner.len().max(1)).cloned())
        })
        .collect::<Vec<_>>();
    cards.extend(device_cards(fight));
    cards
}

#[cfg(test)]
pub fn start_decks_from_fight(
    game_data: &config::GameDB,
    fight: &Fight,
    ex_point: &crate::engine::manager::ex_point::ExPointManager,
    eureka: &crate::engine::manager::eureka::EurekaManager,
    extra_ai_actions: i32,
    seed_value: i32,
    captured: Option<(Vec<CardInfo>, Vec<CardInfo>)>,
) -> (Vec<CardInfo>, Vec<CardInfo>) {
    let decks = start_decks_from(
        fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
        AiDeckSetup {
            ex_point,
            eureka,
            extra_actions: extra_ai_actions,
            enemy_count_floor: 0,
            prepared: &[],
        },
        seed_value,
        captured.map(|(ai, player)| CapturedDeckSeed::Opening {
            ai,
            player,
            reserved_ultimate_slots: 0,
        }),
        |allow_ex_skill| {
            crate::engine::manager::card::pool::player_candidate_pool_from(
                fight,
                |_| allow_ex_skill,
                |entity| crate::catalog::configured_device_card_weights(game_data, entity),
            )
        },
    );
    (decks.ai, decks.player)
}

pub(crate) enum CapturedDeckSeed {
    Opening {
        ai: Vec<CardInfo>,
        player: Vec<CardInfo>,
        reserved_ultimate_slots: usize,
    },
    NextAi(Vec<CardInfo>),
}

pub(crate) struct ConfiguredStartDecks {
    pub ai: Vec<CardInfo>,
    pub player: Vec<CardInfo>,
    pub used_capture: bool,
    used_ai_capture: bool,
}

pub(crate) fn configured_start_decks(
    fight: &Fight,
    managers: &crate::engine::manager::BattleManagers,
    skill_catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &crate::engine::runtime::determinism::RoundDeterminism,
    extra_ai_actions: i32,
    seed_value: i32,
    captured: Option<CapturedDeckSeed>,
) -> Result<ConfiguredStartDecks, String> {
    configured_start_decks_with_enemy_floor(
        fight,
        managers,
        skill_catalog,
        determinism,
        extra_ai_actions,
        seed_value,
        0,
        captured,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn configured_next_round_ai_deck(
    fight: &Fight,
    managers: &crate::engine::manager::BattleManagers,
    skill_catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &crate::engine::runtime::determinism::RoundDeterminism,
    extra_ai_actions: i32,
    seed_value: i32,
    enemy_count_floor: usize,
    captured: Option<Vec<CardInfo>>,
) -> Result<Vec<CardInfo>, String> {
    Ok(configured_start_decks_with_enemy_floor(
        fight,
        managers,
        skill_catalog,
        determinism,
        extra_ai_actions,
        seed_value,
        enemy_count_floor,
        captured.map(CapturedDeckSeed::NextAi),
    )?
    .ai)
}

#[allow(clippy::too_many_arguments)]
fn configured_start_decks_with_enemy_floor(
    fight: &Fight,
    managers: &crate::engine::manager::BattleManagers,
    skill_catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &crate::engine::runtime::determinism::RoundDeterminism,
    extra_ai_actions: i32,
    seed_value: i32,
    enemy_count_floor: usize,
    captured: Option<CapturedDeckSeed>,
) -> Result<ConfiguredStartDecks, String> {
    let mut current_fight = fight.clone();
    managers.sync_entities(&mut current_fight);
    let fight = &current_fight;
    let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
        managers.catalog(),
        fight,
    );
    let prepared = super::prepared::cards(&pool, managers.card.prepared_ai_skills())?;
    let mut decks = start_decks_from(
        fight,
        managers.fight_version(),
        AiDeckSetup {
            ex_point: &managers.ex_point,
            eureka: &managers.eureka,
            extra_actions: extra_ai_actions,
            enemy_count_floor,
            prepared: &prepared,
        },
        seed_value,
        captured,
        |allow_ex_skill| {
            crate::engine::manager::card::pool::player_candidate_pool_from(
                fight,
                |_| allow_ex_skill,
                |entity| managers.catalog().device_card_weights(entity),
            )
        },
    );
    if !decks.used_ai_capture {
        let mut target_rng = StdRng::seed_from_u64(seed(fight, seed_value).wrapping_add(1));
        resolve_configured_targets_with_rng(
            fight,
            managers,
            skill_catalog,
            determinism,
            &mut decks.ai,
            &mut target_rng,
        )?;
    }
    Ok(decks)
}

struct AiDeckSetup<'a> {
    ex_point: &'a crate::engine::manager::ex_point::ExPointManager,
    eureka: &'a crate::engine::manager::eureka::EurekaManager,
    extra_actions: i32,
    enemy_count_floor: usize,
    prepared: &'a [CardInfo],
}

fn start_decks_from(
    fight: &Fight,
    fight_version: FightVersion,
    ai_setup: AiDeckSetup<'_>,
    seed_value: i32,
    captured: Option<CapturedDeckSeed>,
    mut player_candidates: impl FnMut(bool) -> Vec<CardInfo>,
) -> ConfiguredStartDecks {
    let AiDeckSetup {
        ex_point,
        eureka,
        extra_actions: extra_ai_actions,
        enemy_count_floor,
        prepared,
    } = ai_setup;
    let required_uids = active_player_uids(fight);
    let valid_target_uids = fight
        .attacker
        .iter()
        .chain(&fight.defender)
        .flat_map(|team| team.entitys.iter().chain(&team.sp_entitys))
        .filter_map(|entity| entity.uid)
        .collect::<std::collections::HashSet<_>>();
    let hand_size = hand_size(fight, fight_version);
    let mut rng = StdRng::seed_from_u64(seed(fight, seed_value));
    if let Some(captured) = captured {
        let (captured_ai, captured_player, reserved_ultimate_slots) = match captured {
            CapturedDeckSeed::Opening {
                ai,
                player,
                reserved_ultimate_slots,
            } => (ai, Some(player), reserved_ultimate_slots),
            CapturedDeckSeed::NextAi(ai) => (ai, None, 0),
        };
        let mut captured_candidates = player_candidates(false);
        captured_candidates.extend(player_candidates(true));
        let expected_ai_count = generated_ai_action_count_with_enemy_floor(
            fight,
            ex_point,
            eureka,
            extra_ai_actions,
            enemy_count_floor,
        ) + prepared.len();
        let mut ai_candidates = active_enemy_entities(fight)
            .into_iter()
            .flat_map(|entity| {
                entity
                    .skill_group1
                    .iter()
                    .chain(&entity.skill_group2)
                    .copied()
                    .chain(entity.ex_skill)
                    .filter_map(|skill_id| card_for(entity, Some(skill_id)))
            })
            .collect::<Vec<_>>();
        let mut ordinary_ai = captured_ai.iter().collect::<Vec<_>>();
        let prepared_present = prepared.iter().all(|prepared| {
            let Some(index) = ordinary_ai
                .iter()
                .position(|card| same_card(card, prepared))
            else {
                return false;
            };
            ordinary_ai.remove(index);
            true
        });
        let ordinary_valid = ordinary_ai.iter().all(|card| {
            ai_candidates
                .iter()
                .any(|candidate| same_card(card, candidate))
        });
        ai_candidates.extend_from_slice(prepared);
        let ai_len = captured_ai.len();
        let next_ai_only = captured_player.is_none();
        let ai_count_valid = if next_ai_only {
            ai_len <= expected_ai_count && (ai_len > 0 || expected_ai_count == 0)
        } else {
            ai_len == expected_ai_count
        };
        let ai_valid = ai_count_valid && prepared_present && ordinary_valid;
        let ai = ai_valid
            .then(|| {
                captured_ai
                    .iter()
                    .map(|captured| {
                        let mut candidate = ai_candidates
                            .iter()
                            .find(|candidate| {
                                captured.uid == candidate.uid
                                    && captured.skill_id == candidate.skill_id
                            })?
                            .clone();
                        // V7 snapshots may retain a defeated roster UID even when skill targeting is source-owned.
                        candidate.target_uid = captured
                            .target_uid
                            .filter(|uid| valid_target_uids.contains(uid))
                            .or(candidate.target_uid);
                        Some(candidate)
                    })
                    .collect::<Option<Vec<_>>>()
            })
            .flatten();
        let player_size_valid = captured_player.as_ref().is_none_or(|player| {
            player.len().checked_add(reserved_ultimate_slots) == Some(hand_size)
        });
        let player = match captured_player.as_ref() {
            None => Some(Vec::new()),
            Some(cards) if player_size_valid => cards
                .iter()
                .map(|captured| {
                    captured_candidates
                        .iter()
                        .find(|candidate| {
                            captured.uid == candidate.uid && captured.skill_id == candidate.skill_id
                        })
                        .cloned()
                })
                .collect::<Option<Vec<_>>>(),
            Some(_) => None,
        };
        if let (Some(ai), Some(player)) = (ai, player.as_ref()) {
            return ConfiguredStartDecks {
                ai,
                player: player.clone(),
                used_capture: true,
                used_ai_capture: true,
            };
        }
        if captured_player.is_some()
            && player_size_valid
            && let Some(player) = player
        {
            let mut ai = generate_ai_deck_with_enemy_floor(
                fight,
                ex_point,
                eureka,
                extra_ai_actions,
                enemy_count_floor,
                &mut rng,
            );
            ai.extend_from_slice(prepared);
            return ConfiguredStartDecks {
                ai,
                player,
                used_capture: true,
                used_ai_capture: false,
            };
        }
    }

    let candidates = player_candidates(false);
    let player = draw_guaranteed_by_uid(&candidates, &required_uids, hand_size, &mut rng);
    let mut ai = generate_ai_deck_with_enemy_floor(
        fight,
        ex_point,
        eureka,
        extra_ai_actions,
        enemy_count_floor,
        &mut rng,
    );
    ai.extend_from_slice(prepared);
    ConfiguredStartDecks {
        ai,
        player,
        used_capture: false,
        used_ai_capture: false,
    }
}

fn seed(fight: &Fight, seed_value: i32) -> u64 {
    let mut seed = 1_469_598_103_934_665_603_u64 ^ seed_value as u64;
    for uid in active_player_uids(fight) {
        seed = (seed ^ uid as u64).wrapping_mul(1_099_511_628_211);
        if let Some(entity) = fight
            .attacker
            .as_ref()
            .and_then(|team| team.entitys.iter().find(|entity| entity.uid == Some(uid)))
        {
            seed =
                (seed ^ entity.model_id.unwrap_or_default() as u64).wrapping_mul(1_099_511_628_211);
            seed = (seed ^ entity.skill_group1.first().copied().unwrap_or_default() as u64)
                .wrapping_mul(1_099_511_628_211);
            seed = (seed ^ entity.skill_group2.first().copied().unwrap_or_default() as u64)
                .wrapping_mul(1_099_511_628_211);
        }
    }
    seed
}

#[cfg(test)]
mod tests;
