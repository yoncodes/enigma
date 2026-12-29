use super::*;

pub(super) async fn use_items(
    db: &SqlitePool,
    player_id: i64,
    entries: Vec<M2qEntry>,
    target_id: Option<u64>,
) -> Result<UseItemsOutcome, AppError> {
    if entries.len() == 1 {
        let entry = &entries[0];
        let item_id = entry.material_id.ok_or(AppError::InvalidRequest)?;
        let quantity = entry.quantity.unwrap_or(1);
        let item = config::configs::get()
            .item
            .get(item_id as i32)
            .ok_or(AppError::InvalidRequest)?;
        if matches!(
            item.sub_type,
            sub_type
                if sub_type == ItemSubType::DestinyStone as i32
                    || sub_type == ItemSubType::NewDestinyStone as i32
        ) {
            if quantity != 1 {
                return Err(AppError::InvalidRequest);
            }
            if let Some(target_stone_id) = target_id.filter(|target_id| *target_id != 0) {
                let hero_id =
                    use_destiny_stone_item(db, player_id, item_id, target_stone_id, &item.effect)
                        .await?;
                let changed = reward::AppliedRewards {
                    hero_ids: vec![hero_id],
                    ..Default::default()
                };
                return Ok(UseItemsOutcome {
                    reply: UseItemReply {
                        entry: entries,
                        target_id,
                    },
                    changed,
                    consumed_items: vec![item_id],
                    material_changes: Vec::new(),
                    subtype_use_pushes: Vec::new(),
                });
            }
            if item.sub_type == ItemSubType::NewDestinyStone as i32 {
                let (changed, consumed_items, material_changes) =
                    convert_maxed_destiny_stone_item(db, player_id, item_id, &item.effect).await?;
                return Ok(UseItemsOutcome {
                    reply: UseItemReply {
                        entry: entries,
                        target_id,
                    },
                    changed,
                    consumed_items,
                    material_changes,
                    subtype_use_pushes: Vec::new(),
                });
            }
            return Err(AppError::InvalidRequest);
        }
        if let Some(target_uid) = target_id.filter(|target_id| *target_id != 0)
            && item.sub_type == ItemSubType::EquipmentLevelUp as i32
        {
            if quantity != 1 {
                return Err(AppError::InvalidRequest);
            }
            let target_uid = i64::try_from(target_uid).map_err(|_| AppError::InvalidRequest)?;
            use_equipment_level_item(db, player_id, item_id, target_uid, &item.effect).await?;
            let changed = reward::AppliedRewards {
                equip_uids: vec![target_uid],
                ..Default::default()
            };
            return Ok(UseItemsOutcome {
                reply: UseItemReply {
                    entry: entries,
                    target_id,
                },
                changed,
                consumed_items: vec![item_id],
                material_changes: Vec::new(),
                subtype_use_pushes: Vec::new(),
            });
        }
    } else if target_id.is_some_and(|target_id| target_id != 0) {
        for entry in &entries {
            let item_id = entry.material_id.ok_or(AppError::InvalidRequest)?;
            let item = config::configs::get()
                .item
                .get(item_id as i32)
                .ok_or(AppError::InvalidRequest)?;
            if matches!(
                item.sub_type,
                sub_type
                    if sub_type == ItemSubType::EquipmentLevelUp as i32
                        || sub_type == ItemSubType::DestinyStone as i32
                        || sub_type == ItemSubType::NewDestinyStone as i32
            ) {
                return Err(AppError::InvalidRequest);
            }
        }
    }

    let mut material_changes = Vec::new();
    let mut costs = reward::RewardSet::default();
    let mut rewards = reward::RewardSet::default();
    let mut subtype_use_pushes = Vec::new();

    for entry in &entries {
        let item_id = entry.material_id.ok_or(AppError::InvalidRequest)?;
        let quantity = entry.quantity.unwrap_or(1).max(1);
        let item = config::configs::get()
            .item
            .get(item_id as i32)
            .ok_or(AppError::InvalidRequest)?;
        let item_rewards = if item.sub_type == ItemSubType::SelfSelectSixInvite as i32
            || item.sub_type == ItemSubType::LifeCircleHeroInvite as i32
        {
            let (resolved, subtype_push) =
                resolve_hero_invite_rewards(db, player_id, item, quantity, target_id).await?;
            if let Some(subtype_push) = subtype_push {
                subtype_use_pushes.push(subtype_push);
            }
            resolved
        } else {
            item_rewards(item_id as i32, quantity, target_id)?
        };
        material_changes.extend(item_rewards.material_changes());
        costs.items.push((item_id, quantity));
        rewards.extend(item_rewards);
    }

    let mut tx = db.begin().await?;
    let consumed = reward::consume(&mut tx, player_id, &costs).await?;
    let changed = reward::apply_in_transaction(&mut tx, db, player_id, rewards).await?;
    tx.commit().await?;

    Ok(UseItemsOutcome {
        reply: UseItemReply {
            entry: entries,
            target_id,
        },
        changed,
        consumed_items: consumed.item_ids,
        material_changes,
        subtype_use_pushes,
    })
}

