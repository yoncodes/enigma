use crate::error::AppError;
use common::time::ServerTime;
use config::episode::Episode;
use database::{
    db::game::{
        hero_groups,
        weekwalk_v2::{
            self, WeekwalkV2BattleCompletion, WeekwalkV2BattleSeed, WeekwalkV2HeroBattleStat,
            WeekwalkV2LayerSeed, WeekwalkV2Seed,
        },
    },
    models::game::tasks::UserTask,
};
use serde::{Deserialize, Serialize};
use sonettobuf::{
    WeekwalkVer2ChangeHeroGroupSelectReply, WeekwalkVer2ChooseSkillReply, WeekwalkVer2CupInfo,
    WeekwalkVer2FightSettlePush, WeekwalkVer2GetInfoReply, WeekwalkVer2GetSettleInfoReply,
    WeekwalkVer2HeroRecommendReply, WeekwalkVer2InfoUpdatePush, WeekwalkVer2MarkPopRuleReply,
    WeekwalkVer2MarkShowFinishedReply, WeekwalkVer2ResetLayerReply,
    WeekwalkVer2SettleInfoUpdatePush,
};
use sqlx::SqlitePool;

const WEEKWALK_V2_EPISODE_TYPE: i32 = 24;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekwalkV2BattleContext {
    pub layer_id: i32,
    pub element_id: i32,
    pub battle_id: i32,
    pub fight_type: i32,
    pub choose_skill_ids: Vec<i32>,
    pub default_rules: Vec<String>,
    pub choose_skill_rules: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct WeekwalkV2BattleSettlement {
    pub fight_settle: WeekwalkVer2FightSettlePush,
    pub info_update: WeekwalkVer2InfoUpdatePush,
    pub settle_info_update: Option<WeekwalkVer2SettleInfoUpdatePush>,
    pub task_updates: Vec<UserTask>,
}

pub fn is_weekwalk_v2_episode(episode: &Episode) -> bool {
    episode.r#type == WEEKWALK_V2_EPISODE_TYPE
}

pub fn evaluate_cups(layer_id: i32, fight_type: i32, finished_task_ids: &[i32]) -> Vec<(i32, i32)> {
    let mut cups = config::get()
        .weekwalk_ver2_cup
        .iter()
        .filter(|cup| cup.layer_id == layer_id && cup.fight_type == fight_type)
        .collect::<Vec<_>>();
    cups.sort_by_key(|cup| (cup.cup_no, cup.id));
    let mut results = Vec::new();
    for cup in cups {
        let mut best_result = 0;
        for part in cup.cup_task.split('|') {
            if let Some((raw_result, raw_task_id)) = part.split_once('#')
                && let (Ok(result), Ok(task_id)) =
                    (raw_result.parse::<i32>(), raw_task_id.parse::<i32>())
                && finished_task_ids.contains(&task_id)
                && result > best_result
            {
                best_result = result;
            }
        }
        if best_result > 0 {
            results.push((cup.id, best_result));
        }
    }
    results
}

pub(super) async fn info(
    db: &SqlitePool,
    player_id: i64,
) -> Result<WeekwalkVer2GetInfoReply, AppError> {
    info_at(db, player_id, ServerTime::now_ms()).await
}

pub(super) async fn mark_finished_shown(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
) -> Result<WeekwalkVer2MarkShowFinishedReply, AppError> {
    mark_finished_shown_at(db, player_id, layer_id, ServerTime::now_ms()).await
}

pub(super) async fn change_group(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    battle_id: i32,
    select: i32,
) -> Result<WeekwalkVer2ChangeHeroGroupSelectReply, AppError> {
    change_group_at(
        db,
        player_id,
        layer_id,
        battle_id,
        select,
        ServerTime::now_ms(),
    )
    .await
}

pub(super) async fn choose_skill(
    db: &SqlitePool,
    player_id: i64,
    no: i32,
    skill_ids: Vec<i32>,
) -> Result<WeekwalkVer2ChooseSkillReply, AppError> {
    choose_skill_at(db, player_id, no, skill_ids, ServerTime::now_ms()).await
}

pub(super) async fn mark_pop_rule(
    db: &SqlitePool,
    player_id: i64,
) -> Result<WeekwalkVer2MarkPopRuleReply, AppError> {
    weekwalk_v2::mark_pop_rule(db, player_id).await?;
    Ok(WeekwalkVer2MarkPopRuleReply {})
}

pub(super) async fn reset_layer(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    battle_id: Option<i32>,
) -> Result<WeekwalkVer2ResetLayerReply, AppError> {
    reset_layer_at(db, player_id, layer_id, battle_id, ServerTime::now_ms()).await
}

pub(super) async fn settle_info(
    db: &SqlitePool,
    player_id: i64,
) -> Result<WeekwalkVer2GetSettleInfoReply, AppError> {
    settle_info_at(db, player_id, ServerTime::now_ms()).await
}

pub(super) async fn hero_recommend(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
) -> Result<WeekwalkVer2HeroRecommendReply, AppError> {
    hero_recommend_at(db, player_id, layer_id, ServerTime::now_ms()).await
}

pub(super) async fn prepare_battle(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    element_id: i32,
    choose_skill_ids: Vec<i32>,
) -> Result<WeekwalkV2BattleContext, AppError> {
    prepare_battle_at(
        db,
        player_id,
        layer_id,
        element_id,
        choose_skill_ids,
        ServerTime::now_ms(),
    )
    .await
}

pub(super) async fn validate_battle_heroes(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    battle_id: i32,
    hero_ids: &[i32],
) -> Result<(), AppError> {
    let locked = weekwalk_v2::locked_layer_hero_ids(db, player_id, layer_id, battle_id).await?;
    if hero_ids.iter().any(|hero_id| locked.contains(hero_id)) {
        return Err(AppError::InvalidRequest);
    }
    Ok(())
}

pub(super) async fn complete_battle(
    db: &SqlitePool,
    player_id: i64,
    context: &WeekwalkV2BattleContext,
    fight_id: i64,
    used_hero_ids: &[i32],
    finished_task_ids: &[i32],
    hero_stats: &[WeekwalkV2HeroBattleStat],
) -> Result<WeekwalkV2BattleSettlement, AppError> {
    complete_battle_at(
        db,
        player_id,
        context,
        fight_id,
        used_hero_ids,
        finished_task_ids,
        hero_stats,
        ServerTime::now_ms(),
    )
    .await
}

async fn info_at(
    db: &SqlitePool,
    player_id: i64,
    now_ms: i64,
) -> Result<WeekwalkVer2GetInfoReply, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    Ok(WeekwalkVer2GetInfoReply {
        info: Some(weekwalk_v2::get_weekwalk_v2_info(db, player_id).await?),
    })
}

