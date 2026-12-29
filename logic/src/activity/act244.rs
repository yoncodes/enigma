use super::*;
use serde::{Deserialize, Serialize};
use sonettobuf::{
    Act244ActiveTalentReply, Act244ChallengeEpisodeNo, Act244ChallengeNo, Act244EpisodeNo,
    Act244EpisodePush, Act244HeroNo, Act244ItemNo, Act244ItemPush, Act244ModifyTeamIndexReply,
    Act244ModifyTeamReply, Act244ReceiveChallengeBonusReply, Act244ReceiveStarBonusReply,
    Act244ResetTalentReply, Act244SettleEpisodeReply, Act244StartEpisodeReply, Act244TalentNo,
    Act244TeamNo, Act244UpgradeHeroReply, GetAct244InfoReply,
};
use std::collections::{BTreeMap, BTreeSet};

const CHALLENGE_LEVEL_TYPE: i32 = 2;
const DEFAULT_ACTIVITY_ID: i32 = 14012;
const DEFAULT_TEAM_COUNT: i32 = 3;
const DEFAULT_TEAM_SIZE: usize = 4;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Act244EpisodeState {
    is_pass: bool,
    stars: Vec<i32>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct Act244PersistedState {
    heroes: BTreeMap<i32, i32>,
    items: BTreeMap<i32, i32>,
    talents: BTreeSet<i32>,
    teams: BTreeMap<i32, Vec<i32>>,
    team_index: i32,
    received_star_bonus_id: i32,
    episodes: BTreeMap<i32, Act244EpisodeState>,
    challenge_episodes: BTreeMap<i32, i32>,
    received_challenge_bonus_id: i32,
}

pub struct Act244SettleResult {
    pub reply: Act244SettleEpisodeReply,
    pub episode_push: Option<Act244EpisodePush>,
    pub item_push: Option<Act244ItemPush>,
}

pub struct Act244UpgradeHeroResult {
    pub reply: Act244UpgradeHeroReply,
    pub item_push: Option<Act244ItemPush>,
}

pub struct Act244ActiveTalentResult {
    pub reply: Act244ActiveTalentReply,
    pub item_push: Option<Act244ItemPush>,
}

pub struct Act244ResetTalentResult {
    pub reply: Act244ResetTalentReply,
    pub item_push: Option<Act244ItemPush>,
}

pub struct Act244StarBonusResult {
    pub reply: Act244ReceiveStarBonusReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub struct Act244ChallengeBonusResult {
    pub reply: Act244ReceiveChallengeBonusReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

fn validate_activity_id(activity_id: i32) -> Result<(), AppError> {
    let tables = config::configs::get();
    let known = tables
        .activity244_const
        .iter()
        .any(|row| row.activity_id == activity_id)
        || tables
            .activity244_star_reward
            .iter()
            .any(|row| row.activity_id == activity_id)
        || activity_id == DEFAULT_ACTIVITY_ID;
    if known {
        Ok(())
    } else {
        Err(AppError::InvalidRequest)
    }
}

fn const_i32(activity_id: i32, id: i32, default: i32) -> i32 {
    config::configs::get()
        .activity244_const
        .iter()
        .find(|row| row.activity_id == activity_id && row.id == id)
        .and_then(|row| row.value.parse::<i32>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}

fn initial_state(activity_id: i32) -> Act244PersistedState {
    let tables = config::configs::get();
    let mut heroes = BTreeMap::new();
    for ch in tables.activity244_character.iter() {
        if ch.unlock_type.is_empty() {
            heroes.insert(ch.character_id, 1);
        }
    }

    let mut items = BTreeMap::new();
    for item in tables.activity244_item.iter() {
        items.insert(item.item_id, 0);
    }

    let team_count = const_i32(activity_id, 3, DEFAULT_TEAM_COUNT);
    let team_size = const_i32(activity_id, 4, DEFAULT_TEAM_SIZE as i32) as usize;
    let mut teams = BTreeMap::new();
    let starter_team = heroes.keys().copied().take(team_size).collect::<Vec<_>>();
    for idx in 1..=team_count {
        teams.insert(
            idx,
            if idx == 1 {
                starter_team.clone()
            } else {
                Vec::new()
            },
        );
    }

    let mut challenge_episodes = BTreeMap::new();
    for ep in tables.activity244_episode.iter() {
        let is_challenge = tables
            .activity244_chapter
            .get(ep.chapter_id)
            .is_some_and(|ch| ch.level_type == CHALLENGE_LEVEL_TYPE);
        if is_challenge {
            challenge_episodes.insert(ep.id, 0);
        }
    }

    let mut state = Act244PersistedState {
        heroes,
        items,
        talents: BTreeSet::new(),
        teams,
        team_index: 1,
        received_star_bonus_id: 0,
        episodes: BTreeMap::new(),
        challenge_episodes,
        received_challenge_bonus_id: 0,
    };
    sync_unlocked_episodes(&mut state);
    state
}

fn chapter_is_unlocked(unlock: &str, state: &Act244PersistedState) -> bool {
    if unlock.is_empty() {
        return true;
    }
    unlock
        .split('|')
        .filter(|part| !part.is_empty())
        .all(|cond| {
            let Some((kind, raw_val)) = cond.split_once('#') else {
                return false;
            };
            let Ok(val) = raw_val.parse::<i32>() else {
                return false;
            };
            match kind {
                "star" => total_stars(state) >= val,
                "episode" => state.episodes.get(&val).is_some_and(|ep| ep.is_pass),
                _ => false,
            }
        })
}

fn sync_unlocked_episodes(state: &mut Act244PersistedState) -> Vec<Act244EpisodeNo> {
    let tables = config::configs::get();
    let mut newly_unlocked = Vec::new();
    for ep in tables.activity244_episode.iter() {
        let Some(chapter) = tables.activity244_chapter.get(ep.chapter_id) else {
            continue;
        };
        if chapter.level_type == CHALLENGE_LEVEL_TYPE || state.episodes.contains_key(&ep.id) {
            continue;
        }
        let pre_ok = ep.pre_episode == 0
            || state
                .episodes
                .get(&ep.pre_episode)
                .is_some_and(|prev| prev.is_pass);
        if pre_ok && chapter_is_unlocked(&chapter.unlock, state) {
            state.episodes.insert(ep.id, Act244EpisodeState::default());
            newly_unlocked.push(Act244EpisodeNo {
                episode_id: Some(ep.id),
                stars: Vec::new(),
                is_pass: Some(false),
            });
        }
    }
    newly_unlocked
}

async fn load_or_init_in_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    player_id: i64,
    activity_id: i32,
) -> Result<Act244PersistedState, AppError> {
    validate_activity_id(activity_id)?;
    let existing = activity_state::get_in_transaction(
        tx,
        player_id,
        activity_id,
        ActivityStateKind::Act244State,
    )
    .await?;
    if let Some((_, _, ext)) = existing.get(&0) {
        let mut state: Act244PersistedState = serde_json::from_str(ext)?;
        let mut dirty = false;
        // Ensure challenge episodes stay synced with config if empty.
        if state.challenge_episodes.is_empty() {
            state.challenge_episodes = initial_state(activity_id).challenge_episodes;
            dirty = true;
        }
        if !sync_unlocked_episodes(&mut state).is_empty() {
            dirty = true;
        }
        if dirty {
            save_in_transaction(tx, player_id, activity_id, &state).await?;
        }
        return Ok(state);
    }

    let state = initial_state(activity_id);
    save_in_transaction(tx, player_id, activity_id, &state).await?;
    Ok(state)
}

async fn save_in_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    player_id: i64,
    activity_id: i32,
    state: &Act244PersistedState,
) -> Result<(), AppError> {
    let ext = serde_json::to_string(state)?;
    activity_state::set_in_transaction(
        tx,
        player_id,
        activity_id,
        ActivityStateSet {
            kind: ActivityStateKind::Act244State,
            entry_id: 0,
            state: 1,
            progress: total_stars(state),
            ext: &ext,
        },
    )
    .await?;
    Ok(())
}

fn parse_item_pairs(raw: &str) -> Result<Vec<(i32, i32)>, AppError> {
    let mut pairs = Vec::new();
    for entry in raw.split('|').filter(|part| !part.is_empty()) {
        let (id_str, count_str) = entry.split_once('#').ok_or(AppError::InvalidRequest)?;
        let id = id_str
            .parse::<i32>()
            .map_err(|_| AppError::InvalidRequest)?;
        let count = count_str
            .parse::<i32>()
            .map_err(|_| AppError::InvalidRequest)?;
        if count > 0 {
            pairs.push((id, count));
        }
    }
    Ok(pairs)
}

fn item_max_num(item_id: i32) -> i32 {
    config::configs::get()
        .activity244_item
        .iter()
        .find(|row| row.item_id == item_id)
        .map(|row| row.max_num)
        .filter(|max_num| *max_num > 0)
        .unwrap_or(999)
}

fn add_items(state: &mut Act244PersistedState, grants: &[(i32, i32)]) -> Vec<Act244ItemNo> {
    let mut changed_ids = BTreeSet::new();
    for &(item_id, amount) in grants {
        if amount <= 0 {
            continue;
        }
        let max_num = item_max_num(item_id);
        let entry = state.items.entry(item_id).or_insert(0);
        *entry = entry.saturating_add(amount).min(max_num);
        changed_ids.insert(item_id);
    }
    changed_ids
        .into_iter()
        .map(|item_id| Act244ItemNo {
            item_id: Some(item_id),
            num: Some(*state.items.get(&item_id).unwrap_or(&0)),
        })
        .collect()
}

fn deduct_items(
    state: &mut Act244PersistedState,
    costs: &[(i32, i32)],
) -> Result<Vec<Act244ItemNo>, AppError> {
    let mut totals = BTreeMap::<i32, i32>::new();
    for &(item_id, amount) in costs {
        if amount > 0 {
            *totals.entry(item_id).or_default() += amount;
        }
    }
    for (&item_id, &need) in &totals {
        let have = state.items.get(&item_id).copied().unwrap_or(0);
        if have < need {
            return Err(AppError::InsufficientItems);
        }
    }
    let mut changed = Vec::with_capacity(totals.len());
    for (item_id, need) in totals {
        let entry = state.items.entry(item_id).or_insert(0);
        *entry -= need;
        changed.push(Act244ItemNo {
            item_id: Some(item_id),
            num: Some(*entry),
        });
    }
    Ok(changed)
}

fn total_stars(state: &Act244PersistedState) -> i32 {
    state
        .episodes
        .values()
        .map(|ep| ep.stars.len() as i32)
        .sum()
}

fn total_challenge_score(state: &Act244PersistedState) -> i64 {
    state
        .challenge_episodes
        .values()
        .map(|score| i64::from((*score).max(0)))
        .sum()
}

fn to_challenge_proto(state: &Act244PersistedState) -> Act244ChallengeNo {
    let challenge_episodes = state
        .challenge_episodes
        .iter()
        .map(|(&episode_id, &max_score)| Act244ChallengeEpisodeNo {
            episode_id: Some(episode_id),
            max_score: Some(max_score),
            next_round_time: Some(0),
            is_unlock: Some(true),
        })
        .collect();
    let curr_episode_ids = state.challenge_episodes.keys().copied().collect();
    Act244ChallengeNo {
        challenge_episodes,
        curr_episode_ids,
        total_score: Some(total_challenge_score(state)),
        received_bonus_id: Some(state.received_challenge_bonus_id),
    }
}

fn to_info_reply(activity_id: i32, state: &Act244PersistedState) -> GetAct244InfoReply {
    GetAct244InfoReply {
        activity_id: Some(activity_id),
        heros: state
            .heroes
            .iter()
            .map(|(&hero_id, &level)| Act244HeroNo {
                hero_id: Some(hero_id),
                level: Some(level),
            })
            .collect(),
        items: state
            .items
            .iter()
            .map(|(&item_id, &num)| Act244ItemNo {
                item_id: Some(item_id),
                num: Some(num),
            })
            .collect(),
        talents: state
            .talents
            .iter()
            .map(|&talent_id| Act244TalentNo {
                talent_id: Some(talent_id),
            })
            .collect(),
        teams: state
            .teams
            .iter()
            .map(|(&index, hero_id)| Act244TeamNo {
                index: Some(index),
                hero_id: hero_id.clone(),
            })
            .collect(),
        team_index: Some(state.team_index),
        received_bonus_id: Some(state.received_star_bonus_id),
        episodes: state
            .episodes
            .iter()
            .map(|(&episode_id, ep)| Act244EpisodeNo {
                episode_id: Some(episode_id),
                stars: ep.stars.clone(),
                is_pass: Some(ep.is_pass),
            })
            .collect(),
        challenge: Some(to_challenge_proto(state)),
    }
}

pub async fn act244_info(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
) -> Result<GetAct244InfoReply, AppError> {
    let mut tx = db.begin().await?;
    let state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    tx.commit().await?;
    Ok(to_info_reply(activity_id, &state))
}

pub async fn act244_start_episode(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    episode_id: i32,
) -> Result<Act244StartEpisodeReply, AppError> {
    if config::configs::get()
        .activity244_episode
        .get(episode_id)
        .is_none()
    {
        return Err(AppError::InvalidRequest);
    }
    let mut tx = db.begin().await?;
    let _ = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    tx.commit().await?;
    Ok(Act244StartEpisodeReply {
        activity_id: Some(activity_id),
        episode_id: Some(episode_id),
    })
}

pub async fn act244_settle_episode(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    episode_id: i32,
    is_pass: bool,
    stars: Vec<i32>,
    score: Option<i32>,
) -> Result<Act244SettleResult, AppError> {
    let tables = config::configs::get();
    let ep_cfg = tables
        .activity244_episode
        .get(episode_id)
        .ok_or(AppError::InvalidRequest)?;
    let chapter_cfg = tables
        .activity244_chapter
        .get(ep_cfg.chapter_id)
        .ok_or(AppError::InvalidRequest)?;

    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;

    let mut update_episodes = Vec::new();
    let mut update_challenge = None;
    let mut update_heros = Vec::new();
    let mut item_grants = Vec::new();

    if chapter_cfg.level_type == CHALLENGE_LEVEL_TYPE {
        let new_score = score.unwrap_or(0).max(0);
        let prev_score = state
            .challenge_episodes
            .get(&episode_id)
            .copied()
            .unwrap_or(0);
        if is_pass || new_score > prev_score {
            if new_score > prev_score {
                state.challenge_episodes.insert(episode_id, new_score);
            }
            update_challenge = Some(to_challenge_proto(&state));
        }
    } else {
        let entry = state.episodes.entry(episode_id).or_default();
        let was_pass = entry.is_pass;
        if is_pass {
            entry.is_pass = true;
            for star in stars {
                if star > 0 && !entry.stars.contains(&star) {
                    entry.stars.push(star);
                }
            }
            entry.stars.sort_unstable();
        }
        let ep_proto = Act244EpisodeNo {
            episode_id: Some(episode_id),
            stars: entry.stars.clone(),
            is_pass: Some(entry.is_pass),
        };
        update_episodes.push(ep_proto);

        if is_pass {
            if !was_pass {
                if !ep_cfg.first_bonus.is_empty() {
                    item_grants.extend(parse_item_pairs(&ep_cfg.first_bonus)?);
                }
                let ep_str = episode_id.to_string();
                for ch in tables.activity244_character.iter() {
                    if ch.unlock_type == ep_str && !state.heroes.contains_key(&ch.character_id) {
                        state.heroes.insert(ch.character_id, 1);
                        update_heros.push(Act244HeroNo {
                            hero_id: Some(ch.character_id),
                            level: Some(1),
                        });
                    }
                }
            }
            if !ep_cfg.bonus.is_empty() {
                item_grants.extend(parse_item_pairs(&ep_cfg.bonus)?);
            }
            update_episodes.extend(sync_unlocked_episodes(&mut state));
        }
    }

    let update_items = if item_grants.is_empty() {
        Vec::new()
    } else {
        add_items(&mut state, &item_grants)
    };

    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    tx.commit().await?;

    let episode_push =
        (!update_episodes.is_empty() || update_challenge.is_some() || !update_heros.is_empty())
            .then_some(Act244EpisodePush {
                activity_id: Some(activity_id),
                update_episodes,
                update_challenge,
                update_heros,
            });
    let item_push = (!update_items.is_empty()).then_some(Act244ItemPush {
        activity_id: Some(activity_id),
        update_items,
    });

    Ok(Act244SettleResult {
        reply: Act244SettleEpisodeReply {
            activity_id: Some(activity_id),
            episode_id: Some(episode_id),
        },
        episode_push,
        item_push,
    })
}

pub async fn act244_modify_team(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    team_index: i32,
    hero_ids: Vec<i32>,
) -> Result<Act244ModifyTeamReply, AppError> {
    let team_count = const_i32(activity_id, 3, DEFAULT_TEAM_COUNT);
    let team_size = const_i32(activity_id, 4, DEFAULT_TEAM_SIZE as i32) as usize;
    if team_index < 1 || team_index > team_count || hero_ids.len() > team_size {
        return Err(AppError::InvalidRequest);
    }

    let mut seen = BTreeSet::new();
    for &hero_id in &hero_ids {
        if hero_id <= 0 || !seen.insert(hero_id) {
            return Err(AppError::InvalidRequest);
        }
    }

    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    if !hero_ids.iter().all(|id| state.heroes.contains_key(id)) {
        return Err(AppError::InvalidRequest);
    }
    state.teams.insert(team_index, hero_ids.clone());
    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    tx.commit().await?;

    Ok(Act244ModifyTeamReply {
        activity_id: Some(activity_id),
        team_index: Some(team_index),
        team: Some(Act244TeamNo {
            index: Some(team_index),
            hero_id: hero_ids,
        }),
    })
}

pub async fn act244_modify_team_index(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    team_index: i32,
) -> Result<Act244ModifyTeamIndexReply, AppError> {
    let team_count = const_i32(activity_id, 3, DEFAULT_TEAM_COUNT);
    if team_index < 1 || team_index > team_count {
        return Err(AppError::InvalidRequest);
    }

    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    state.team_index = team_index;
    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    tx.commit().await?;

    Ok(Act244ModifyTeamIndexReply {
        activity_id: Some(activity_id),
        team_index: Some(team_index),
    })
}

pub async fn act244_upgrade_hero(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    hero_id: i32,
) -> Result<Act244UpgradeHeroResult, AppError> {
    let tables = config::configs::get();
    let char_cfg = tables
        .activity244_character
        .iter()
        .find(|row| row.character_id == hero_id)
        .ok_or(AppError::InvalidRequest)?;

    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    let current_level = state
        .heroes
        .get(&hero_id)
        .copied()
        .ok_or(AppError::InvalidRequest)?;
    let next_level = current_level + 1;

    let level_cfg = tables
        .activity244_character_level
        .iter()
        .find(|row| row.level_tpl_id == char_cfg.level_tpl_id && row.level == next_level)
        .ok_or(AppError::InvalidRequest)?;
    let costs = parse_item_pairs(&level_cfg.need_item)?;
    let update_items = deduct_items(&mut state, &costs)?;
    state.heroes.insert(hero_id, next_level);
    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    tx.commit().await?;

    let item_push = (!update_items.is_empty()).then_some(Act244ItemPush {
        activity_id: Some(activity_id),
        update_items,
    });
    Ok(Act244UpgradeHeroResult {
        reply: Act244UpgradeHeroReply {
            activity_id: Some(activity_id),
            hero: Some(Act244HeroNo {
                hero_id: Some(hero_id),
                level: Some(next_level),
            }),
        },
        item_push,
    })
}

pub async fn act244_active_talent(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    talent_id: i32,
) -> Result<Act244ActiveTalentResult, AppError> {
    let talent_cfg = config::configs::get()
        .activity244_talent
        .iter()
        .find(|row| row.node_id == talent_id)
        .ok_or(AppError::InvalidRequest)?;

    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    if state.talents.contains(&talent_id) {
        return Err(AppError::InvalidRequest);
    }
    if talent_cfg.prev_node_id > 0 && !state.talents.contains(&talent_cfg.prev_node_id) {
        return Err(AppError::InvalidRequest);
    }
    let costs = parse_item_pairs(&talent_cfg.cost_item_id)?;
    let update_items = deduct_items(&mut state, &costs)?;
    state.talents.insert(talent_id);
    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    tx.commit().await?;

    let item_push = (!update_items.is_empty()).then_some(Act244ItemPush {
        activity_id: Some(activity_id),
        update_items,
    });
    Ok(Act244ActiveTalentResult {
        reply: Act244ActiveTalentReply {
            activity_id: Some(activity_id),
            talent: Some(Act244TalentNo {
                talent_id: Some(talent_id),
            }),
        },
        item_push,
    })
}

pub async fn act244_reset_talent(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    talent_branch: i32,
) -> Result<Act244ResetTalentResult, AppError> {
    let tables = config::configs::get();
    if talent_branch != 0
        && tables
            .activity244_talent_branch
            .get(talent_branch)
            .is_none()
    {
        return Err(AppError::InvalidRequest);
    }

    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;

    let to_remove = state
        .talents
        .iter()
        .copied()
        .filter(|node_id| {
            talent_branch == 0
                || tables
                    .activity244_talent
                    .iter()
                    .find(|row| row.node_id == *node_id)
                    .is_some_and(|cfg| cfg.branch == talent_branch)
        })
        .collect::<Vec<_>>();
    let mut refunds = Vec::new();
    for node_id in to_remove {
        state.talents.remove(&node_id);
        if let Some(cfg) = tables
            .activity244_talent
            .iter()
            .find(|row| row.node_id == node_id)
        {
            refunds.extend(parse_item_pairs(&cfg.cost_item_id)?);
        }
    }
    let update_items = if refunds.is_empty() {
        Vec::new()
    } else {
        add_items(&mut state, &refunds)
    };
    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    tx.commit().await?;

    let talents = state
        .talents
        .iter()
        .map(|&talent_id| Act244TalentNo {
            talent_id: Some(talent_id),
        })
        .collect();
    let item_push = (!update_items.is_empty()).then_some(Act244ItemPush {
        activity_id: Some(activity_id),
        update_items,
    });
    Ok(Act244ResetTalentResult {
        reply: Act244ResetTalentReply {
            activity_id: Some(activity_id),
            talent_branch: Some(talent_branch),
            talents,
        },
        item_push,
    })
}

pub async fn act244_receive_star_bonus(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
) -> Result<Act244StarBonusResult, AppError> {
    let tables = config::configs::get();
    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    let stars = total_stars(&state);

    let mut claimable = tables
        .activity244_star_reward
        .iter()
        .filter(|row| {
            row.activity_id == activity_id
                && row.id > state.received_star_bonus_id
                && row.star <= stars
        })
        .collect::<Vec<_>>();
    claimable.sort_by_key(|row| row.id);
    if claimable.is_empty() {
        return Err(AppError::InvalidRequest);
    }

    let mut reward_set = reward::RewardSet::default();
    for row in &claimable {
        reward_set.extend(reward::parse_bonus(row.reward_id));
        state.received_star_bonus_id = row.id;
    }

    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    let material_changes = reward_set.material_changes();
    let rewards = reward::apply_in_transaction(&mut tx, db, player_id, reward_set).await?;
    tx.commit().await?;

    Ok(Act244StarBonusResult {
        reply: Act244ReceiveStarBonusReply {
            activity_id: Some(activity_id),
            received_bonus_id: Some(state.received_star_bonus_id),
        },
        rewards,
        material_changes,
    })
}

pub async fn act244_receive_challenge_bonus(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
) -> Result<Act244ChallengeBonusResult, AppError> {
    let tables = config::configs::get();
    let mut tx = db.begin().await?;
    let mut state = load_or_init_in_transaction(&mut tx, player_id, activity_id).await?;
    let score = total_challenge_score(&state);

    let mut claimable = tables
        .activity244_challenge_reward
        .iter()
        .filter(|row| {
            row.activity_id == activity_id
                && row.id > state.received_challenge_bonus_id
                && i64::from(row.score) <= score
        })
        .collect::<Vec<_>>();
    claimable.sort_by_key(|row| row.id);
    if claimable.is_empty() {
        return Err(AppError::InvalidRequest);
    }

    let mut reward_set = reward::RewardSet::default();
    for row in &claimable {
        reward_set.extend(reward::parse_bonus(row.reward_id));
        state.received_challenge_bonus_id = row.id;
    }

    save_in_transaction(&mut tx, player_id, activity_id, &state).await?;
    let material_changes = reward_set.material_changes();
    let rewards = reward::apply_in_transaction(&mut tx, db, player_id, reward_set).await?;
    tx.commit().await?;

    Ok(Act244ChallengeBonusResult {
        reply: Act244ReceiveChallengeBonusReply {
            activity_id: Some(activity_id),
            received_bonus_id: Some(state.received_challenge_bonus_id),
        },
        rewards,
        material_changes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_db() -> SqlitePool {
        config::init(&format!(
            "{}/../data/excel2json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        database::run_migrations(&db).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at)
             VALUES (1, 'act244-test', 0, 0)",
        )
        .execute(&db)
        .await
        .unwrap();
        db
    }

    #[tokio::test]
    async fn act244_full_gameplay_loop_and_reward_claims() {
        let db = test_db().await;

        let info = act244_info(&db, 1, 14012).await.unwrap();
        assert_eq!(info.heros.len(), 15);
        assert_eq!(info.teams.len(), 3);
        assert_eq!(info.team_index, Some(1));
        assert_eq!(
            info.episodes
                .iter()
                .map(|ep| (ep.episode_id.unwrap(), ep.is_pass.unwrap()))
                .collect::<Vec<_>>(),
            vec![(14010101, false)]
        );
        assert_eq!(
            info.challenge.as_ref().unwrap().curr_episode_ids,
            vec![14020101, 14020102, 14020103]
        );

        let started = act244_start_episode(&db, 1, 14012, 14010101).await.unwrap();
        assert_eq!(started.episode_id, Some(14010101));

        // Settle episodes to gain upgrade & talent items and unlock 14010102 characters.
        let settle1 = act244_settle_episode(&db, 1, 14012, 14010101, true, vec![1, 2, 3], None)
            .await
            .unwrap();
        let push1 = settle1.episode_push.as_ref().unwrap();
        assert_eq!(
            push1
                .update_episodes
                .iter()
                .map(|ep| (ep.episode_id.unwrap(), ep.is_pass.unwrap()))
                .collect::<Vec<_>>(),
            vec![(14010101, true), (14010102, false)]
        );
        assert!(settle1.item_push.is_some());

        let settle2 = act244_settle_episode(&db, 1, 14012, 14010102, true, vec![1, 2, 3], None)
            .await
            .unwrap();
        let unlocked = &settle2.episode_push.as_ref().unwrap().update_heros;
        assert!(unlocked.iter().any(|h| h.hero_id == Some(1001)));
        assert!(unlocked.iter().any(|h| h.hero_id == Some(1008)));

        // Repeat clear 14010101 gives bonus (10 of 410003) and keeps stars.
        act244_settle_episode(&db, 1, 14012, 14010101, true, vec![1, 2, 3], None)
            .await
            .unwrap();

        // Modify team 2 and select team 2.
        let team_reply = act244_modify_team(&db, 1, 14012, 2, vec![1001, 1008, 2001])
            .await
            .unwrap();
        assert_eq!(team_reply.team.unwrap().hero_id, vec![1001, 1008, 2001]);
        let idx_reply = act244_modify_team_index(&db, 1, 14012, 2).await.unwrap();
        assert_eq!(idx_reply.team_index, Some(2));

        // Upgrade hero 1001 using 410003 accumulated from episode bonuses.
        let upgrade = act244_upgrade_hero(&db, 1, 14012, 1001).await.unwrap();
        assert_eq!(upgrade.reply.hero.unwrap().level, Some(2));

        // Activate talent 10001 (cost 410002#10) then reset branch 1 for refund.
        let act_talent = act244_active_talent(&db, 1, 14012, 10001).await.unwrap();
        assert_eq!(act_talent.reply.talent.unwrap().talent_id, Some(10001));
        let reset_talent = act244_reset_talent(&db, 1, 14012, 1).await.unwrap();
        assert!(reset_talent.reply.talents.is_empty());
        assert_eq!(
            reset_talent
                .item_push
                .unwrap()
                .update_items
                .into_iter()
                .find(|i| i.item_id == Some(410002))
                .and_then(|i| i.num),
            Some(10)
        );

        // Earn enough stars (>= 10) across 4 normal episodes to claim star bonus #1 (40006001).
        act244_settle_episode(&db, 1, 14012, 14010103, true, vec![1, 2, 3], None)
            .await
            .unwrap();
        act244_settle_episode(&db, 1, 14012, 14010104, true, vec![1, 2], None)
            .await
            .unwrap();
        let star_claim = act244_receive_star_bonus(&db, 1, 14012).await.unwrap();
        assert_eq!(star_claim.reply.received_bonus_id, Some(1));
        assert!(!star_claim.material_changes.is_empty());

        // Settle challenge episode and claim challenge bonus #1 (score >= 50_000 -> 40006016).
        let chal = act244_settle_episode(&db, 1, 14012, 14020101, true, vec![], Some(120_000))
            .await
            .unwrap();
        assert_eq!(
            chal.episode_push
                .unwrap()
                .update_challenge
                .unwrap()
                .total_score,
            Some(120_000)
        );
        let chal_claim = act244_receive_challenge_bonus(&db, 1, 14012).await.unwrap();
        assert_eq!(chal_claim.reply.received_bonus_id, Some(2));
        assert!(!chal_claim.material_changes.is_empty());
    }
}