pub(super) async fn use_insight_item(
    db: &SqlitePool,
    player_id: i64,
    uid: i64,
    hero_id: i32,
) -> Result<(UseInsightItemReply, i32), AppError> {
    let item = items::get_insight_item_by_uid(db, player_id, uid)
        .await?
        .ok_or(AppError::InvalidRequest)?;
    let item_id = item.item_id;

    if item.quantity <= 0 || item.expire_time <= ServerTime::now_sec_i32() {
        return Err(AppError::InvalidRequest);
    }

    let config = config::configs::get()
        .insight_item
        .get(item_id)
        .ok_or(AppError::InvalidRequest)?;
    let target_rank = config.hero_rank + 1;
    let target_level = config
        .effect
        .split('#')
        .nth(1)
        .and_then(|level| level.parse().ok())
        .unwrap_or(1);

    let heroes = UserHeroModel::new(player_id, db.clone());
    let current = heroes.get(hero_id).await?;
    let character = config::configs::get()
        .character
        .get(hero_id)
        .ok_or(AppError::InvalidRequest)?;
    if current.record.rank >= target_rank
        || !config
            .hero_rares
            .split('#')
            .filter_map(|rare| rare.parse::<i32>().ok())
            .any(|rare| rare == character.rare + 1)
    {
        return Err(AppError::InvalidRequest);
    }
    if !heroes
        .apply_insight_item(InsightUpgrade {
            item_uid: uid,
            item_id,
            hero_id,
            current_rank: current.record.rank,
            current_level: current.record.level,
            target_rank,
            target_level,
        })
        .await?
    {
        return Err(AppError::InvalidRequest);
    }

    Ok((
        UseInsightItemReply {
            uid: Some(uid),
            hero_id: Some(hero_id),
        },
        item_id,
    ))
}

pub(super) async fn mark_read_sub_type21(
    db: &SqlitePool,
    player_id: i64,
    item_id: i32,
) -> Result<MarkReadSubType21Reply, AppError> {
    red_dots::hide_red_dot_infos(
        db,
        player_id,
        RedDotId::PlayerChangeBgItemNew.id(),
        vec![item_id],
    )
    .await?;

    Ok(MarkReadSubType21Reply {
        item_id: Some(item_id),
    })
}

pub(super) fn item_rewards(
    item_id: i32,
    quantity: i32,
    target_id: Option<u64>,
) -> Result<reward::RewardSet, AppError> {
    let item = config::configs::get()
        .item
        .get(item_id)
        .ok_or(AppError::InvalidRequest)?;

    if item.sub_type == ItemSubType::RandomGift as i32 {
        return random_gift_rewards(item, quantity);
    }

    let mut rewards = if item.sub_type == ItemSubType::CommonGift as i32
        || (item.sub_type == ItemSubType::EquipmentLevelUp as i32 && target_id == Some(0))
    {
        reward::parse(&item.effect)
    } else if item.sub_type == ItemSubType::OptionalGift as i32 {
        optional_gift_rewards(item, target_id)?
    } else if item.sub_type == ItemSubType::OptionalHeroGift as i32
        || item.sub_type == ItemSubType::SelfSelectSix as i32
    {
        let target_id = target_id
            .filter(|id| *id != 0)
            .and_then(|id| i32::try_from(id).ok())
            .ok_or(AppError::InvalidRequest)?;
        target_item_rewards(&item.effect, target_id).ok_or(AppError::InvalidRequest)?
    } else if item.sub_type == ItemSubType::SpecifiedGift as i32 {
        let target_id = target_id.ok_or(AppError::InvalidRequest)?;
        target_item_rewards(&item.effect, target_id as i32).ok_or(AppError::InvalidRequest)?
    } else if let Some(target_id) = target_id {
        if let Some(selected) = target_item_rewards(&item.effect, target_id as i32) {
            selected
        } else if target_id == 0 {
            reward::parse(&item.effect)
        } else {
            return Err(AppError::InvalidRequest);
        }
    } else {
        reward::parse(&item.effect)
    };

    item_effect::scale_reward_set(&mut rewards, quantity);

    if rewards.is_empty() {
        Err(AppError::InvalidRequest)
    } else {
        Ok(rewards)
    }
}