async fn mark_finished_shown_at(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    now_ms: i64,
) -> Result<WeekwalkVer2MarkShowFinishedReply, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    if !weekwalk_v2::mark_layer_finished_shown(db, player_id, layer_id).await? {
        return Err(AppError::InvalidRequest);
    }
    Ok(WeekwalkVer2MarkShowFinishedReply {
        layer_id: Some(layer_id),
    })
}

async fn change_group_at(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    battle_id: i32,
    select: i32,
    now_ms: i64,
) -> Result<WeekwalkVer2ChangeHeroGroupSelectReply, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    if select <= 0
        || hero_groups::get_hero_group(db, player_id, select)
            .await?
            .is_none()
    {
        return Err(AppError::InvalidRequest);
    }
    if !weekwalk_v2::set_battle_group(db, player_id, layer_id, battle_id, select).await? {
        return Err(AppError::InvalidRequest);
    }
    Ok(WeekwalkVer2ChangeHeroGroupSelectReply {
        layer_id: Some(layer_id),
        battle_id: Some(battle_id),
        select: Some(select),
    })
}

async fn choose_skill_at(
    db: &SqlitePool,
    player_id: i64,
    no: i32,
    skill_ids: Vec<i32>,
    now_ms: i64,
) -> Result<WeekwalkVer2ChooseSkillReply, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    if no <= 0
        || hero_groups::get_hero_group(db, player_id, no)
            .await?
            .is_none()
    {
        return Err(AppError::InvalidRequest);
    }
    let skill_id = match skill_ids.as_slice() {
        [] => None,
        [skill_id] => Some(*skill_id),
        _ => return Err(AppError::InvalidRequest),
    };
    if let Some(skill_id) = skill_id {
        let seed = seed_at(now_ms)?;
        let game = config::get();
        let unlocked = weekwalk_v2::unlocked_layer_ids(db, player_id).await?;
        let available = seed
            .layers
            .iter()
            .filter(|layer| unlocked.contains(&layer.layer_id))
            .filter_map(|layer| game.weekwalk_ver2.get(layer.layer_id))
            .max_by_key(|layer| layer.layer)
            .ok_or(AppError::InvalidRequest)?
            .choose_skill_num;
        let time = game
            .weekwalk_ver2_time
            .iter()
            .find(|time| time.time_id == seed.time_id)
            .ok_or(AppError::InvalidRequest)?;
        let allowed = time
            .optional_skills
            .split('#')
            .take(usize::try_from(available).map_err(|_| AppError::InvalidRequest)?)
            .map(|id| id.parse::<i32>().map_err(|_| AppError::InvalidRequest))
            .collect::<Result<Vec<_>, _>>()?;
        if !allowed.contains(&skill_id) || game.weekwalk_ver2_skill.get(skill_id).is_none() {
            return Err(AppError::InvalidRequest);
        }
    }
    weekwalk_v2::replace_snapshot_skills(db, player_id, no, &skill_ids).await?;
    Ok(WeekwalkVer2ChooseSkillReply {
        no: Some(no),
        skill_ids,
    })
}

