use super::*;
use rand::Rng;

pub fn parse(value: &str) -> RewardSet {
    let mut rewards = RewardSet::default();

    for part in value.split('|').filter(|part| !part.is_empty()) {
        let fields = part
            .split('#')
            .filter_map(|field| field.parse::<i32>().ok())
            .collect::<Vec<_>>();
        if fields.len() != 3 {
            continue;
        }

        match RewardMaterialType::from_i32(fields[0]) {
            Some(RewardMaterialType::Exp) => {
                rewards.player_exp = rewards.player_exp.saturating_add(fields[2]);
            }
            Some(RewardMaterialType::Item) => rewards.items.push((fields[1] as u32, fields[2])),
            Some(RewardMaterialType::Currency) => rewards.currencies.push((fields[1], fields[2])),
            Some(RewardMaterialType::BlockPackage) => {
                rewards.block_packages.push((fields[1], fields[2]));
            }
            Some(RewardMaterialType::Hero) => rewards.heroes.push((fields[1], fields[2])),
            Some(RewardMaterialType::HeroSkin) => rewards.skins.push((fields[1], fields[2])),
            Some(RewardMaterialType::PlayerCloth) => {
                rewards.player_cloths.push((fields[1], fields[2]));
            }
            Some(RewardMaterialType::PlayerClothExp) => {
                rewards.player_cloth_exp.push((fields[1], fields[2]));
            }
            Some(RewardMaterialType::Equip) => rewards.equips.push((fields[1], fields[2])),
            Some(RewardMaterialType::PowerPotion) => {
                rewards.power_items.push((fields[1], fields[2]));
            }
            Some(RewardMaterialType::Building) => {
                rewards.room_buildings.push((fields[1], fields[2]))
            }
            Some(RewardMaterialType::SpecialBlock) => {
                rewards.special_blocks.push((fields[1], fields[2]))
            }
            Some(RewardMaterialType::Antique) => rewards.antiques.push((fields[1], fields[2])),
            Some(RewardMaterialType::NewInsight) => {
                rewards.insight_items.push((fields[1], fields[2]));
            }
            Some(RewardMaterialType::SpecialExpiredItem) => {
                rewards.expire_items.push((fields[1], fields[2]));
            }
            Some(RewardMaterialType::TalentItem) => {
                rewards.talent_items.push((fields[1], fields[2]));
            }
            Some(RewardMaterialType::Bp) => rewards.bp_scores.push((fields[1], fields[2])),
            Some(_) | None => {}
        }
    }

    rewards
}

pub fn parse_strict(value: &str) -> Result<RewardSet, AppError> {
    if value.is_empty() {
        return Ok(RewardSet::default());
    }

    for part in value.split('|') {
        if part.is_empty() {
            return Err(AppError::InvalidRequest);
        }
        let fields = part
            .split('#')
            .map(str::parse::<i32>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| AppError::InvalidRequest)?;
        if fields.len() != 3
            || fields[1] < 0
            || fields[2] < 0
            || !matches!(
                RewardMaterialType::from_i32(fields[0]),
                Some(
                    RewardMaterialType::Exp
                        | RewardMaterialType::Item
                        | RewardMaterialType::Currency
                        | RewardMaterialType::BlockPackage
                        | RewardMaterialType::Hero
                        | RewardMaterialType::HeroSkin
                        | RewardMaterialType::PlayerCloth
                        | RewardMaterialType::PlayerClothExp
                        | RewardMaterialType::Equip
                        | RewardMaterialType::PowerPotion
                        | RewardMaterialType::Building
                        | RewardMaterialType::SpecialBlock
                        | RewardMaterialType::Antique
                        | RewardMaterialType::NewInsight
                        | RewardMaterialType::SpecialExpiredItem
                        | RewardMaterialType::TalentItem
                        | RewardMaterialType::Bp
                )
            )
        {
            return Err(AppError::InvalidRequest);
        }
    }

    Ok(parse(value))
}

pub fn parse_reward_id(reward_id: i32) -> RewardSet {
    parse_reward_id_with_cost(reward_id, 0)
}

pub fn parse_fixed_reward(reward_id: i32, cost: i32) -> RewardSet {
    let tables = config::configs::get();
    let mut rewards = RewardSet::default();
    let Some(row) = tables.reward(reward_id) else {
        return rewards;
    };
    for group_ref in groups(row).into_iter().filter(|group| !group.is_empty()) {
        match group_ref.split_once(':') {
            Some((group, "NORMAL")) => {
                for row in tables.reward_group(group) {
                    collect_reward_group_row(&mut rewards, row, cost);
                }
            }
            Some((_, "RANDOM" | "WEIGHT")) => {}
            _ => tracing::warn!(
                reward_id,
                group = group_ref,
                "Unsupported reward group in guaranteed payout"
            ),
        }
    }
    rewards
}

