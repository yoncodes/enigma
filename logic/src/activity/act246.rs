use super::*;
use config::activity246::Activity246;
use config::activity246_card::Activity246Card;
use config::activity246_reward::Activity246Reward;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use sonettobuf::{Act246CardInfo, Act246OpenedBlock, Act246ScratchReply, GetAct246InfoReply};

const GRAND_PRIZE_TYPE: i32 = 2;

pub struct Act246ScratchResult {
    pub reply: Act246ScratchReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

#[derive(Clone, Debug, Deserialize, Serialize, Eq, PartialEq)]
struct Act246BoardBlock {
    reward_id: i32,
    top_left_index: i32,
    bottom_right_index: i32,
    opened: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Act246CardState {
    unlocked: bool,
    blocks: Vec<Act246BoardBlock>,
}

fn activity_cards(
    activity_id: i32,
) -> Result<Vec<(&'static Activity246, &'static Activity246Card)>, AppError> {
    let tables = config::configs::get();
    let mut rows = tables
        .activity246
        .iter()
        .filter(|row| row.activity_id == activity_id)
        .filter_map(|row| {
            tables
                .activity246_card
                .iter()
                .find(|card| card.card_id == row.card_id)
                .map(|card| (row, card))
        })
        .collect::<Vec<_>>();
    rows.sort_by_key(|(row, _)| row.card_id);
    if rows.is_empty() {
        return Err(AppError::InvalidRequest);
    }
    Ok(rows)
}

fn reward_config(reward_id: i32) -> Result<&'static Activity246Reward, AppError> {
    config::configs::get()
        .activity246_reward
        .iter()
        .find(|row| row.reward_id == reward_id)
        .ok_or(AppError::InvalidRequest)
}

fn parse_card_reward_pool(card: &Activity246Card) -> Result<(Vec<i32>, Vec<i32>), AppError> {
    let mut large = Vec::new();
    let mut single = Vec::new();
    for entry in card.reward.split('|').filter(|entry| !entry.is_empty()) {
        let (id_str, count_str) = entry.split_once('#').ok_or(AppError::InvalidRequest)?;
        let reward_id = id_str
            .parse::<i32>()
            .map_err(|_| AppError::InvalidRequest)?;
        let count = count_str
            .parse::<usize>()
            .map_err(|_| AppError::InvalidRequest)?;
        let cfg = reward_config(reward_id)?;
        match cfg.area {
            4 => large.extend(std::iter::repeat_n(reward_id, count)),
            1 => single.extend(std::iter::repeat_n(reward_id, count)),
            _ => return Err(AppError::InvalidRequest),
        }
    }
    let total_cells = usize::try_from(card.row.max(0))
        .ok()
        .zip(usize::try_from(card.column.max(0)).ok())
        .and_then(|(r, c)| r.checked_mul(c))
        .ok_or(AppError::InvalidRequest)?;
    if large.len() * 4 + single.len() != total_cells || total_cells == 0 {
        return Err(AppError::InvalidRequest);
    }
    Ok((large, single))
}

fn generate_board(card: &Activity246Card) -> Result<Vec<Act246BoardBlock>, AppError> {
    let rows = card.row;
    let cols = card.column;
    if rows <= 0 || cols <= 0 {
        return Err(AppError::InvalidRequest);
    }
    let (mut large, mut single) = parse_card_reward_pool(card)?;
    let mut rng = rand::rng();
    large.shuffle(&mut rng);
    single.shuffle(&mut rng);

    let mut occupied = vec![false; (rows * cols) as usize];
    let mut blocks = Vec::with_capacity(large.len() + single.len());

    let mut anchors = Vec::new();
    for r in 0..(rows - 1) {
        for c in 0..(cols - 1) {
            anchors.push((r, c));
        }
    }
    anchors.shuffle(&mut rng);

    for reward_id in large {
        let Some((r, c)) = anchors.iter().copied().find(|&(r, c)| {
            let i0 = (r * cols + c) as usize;
            let i1 = (r * cols + c + 1) as usize;
            let i2 = ((r + 1) * cols + c) as usize;
            let i3 = ((r + 1) * cols + c + 1) as usize;
            !occupied[i0] && !occupied[i1] && !occupied[i2] && !occupied[i3]
        }) else {
            return Err(AppError::InvalidRequest);
        };
        for dr in 0..2 {
            for dc in 0..2 {
                occupied[((r + dr) * cols + (c + dc)) as usize] = true;
            }
        }
        blocks.push(Act246BoardBlock {
            reward_id,
            top_left_index: r * cols + c,
            bottom_right_index: (r + 1) * cols + (c + 1),
            opened: false,
        });
    }

    let mut empty_cells = occupied
        .into_iter()
        .enumerate()
        .filter_map(|(idx, used)| (!used).then_some(idx as i32))
        .collect::<Vec<_>>();
    if empty_cells.len() != single.len() {
        return Err(AppError::InvalidRequest);
    }
    empty_cells.shuffle(&mut rng);

    for (idx, reward_id) in empty_cells.into_iter().zip(single) {
        blocks.push(Act246BoardBlock {
            reward_id,
            top_left_index: idx,
            bottom_right_index: idx,
            opened: false,
        });
    }

    Ok(blocks)
}

fn block_covers_cell(block: &Act246BoardBlock, cols: i32, row: i32, col: i32) -> bool {
    let r1 = block.top_left_index / cols;
    let c1 = block.top_left_index % cols;
    let r2 = block.bottom_right_index / cols;
    let c2 = block.bottom_right_index % cols;
    row >= r1 && row <= r2 && col >= c1 && col <= c2
}

fn to_card_info(card_id: i32, state: &Act246CardState) -> Act246CardInfo {
    Act246CardInfo {
        card_id: Some(card_id),
        unlocked: Some(state.unlocked),
        opened_blocks: state
            .blocks
            .iter()
            .filter(|block| block.opened)
            .map(|block| Act246OpenedBlock {
                reward_id: Some(block.reward_id),
                top_left_index: Some(block.top_left_index),
                bottom_right_index: Some(block.bottom_right_index),
            })
            .collect(),
    }
}

async fn ensure_cards_in_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    player_id: i64,
    activity_id: i32,
    configs: &[(&'static Activity246, &'static Activity246Card)],
) -> Result<Vec<(i32, Act246CardState)>, AppError> {
    let existing = activity_state::get_in_transaction(
        tx,
        player_id,
        activity_id,
        ActivityStateKind::Act246Card,
    )
    .await?;

    let mut result = Vec::with_capacity(configs.len());
    for (idx, (act_cfg, card_cfg)) in configs.iter().enumerate() {
        let state = if let Some((_, _, ext)) = existing.get(&act_cfg.card_id) {
            serde_json::from_str::<Act246CardState>(ext)?
        } else {
            let state = Act246CardState {
                unlocked: idx == 0,
                blocks: generate_board(card_cfg)?,
            };
            let ext = serde_json::to_string(&state)?;
            activity_state::set_in_transaction(
                tx,
                player_id,
                activity_id,
                ActivityStateSet {
                    kind: ActivityStateKind::Act246Card,
                    entry_id: act_cfg.card_id,
                    state: i32::from(state.unlocked),
                    progress: 0,
                    ext: &ext,
                },
            )
            .await?;
            state
        };
        result.push((act_cfg.card_id, state));
    }

    Ok(result)
}