async fn reset_layer_at(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    battle_id: Option<i32>,
    now_ms: i64,
) -> Result<WeekwalkVer2ResetLayerReply, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    if !weekwalk_v2::reset_layer(db, player_id, layer_id, battle_id).await? {
        return Err(AppError::InvalidRequest);
    }
    let layer_info = weekwalk_v2::get_layer_info(db, player_id, layer_id)
        .await?
        .ok_or(AppError::InvalidRequest)?;
    Ok(WeekwalkVer2ResetLayerReply {
        layer_info: Some(layer_info),
    })
}

async fn settle_info_at(
    db: &SqlitePool,
    player_id: i64,
    now_ms: i64,
) -> Result<WeekwalkVer2GetSettleInfoReply, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    Ok(WeekwalkVer2GetSettleInfoReply {
        settle_info: Some(weekwalk_v2::get_settle_info(db, player_id).await?),
    })
}

async fn hero_recommend_at(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    now_ms: i64,
) -> Result<WeekwalkVer2HeroRecommendReply, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    if weekwalk_v2::get_layer_info(db, player_id, layer_id)
        .await?
        .is_none()
    {
        return Err(AppError::InvalidRequest);
    }
    Ok(WeekwalkVer2HeroRecommendReply {
        racommends: Vec::new(),
    })
}

