use super::*;

struct DestinyStoneItemEffect {
    target_rank: i32,
    target_level: i32,
    ignored_stones: Vec<i32>,
    allowed_heroes: Vec<i32>,
}

impl DestinyStoneItemEffect {
    fn parse(effect: &str) -> Result<Self, AppError> {
        let mut segments = effect.split('|');
        let rank_level = segments.next().ok_or(AppError::InvalidRequest)?;
        let (rank, level) = rank_level.split_once('#').ok_or(AppError::InvalidRequest)?;
        let target_rank = rank.parse::<i32>().map_err(|_| AppError::InvalidRequest)?;
        let target_level = level.parse::<i32>().map_err(|_| AppError::InvalidRequest)?;
        if target_rank <= 0 || target_level <= 0 {
            return Err(AppError::InvalidRequest);
        }
        let parse_ids = |segment: Option<&str>| {
            segment
                .unwrap_or_default()
                .split('#')
                .filter(|part| !part.is_empty())
                .filter_map(|part| part.parse::<i32>().ok())
                .collect::<Vec<_>>()
        };
        let ignored_stones = parse_ids(segments.next());
        let allowed_heroes = parse_ids(segments.next());
        Ok(Self {
            target_rank,
            target_level,
            ignored_stones,
            allowed_heroes,
        })
    }
}

pub(super) async fn use_destiny_stone_item(
    db: &SqlitePool,
    player_id: i64,
    item_id: u32,
    target_stone_id: u64,
    effect: &str,
) -> Result<i32, AppError> {
    let parsed = DestinyStoneItemEffect::parse(effect)?;
    let stone_id = i32::try_from(target_stone_id).map_err(|_| AppError::InvalidRequest)?;
    if stone_id <= 0 || parsed.ignored_stones.contains(&stone_id) {
        return Err(AppError::InvalidRequest);
    }

    let tables = config::configs::get();
    let destiny = tables
        .character_destiny
        .iter()
        .find(|row| crate::hero::destiny_stones(row.hero_id).contains(&stone_id))
        .ok_or(AppError::InvalidRequest)?;
    let hero_id = destiny.hero_id;
    if !parsed.allowed_heroes.is_empty() && !parsed.allowed_heroes.contains(&hero_id) {
        return Err(AppError::InvalidRequest);
    }
    if tables
        .character_destiny_slot(destiny.slots_id, parsed.target_rank, parsed.target_level)
        .is_none()
    {
        return Err(AppError::InvalidRequest);
    }

    let heroes = UserHeroModel::new(player_id, db.clone());
    let current = heroes.get(hero_id).await?;
    if !crate::hero::destiny_available(hero_id, current.record.rank, current.record.level) {
        return Err(AppError::InvalidRequest);
    }
    let already_maxed = (current.record.destiny_rank, current.record.destiny_level)
        >= (parsed.target_rank, parsed.target_level);
    let stone_unlocked = current.destiny_stone_unlocks.contains(&stone_id);
    if already_maxed && stone_unlocked {
        return Err(AppError::InvalidRequest);
    }

    let mut tx = db.begin().await?;
    let cost = reward::RewardSet {
        items: vec![(item_id, 1)],
        ..Default::default()
    };
    reward::consume(&mut tx, player_id, &cost).await?;
    if !already_maxed
        && !heroes
            .update_destiny_progress_in_transaction(
                &mut tx,
                hero_id,
                current.record.destiny_rank,
                current.record.destiny_level,
                parsed.target_rank,
                parsed.target_level,
            )
            .await?
    {
        return Err(AppError::InvalidRequest);
    }
    if !stone_unlocked {
        heroes
            .unlock_destiny_stone_in_transaction(&mut tx, hero_id, stone_id)
            .await?;
    }
    if current.record.destiny_stone == 0 {
        heroes
            .set_destiny_stone_in_transaction(&mut tx, hero_id, stone_id)
            .await?;
    }
    tx.commit().await?;

    Ok(hero_id)
}

pub(super) async fn convert_maxed_destiny_stone_item(
    db: &SqlitePool,
    player_id: i64,
    item_id: u32,
    effect: &str,
) -> Result<(reward::AppliedRewards, Vec<u32>, Vec<(u32, u32, i32)>), AppError> {
    let parsed = DestinyStoneItemEffect::parse(effect)?;
    if parsed.allowed_heroes.is_empty() {
        return Err(AppError::InvalidRequest);
    }

    let tables = config::configs::get();
    let replacement_item_id = tables
        .item
        .iter()
        .find(|row| {
            row.sub_type == ItemSubType::DestinyStone as i32 && row.expire_time.trim().is_empty()
        })
        .map(|row| row.id as u32)
        .ok_or(AppError::InvalidRequest)?;

    let heroes = UserHeroModel::new(player_id, db.clone());
    for &hero_id in &parsed.allowed_heroes {
        let current = heroes.get(hero_id).await?;
        let slot_maxed = (current.record.destiny_rank, current.record.destiny_level)
            >= (parsed.target_rank, parsed.target_level);
        if !slot_maxed {
            return Err(AppError::InvalidRequest);
        }
        let all_stones_unlocked = crate::hero::destiny_stones(hero_id)
            .into_iter()
            .filter(|stone_id| !parsed.ignored_stones.contains(stone_id))
            .all(|stone_id| current.destiny_stone_unlocks.contains(&stone_id));
        if !all_stones_unlocked {
            return Err(AppError::InvalidRequest);
        }
    }

    let cost = reward::RewardSet {
        items: vec![(item_id, 1)],
        ..Default::default()
    };
    let rewards = reward::RewardSet {
        items: vec![(replacement_item_id, 1)],
        ..Default::default()
    };
    let material_changes = rewards.material_changes();
    let mut tx = db.begin().await?;
    let consumed = reward::consume(&mut tx, player_id, &cost).await?;
    let changed = reward::apply_in_transaction(&mut tx, db, player_id, rewards).await?;
    tx.commit().await?;

    Ok((changed, consumed.item_ids, material_changes))
}