fn groups(row: &config::reward::Reward) -> [&str; 8] {
    [
        &row.reward_group1,
        &row.reward_group2,
        &row.reward_group3,
        &row.reward_group4,
        &row.reward_group5,
        &row.reward_group6,
        &row.reward_group7,
        &row.reward_group8,
    ]
}

fn parse_reward_id_with_cost(reward_id: i32, cost: i32) -> RewardSet {
    let Some(row) = config::configs::get().reward(reward_id) else {
        return RewardSet::default();
    };

    let mut rewards = RewardSet::default();
    for group in groups(row) {
        collect_reward_group(&mut rewards, group, cost);
    }

    rewards
}

pub fn parse_bonus(bonus_id: i32) -> RewardSet {
    parse_bonus_with_cost(bonus_id, 0)
}

pub fn parse_bonus_with_cost(bonus_id: i32, cost: i32) -> RewardSet {
    if bonus_id == 0 {
        return RewardSet::default();
    }

    let mut rewards = parse_reward_id_with_cost(bonus_id, cost);
    collect_bonus_table_row(&mut rewards, bonus_id, cost);
    rewards
}

pub fn roll_reward_id(reward_id: i32, cost: i32) -> RewardSet {
    let mut rng = rand::rng();
    roll_reward_id_with_rng(reward_id, cost, &mut rng)
}

pub fn roll_reward_id_with_rng(reward_id: i32, cost: i32, rng: &mut impl Rng) -> RewardSet {
    if reward_id == 0 {
        return RewardSet::default();
    }
    let Some(row) = config::configs::get().reward(reward_id) else {
        return RewardSet::default();
    };

    let mut rewards = RewardSet::default();
    for group in groups(row) {
        roll_reward_group(&mut rewards, group, cost, rng);
    }
    rewards
}

pub fn roll_bonus_with_cost(bonus_id: i32, cost: i32) -> RewardSet {
    let mut rng = rand::rng();
    roll_bonus_with_cost_with_rng(bonus_id, cost, &mut rng)
}

pub fn roll_bonus_with_cost_with_rng(bonus_id: i32, cost: i32, rng: &mut impl Rng) -> RewardSet {
    if bonus_id == 0 {
        return RewardSet::default();
    }

    let mut rewards = roll_reward_id_with_rng(bonus_id, cost, rng);
    collect_bonus_table_row(&mut rewards, bonus_id, cost);
    rewards
}

fn collect_bonus_table_row(rewards: &mut RewardSet, bonus_id: i32, cost: i32) {
    if let Some(bonus) = config::configs::get().bonus.get(bonus_id) {
        rewards.extend(parse(&bonus.fix_bonus));
        rewards.player_exp = rewards
            .player_exp
            .saturating_add(reward_count(&bonus.player_exp, cost).unwrap_or_default());
        if let Some(score) = reward_count(&bonus.score, cost).filter(|score| *score > 0) {
            rewards.currencies.push((3, score));
        }
    }
}

fn roll_reward_group(rewards: &mut RewardSet, group_ref: &str, cost: i32, rng: &mut impl Rng) {
    if group_ref.is_empty() {
        return;
    }

    let mut parts = group_ref.split(':');
    let Some(group) = parts.next().filter(|group| !group.is_empty()) else {
        return;
    };
    let mode = parts.next().unwrap_or("NORMAL");

    let rows: Vec<_> = config::configs::get().reward_group(group).collect();
    if rows.is_empty() {
        return;
    }

    match mode {
        "NORMAL" => {
            for row in rows {
                collect_reward_group_row(rewards, row, cost);
            }
        }
        "WEIGHT" => {
            let non_zero_total: u32 = rows
                .iter()
                .filter(|row| reward_count(&row.count, cost).unwrap_or_default() > 0)
                .map(|row| label_weight(&row.label))
                .sum();
            let zero_count = rows
                .iter()
                .filter(|row| reward_count(&row.count, cost).unwrap_or_default() <= 0)
                .count() as u32;
            let zero_row_weight = if zero_count > 0 && non_zero_total > 0 {
                ((non_zero_total.saturating_mul(35) / 65).max(1) / zero_count).max(1)
            } else {
                0
            };

            let total_weight: u32 = rows
                .iter()
                .map(|row| {
                    if reward_count(&row.count, cost).unwrap_or_default() <= 0 {
                        zero_row_weight
                    } else {
                        label_weight(&row.label)
                    }
                })
                .sum();
            if total_weight == 0 {
                return;
            }
            let mut roll = rng.random_range(0..total_weight);
            for row in rows {
                let w = if reward_count(&row.count, cost).unwrap_or_default() <= 0 {
                    zero_row_weight
                } else {
                    label_weight(&row.label)
                };
                if roll < w {
                    collect_reward_group_row(rewards, row, cost);
                    break;
                }
                roll -= w;
            }
        }
        "RANDOM" => {
            for row in rows {
                let chance = label_random_chance(&row.label);
                if rng.random_range(0..100) < chance {
                    collect_reward_group_row(rewards, row, cost);
                }
            }
        }
        _ => {}
    }
}