async fn prepare_battle_at(
    db: &SqlitePool,
    player_id: i64,
    layer_id: i32,
    element_id: i32,
    choose_skill_ids: Vec<i32>,
    now_ms: i64,
) -> Result<WeekwalkV2BattleContext, AppError> {
    ensure_at(db, player_id, now_ms).await?;
    let selection = weekwalk_v2::select_battle(db, player_id, layer_id, element_id)
        .await?
        .ok_or(AppError::InvalidRequest)?;
    let seed = seed_at(now_ms)?;
    let game = config::get();
    let time = game
        .weekwalk_ver2_time
        .iter()
        .find(|time| time.time_id == seed.time_id)
        .ok_or(AppError::InvalidRequest)?;
    let skill_id = match choose_skill_ids.as_slice() {
        [] => None,
        [skill_id] => Some(*skill_id),
        _ => return Err(AppError::InvalidRequest),
    };
    let mut choose_skill_rules = Vec::new();
    if let Some(skill_id) = skill_id {
        let unlocked = weekwalk_v2::unlocked_layer_ids(db, player_id).await?;
        let available = seed
            .layers
            .iter()
            .filter(|layer| unlocked.contains(&layer.layer_id))
            .filter_map(|layer| game.weekwalk_ver2.get(layer.layer_id))
            .max_by_key(|layer| layer.layer)
            .ok_or(AppError::InvalidRequest)?
            .choose_skill_num;
        let allowed = time
            .optional_skills
            .split('#')
            .take(usize::try_from(available).map_err(|_| AppError::InvalidRequest)?)
            .map(|id| id.parse::<i32>().map_err(|_| AppError::InvalidRequest))
            .collect::<Result<Vec<_>, _>>()?;
        let skill = game
            .weekwalk_ver2_skill
            .get(skill_id)
            .ok_or(AppError::InvalidRequest)?;
        if !allowed.contains(&skill_id) {
            return Err(AppError::InvalidRequest);
        }
        choose_skill_rules.extend(
            skill
                .rules
                .split('|')
                .map(str::trim)
                .filter(|rule| !rule.is_empty())
                .map(ToOwned::to_owned),
        );
    }

    let raw_default = if selection.battle_index == 2 {
        &time.rule_rear
    } else {
        &time.rule_front
    };
    let default_rules = raw_default
        .split('|')
        .map(str::trim)
        .filter(|rule| !rule.is_empty())
        .map(ToOwned::to_owned)
        .collect();

    Ok(WeekwalkV2BattleContext {
        layer_id: selection.layer_id,
        element_id: selection.element_id,
        battle_id: selection.battle_id,
        fight_type: selection.battle_index,
        choose_skill_ids,
        default_rules,
        choose_skill_rules,
    })
}

#[allow(clippy::too_many_arguments)]
async fn complete_battle_at(
    db: &SqlitePool,
    player_id: i64,
    context: &WeekwalkV2BattleContext,
    fight_id: i64,
    used_hero_ids: &[i32],
    finished_task_ids: &[i32],
    hero_stats: &[WeekwalkV2HeroBattleStat],
    now_ms: i64,
) -> Result<WeekwalkV2BattleSettlement, AppError> {
    let seed = seed_at(now_ms)?;
    let layer_index = seed
        .layers
        .iter()
        .position(|layer| layer.layer_id == context.layer_id)
        .ok_or(AppError::InvalidRequest)?;
    let layer = &seed.layers[layer_index];
    let reveal_element_id = layer
        .battles
        .iter()
        .skip_while(|battle| battle.element_id != context.element_id)
        .nth(1)
        .filter(|battle| !battle.visible)
        .map(|battle| battle.element_id);
    let next_layer_id = seed.layers.get(layer_index + 1).map(|next| next.layer_id);

    let cups = evaluate_cups(context.layer_id, context.fight_type, finished_task_ids);
    let Some(result) = weekwalk_v2::complete_battle(
        db,
        player_id,
        WeekwalkV2BattleCompletion {
            layer_id: context.layer_id,
            element_id: context.element_id,
            battle_id: context.battle_id,
            fight_id,
            hero_ids: used_hero_ids,
            skill_ids: &context.choose_skill_ids,
            cups: &cups,
            hero_stats,
            reveal_element_id,
            next_layer_id,
        },
    )
    .await?
    else {
        return Err(AppError::InvalidRequest);
    };

    let info = weekwalk_v2::get_weekwalk_v2_info(db, player_id).await?;
    let settle_info_update = if result.season_all_pass {
        Some(WeekwalkVer2SettleInfoUpdatePush {
            settle_info: Some(weekwalk_v2::get_settle_info(db, player_id).await?),
        })
    } else {
        None
    };
    let cup_infos = cups
        .into_iter()
        .map(|(id, result)| WeekwalkVer2CupInfo {
            id: Some(id),
            result: Some(result),
        })
        .collect();

    Ok(WeekwalkV2BattleSettlement {
        fight_settle: WeekwalkVer2FightSettlePush {
            layer_id: Some(context.layer_id),
            battle_id: Some(context.battle_id),
            result: Some(1),
            cup_infos,
        },
        info_update: WeekwalkVer2InfoUpdatePush { info: Some(info) },
        settle_info_update,
        task_updates: result.task_updates,
    })
}