pub(super) async fn use_equipment_level_item(
    db: &SqlitePool,
    player_id: i64,
    item_id: u32,
    target_uid: i64,
    effect: &str,
) -> Result<(), AppError> {
    let tables = config::configs::get();
    let equip = equipment_db::get_equipment_by_uid(db, player_id, target_uid)
        .await
        .map_err(|_| AppError::InvalidRequest)?;
    if equip.count <= 0 {
        return Err(AppError::InvalidRequest);
    }
    let equip_config = tables
        .equip
        .get(equip.equip_id)
        .ok_or(AppError::InvalidRequest)?;
    if !equipment_level_item_allows(effect, equip_config) {
        return Err(AppError::InvalidRequest);
    }
    let (max_break, max_level) = tables
        .max_equip_progression(equip_config.rare)
        .map(|row| (row.break_level, row.level))
        .ok_or(AppError::InvalidRequest)?;
    if equip.level >= max_level && equip.break_lv >= max_break {
        return Err(AppError::InvalidRequest);
    }

    if !equipment_db::consume_item_and_max_equipment(
        db, player_id, item_id, target_uid, max_level, max_break,
    )
    .await?
    {
        return Err(AppError::InsufficientItems);
    }
    Ok(())
}

fn equipment_level_item_allows(effect: &str, equip: &config::equip::Equip) -> bool {
    let mut parts = effect.split('|');
    match parts
        .next()
        .and_then(|part| part.parse::<i32>().ok())
        .and_then(EquipmentLevelEffectType::from_id)
    {
        Some(EquipmentLevelEffectType::All) => {
            let rare = parts
                .next()
                .and_then(|part| part.split('#').next())
                .and_then(|part| part.parse::<i32>().ok())
                .unwrap_or(5);
            equip.rare == rare && equip.is_exp_equip == 0 && equip.is_sp_refine == 0
        }
        Some(EquipmentLevelEffectType::Specify) => {
            parts.any(|part| part.parse::<i32>().ok() == Some(equip.id))
        }
        _ => false,
    }
}

pub(super) fn target_item_rewards(effect: &str, target_id: i32) -> Option<reward::RewardSet> {
    let reward_segments = effect
        .split('|')
        .map(reward::parse)
        .filter(|rewards| !rewards.is_empty())
        .collect::<Vec<_>>();
    if !reward_segments.is_empty() {
        return reward_segments
            .into_iter()
            .find(|rewards| reward_has_id(rewards, target_id))
            .or_else(|| {
                effect
                    .split('|')
                    .nth(target_id as usize)
                    .map(reward::parse)
                    .filter(|rewards| !rewards.is_empty())
            });
    }

    if target_id > 0
        && effect_ids(effect).contains(&target_id)
        && config::configs::get().character.get(target_id).is_some()
    {
        let mut selected = reward::RewardSet::default();
        selected.heroes.push((target_id, 1));
        return Some(selected);
    }

    None
}

fn reward_has_id(rewards: &reward::RewardSet, target_id: i32) -> bool {
    rewards.items.iter().any(|(id, _)| *id == target_id as u32)
        || rewards.currencies.iter().any(|(id, _)| *id == target_id)
        || rewards
            .block_packages
            .iter()
            .any(|(id, _)| *id == target_id)
        || rewards.heroes.iter().any(|(id, _)| *id == target_id)
        || rewards.skins.iter().any(|(id, _)| *id == target_id)
        || rewards.equips.iter().any(|(id, _)| *id == target_id)
        || rewards.power_items.iter().any(|(id, _)| *id == target_id)
        || rewards
            .room_buildings
            .iter()
            .any(|(id, _)| *id == target_id)
        || rewards
            .special_blocks
            .iter()
            .any(|(id, _)| *id == target_id)
        || rewards.antiques.iter().any(|(id, _)| *id == target_id)
        || rewards.insight_items.iter().any(|(id, _)| *id == target_id)
        || rewards.bp_scores.iter().any(|(id, _)| *id == target_id)
}

fn effect_ids(effect: &str) -> Vec<i32> {
    effect
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}