pub async fn act246_info(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
) -> Result<GetAct246InfoReply, AppError> {
    let configs = activity_cards(activity_id)?;
    let mut tx = db.begin().await?;
    let cards = ensure_cards_in_transaction(&mut tx, player_id, activity_id, &configs).await?;
    tx.commit().await?;

    Ok(GetAct246InfoReply {
        activity_id: Some(activity_id),
        card_infos: cards
            .iter()
            .map(|(card_id, state)| to_card_info(*card_id, state))
            .collect(),
    })
}

pub async fn act246_scratch(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    card_id: i32,
    index: i32,
) -> Result<Act246ScratchResult, AppError> {
    let configs = activity_cards(activity_id)?;
    let pos = configs
        .iter()
        .position(|(cfg, _)| cfg.card_id == card_id)
        .ok_or(AppError::InvalidRequest)?;
    let (act_cfg, card_cfg) = configs[pos];
    let rows = card_cfg.row;
    let cols = card_cfg.column;
    if index < 0 || index >= rows * cols {
        return Err(AppError::InvalidRequest);
    }
    let target_row = index / cols;
    let target_col = index % cols;

    let mut tx = db.begin().await?;
    let mut cards = ensure_cards_in_transaction(&mut tx, player_id, activity_id, &configs).await?;

    let (_, ref mut current_state) = cards[pos];
    if !current_state.unlocked {
        return Err(AppError::InvalidRequest);
    }

    let block_idx = current_state
        .blocks
        .iter()
        .position(|block| block_covers_cell(block, cols, target_row, target_col))
        .ok_or(AppError::InvalidRequest)?;
    if current_state.blocks[block_idx].opened {
        return Err(AppError::InvalidRequest);
    }

    let cost_set = reward::parse_strict(&act_cfg.cost)?;
    let consumed = reward::consume(&mut tx, player_id, &cost_set).await?;

    current_state.blocks[block_idx].opened = true;
    let reward_id = current_state.blocks[block_idx].reward_id;
    let reward_cfg = reward_config(reward_id)?;
    let mut granted_set = reward::parse(&reward_cfg.reward);

    if current_state.blocks.iter().all(|block| block.opened) && !card_cfg.final_reward.is_empty() {
        granted_set.extend(reward::parse(&card_cfg.final_reward));
    }

    let opened_count = current_state
        .blocks
        .iter()
        .filter(|block| block.opened)
        .count() as i32;
    let card_info = to_card_info(card_id, current_state);
    let current_ext = serde_json::to_string(current_state)?;
    activity_state::set_in_transaction(
        &mut tx,
        player_id,
        activity_id,
        ActivityStateSet {
            kind: ActivityStateKind::Act246Card,
            entry_id: card_id,
            state: 1,
            progress: opened_count,
            ext: &current_ext,
        },
    )
    .await?;

    let mut unlocked_card_id = None;
    if reward_cfg.r#type == GRAND_PRIZE_TYPE
        && let Some((next_card_id, next_state)) = cards.get_mut(pos + 1)
        && !next_state.unlocked
    {
        next_state.unlocked = true;
        unlocked_card_id = Some(*next_card_id);
        let next_ext = serde_json::to_string(next_state)?;
        activity_state::set_in_transaction(
            &mut tx,
            player_id,
            activity_id,
            ActivityStateSet {
                kind: ActivityStateKind::Act246Card,
                entry_id: *next_card_id,
                state: 1,
                progress: 0,
                ext: &next_ext,
            },
        )
        .await?;
    }

    let material_changes = granted_set.material_changes();
    let mut rewards = reward::apply_in_transaction(&mut tx, db, player_id, granted_set).await?;
    tx.commit().await?;

    rewards.item_ids.extend(consumed.item_ids);
    rewards.currency_ids.extend(consumed.currency_ids);

    Ok(Act246ScratchResult {
        reply: Act246ScratchReply {
            activity_id: Some(activity_id),
            card_id: Some(card_id),
            card: Some(card_info),
            reward_id: Some(reward_id),
            unlocked_card_id,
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
             VALUES (1, 'act246-test', 0, 0)",
        )
        .execute(&db)
        .await
        .unwrap();
        db
    }

    #[tokio::test]
    async fn act246_board_packing_and_scratch_unlocks_next_card() {
        let db = test_db().await;

        let info = act246_info(&db, 1, 14023).await.unwrap();
        assert_eq!(info.card_infos.len(), 2);
        assert_eq!(info.card_infos[0].card_id, Some(1));
        assert_eq!(info.card_infos[0].unlocked, Some(true));
        assert_eq!(info.card_infos[1].card_id, Some(2));
        assert_eq!(info.card_infos[1].unlocked, Some(false));

        // Load card 1 state directly to inspect packed board geometry (4 + 32 = 36 cells).
        let states = activity_state::get(&db, 1, 14023, ActivityStateKind::Act246Card)
            .await
            .unwrap();
        let card1: Act246CardState = serde_json::from_str(&states[&1].2).unwrap();
        assert_eq!(card1.blocks.len(), 33);
        let grand_block = card1
            .blocks
            .iter()
            .find(|b| b.reward_id == 1001)
            .expect("grand prize block exists");
        assert_ne!(grand_block.top_left_index, grand_block.bottom_right_index);

        // Insufficient currency (4003) initially.
        assert!(matches!(
            act246_scratch(&db, 1, 14023, 1, grand_block.top_left_index).await,
            Err(AppError::InsufficientCurrency)
        ));

        // Grant enough currency 4003 to scratch the 2x2 grand prize and try a duplicate cell.
        let mut tx = db.begin().await.unwrap();
        reward::apply_in_transaction(
            &mut tx,
            &db,
            1,
            reward::RewardSet {
                currencies: vec![(4003, 5)],
                ..Default::default()
            },
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();

        let scratch = act246_scratch(&db, 1, 14023, 1, grand_block.bottom_right_index)
            .await
            .unwrap();
        assert_eq!(scratch.reply.reward_id, Some(1001));
        assert_eq!(scratch.reply.unlocked_card_id, Some(2));
        assert!(scratch.rewards.currency_ids.contains(&(4003, -1)));

        // Scratching another cell of the same 2x2 block rejects as already opened.
        assert!(matches!(
            act246_scratch(&db, 1, 14023, 1, grand_block.top_left_index).await,
            Err(AppError::InvalidRequest)
        ));

        // Card 2 is now unlocked.
        let info_after = act246_info(&db, 1, 14023).await.unwrap();
        assert_eq!(info_after.card_infos[1].unlocked, Some(true));
        let scratch2 = act246_scratch(&db, 1, 14023, 2, 0).await.unwrap();
        assert_eq!(scratch2.reply.card_id, Some(2));
    }
}