async fn ensure_at(db: &SqlitePool, player_id: i64, now_ms: i64) -> Result<(), AppError> {
    let seed = seed_at(now_ms)?;
    if !weekwalk_v2::ensure_weekwalk_v2_state(db, player_id, &seed).await? {
        return Err(AppError::WeekwalkV2Inactive);
    }
    Ok(())
}

fn seed_at(now_ms: i64) -> Result<WeekwalkV2Seed, AppError> {
    let schedule = common::config()
        .weekwalk_v2
        .schedule
        .iter()
        .filter(|schedule| schedule.start_time <= now_ms && now_ms <= schedule.end_time)
        .max_by_key(|schedule| schedule.start_time)
        .ok_or(AppError::WeekwalkV2Inactive)?;
    let game = config::get();
    let time = game
        .weekwalk_ver2_time
        .iter()
        .find(|time| time.time_id == schedule.time_id)
        .ok_or_else(|| AppError::Custom("Weekwalk v2 schedule has no time config".into()))?;
    let mut layer_configs = game
        .weekwalk_ver2
        .iter()
        .filter(|layer| layer.issue_id == time.issue_id)
        .collect::<Vec<_>>();
    layer_configs.sort_by_key(|layer| layer.layer);
    if layer_configs.len() != schedule.layers.len() {
        return Err(AppError::Custom(
            "Weekwalk v2 schedule layer count does not match game config".into(),
        ));
    }

    let mut layers = Vec::with_capacity(layer_configs.len());
    for layer in layer_configs {
        let mapped = schedule
            .layers
            .iter()
            .find(|mapped| mapped.layer_id == layer.id)
            .ok_or_else(|| AppError::Custom("Weekwalk v2 layer has no element mapping".into()))?;
        let front = game
            .weekwalk_ver2_element
            .get(mapped.front_element_id)
            .filter(|element| element.round_id == 1)
            .ok_or_else(|| AppError::Custom("invalid Weekwalk v2 front element".into()))?;
        let rear = game
            .weekwalk_ver2_element
            .get(mapped.rear_element_id)
            .filter(|element| element.round_id == 2)
            .ok_or_else(|| AppError::Custom("invalid Weekwalk v2 rear element".into()))?;
        layers.push(WeekwalkV2LayerSeed {
            layer_id: layer.id,
            scene_id: layer.scene_id,
            unlock: layer.pre_id == 0,
            battles: vec![
                WeekwalkV2BattleSeed {
                    battle_id: layer.fight_id_front,
                    element_id: front.id,
                    index: front.round_id,
                    visible: true,
                },
                WeekwalkV2BattleSeed {
                    battle_id: layer.fight_id_rear,
                    element_id: rear.id,
                    index: rear.round_id,
                    visible: false,
                },
            ],
        });
    }

    let previous = game
        .weekwalk_ver2_time
        .iter()
        .filter(|candidate| candidate.time_id < time.time_id)
        .max_by_key(|candidate| candidate.time_id);
    let previous_layer_ids = previous
        .map(|previous| {
            let mut ids = game
                .weekwalk_ver2
                .iter()
                .filter(|layer| layer.issue_id == previous.issue_id)
                .map(|layer| (layer.layer, layer.id))
                .collect::<Vec<_>>();
            ids.sort_unstable();
            ids.into_iter().map(|(_, id)| id).collect()
        })
        .unwrap_or_default();

    Ok(WeekwalkV2Seed {
        time_id: schedule.time_id,
        start_time: schedule.start_time,
        end_time: schedule.end_time,
        pop_rule: schedule.pop_rule,
        layers,
        previous_time_id: previous.map(|time| time.time_id),
        previous_layer_ids,
    })
}