fn label_weight(label: &str) -> u32 {
    match label {
        "guding" => 100,
        "dagailv" => 60,
        "gailv" => 40,
        "jixiaogailv" => 12,
        _ => 40,
    }
}

fn label_random_chance(label: &str) -> u32 {
    match label {
        "guding" => 100,
        "dagailv" => 60,
        "gailv" => 35,
        "jixiaogailv" => 12,
        _ => 35,
    }
}

pub fn hero_duplicate_rewards(hero_id: i32, duplicate_count: i32) -> Result<RewardSet, AppError> {
    let hero = config::configs::get()
        .character
        .get(hero_id)
        .ok_or(AppError::InvalidRequest)?;

    Ok(parse(if duplicate_count > 5 {
        &hero.duplicate_item2
    } else {
        &hero.duplicate_item
    }))
}

fn collect_reward_group(rewards: &mut RewardSet, group_ref: &str, cost: i32) {
    if group_ref.is_empty() {
        return;
    }

    let mut parts = group_ref.split(':');
    let Some(group) = parts.next().filter(|group| !group.is_empty()) else {
        return;
    };
    let mode = parts.next().unwrap_or("NORMAL");

    let rows = config::configs::get().reward_group(group);
    match mode {
        "NORMAL" => {
            for row in rows {
                collect_reward_group_row(rewards, row, cost);
            }
        }
        "WEIGHT" => {
            if let Some(row) = rows.into_iter().next() {
                collect_reward_group_row(rewards, row, cost);
            }
        }
        _ => {}
    }
}

fn collect_reward_group_row(
    rewards: &mut RewardSet,
    row: &config::reward_group::RewardGroup,
    cost: i32,
) {
    let Some(count) = reward_count(&row.count, cost) else {
        return;
    };
    if count <= 0 {
        return;
    }

    match RewardMaterialType::from_i32(row.material_type) {
        Some(RewardMaterialType::Exp) => {
            rewards.player_exp = rewards.player_exp.saturating_add(count);
        }
        Some(RewardMaterialType::Item) => rewards.items.push((row.material_id as u32, count)),
        Some(RewardMaterialType::Currency) => rewards.currencies.push((row.material_id, count)),
        Some(RewardMaterialType::BlockPackage) => {
            rewards.block_packages.push((row.material_id, count));
        }
        Some(RewardMaterialType::Hero) => rewards.heroes.push((row.material_id, count)),
        Some(RewardMaterialType::HeroSkin) => rewards.skins.push((row.material_id, count)),
        Some(RewardMaterialType::PlayerCloth) => {
            rewards.player_cloths.push((row.material_id, count));
        }
        Some(RewardMaterialType::PlayerClothExp) => {
            rewards.player_cloth_exp.push((row.material_id, count));
        }
        Some(RewardMaterialType::Equip) => rewards.equips.push((row.material_id, count)),
        Some(RewardMaterialType::PowerPotion) => rewards.power_items.push((row.material_id, count)),
        Some(RewardMaterialType::Building) => rewards.room_buildings.push((row.material_id, count)),
        Some(RewardMaterialType::SpecialBlock) => {
            rewards.special_blocks.push((row.material_id, count))
        }
        Some(RewardMaterialType::Antique) => rewards.antiques.push((row.material_id, count)),
        Some(RewardMaterialType::NewInsight) => {
            rewards.insight_items.push((row.material_id, count));
        }
        Some(RewardMaterialType::SpecialExpiredItem) => {
            rewards.expire_items.push((row.material_id, count));
        }
        Some(RewardMaterialType::TalentItem) => {
            rewards.talent_items.push((row.material_id, count));
        }
        Some(RewardMaterialType::Bp) => rewards.bp_scores.push((row.material_id, count)),
        Some(_) | None => {}
    }
}

fn reward_count(value: &str, cost: i32) -> Option<i32> {
    value.parse().ok().or_else(|| {
        value
            .strip_suffix("*cost")
            .and_then(|factor| factor.parse::<i32>().ok())
            .map(|factor| factor.saturating_mul(cost))
    })
}
