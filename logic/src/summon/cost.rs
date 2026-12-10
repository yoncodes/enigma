use super::*;

enum SummonConstId {
    SinglePullCurrencyCost = 70,
}

pub(super) struct Payment {
    pub cost: reward::RewardSet,
    pub discount: Option<i32>,
}

pub(super) async fn quote(
    db: &SqlitePool,
    player_id: i64,
    pool: &config::summon_pool::SummonPool,
    count: i32,
) -> Result<Payment, AppError> {
    let cost = if count == 10 {
        &pool.cost10
    } else {
        &pool.cost1
    };
    let mut remaining = 0;
    let mut discount = None;
    if count == 10
        && pool.discount_time10 > 0
        && let Some(price) = single_item_discount(&pool.discount_cost10)
        && let Some(window) = scheduled_pools()
            .into_iter()
            .find(|window| window.pool_id == pool.id)
    {
        remaining = summon::sync_summon_pool(db, player_id, window).await?;
        discount = (remaining > 0).then_some(price);
    }
    let (cost, used_discount) = select_summon_cost(db, player_id, cost, discount).await?;
    Ok(Payment {
        cost,
        discount: used_discount.then_some(remaining),
    })
}

fn single_item_discount(value: &str) -> Option<(u32, i32)> {
    if value.contains('|') {
        return None;
    }
    match reward::parse(value).items.as_slice() {
        [price] if price.1 > 0 => Some(*price),
        _ => None,
    }
}

pub(super) async fn select_summon_cost(
    db: &SqlitePool,
    player_id: i64,
    cost: &str,
    discount: Option<(u32, i32)>,
) -> Result<(reward::RewardSet, bool), AppError> {
    let mut fallback = None;
    for option in cost.split('|') {
        let mut option = reward::parse(option);
        let mut discounted = false;
        if let Some((item, reduced)) = discount
            && let [(id, amount)] = option.items.as_mut_slice()
            && *id == item
            && reduced < *amount
        {
            *amount = reduced;
            discounted = true;
        }
        if can_pay(db, player_id, &option).await? {
            return Ok((option, discounted));
        }
        fallback = Some((option, discounted));
    }

    let (mut fallback, discounted) = fallback.ok_or(AppError::InvalidRequest)?;
    if fallback.items.len() != 1 || !fallback.currencies.is_empty() {
        return Err(AppError::InsufficientCurrency);
    }
    let (item_id, required) = fallback.items[0];
    let owned = UserItemModel::new(player_id, db.clone())
        .get_item(item_id)
        .await?
        .map(|item| item.quantity)
        .unwrap_or_default()
        .clamp(0, required);
    let missing = required.saturating_sub(owned);
    let currency_cost = config::configs::get()
        .r#const
        .get(SummonConstId::SinglePullCurrencyCost as i32)
        .map(|row| reward::parse(&row.value))
        .and_then(|cost| cost.currencies.into_iter().next())
        .filter(|(_, amount)| *amount > 0)
        .ok_or(AppError::InvalidRequest)?;
    fallback.items = (owned > 0)
        .then_some((item_id, owned))
        .into_iter()
        .collect();
    fallback
        .currencies
        .push((currency_cost.0, currency_cost.1.saturating_mul(missing)));
    if can_pay(db, player_id, &fallback).await? {
        return Ok((fallback, discounted));
    }

    Err(AppError::InsufficientCurrency)
}

async fn can_pay(
    db: &SqlitePool,
    player_id: i64,
    rewards: &reward::RewardSet,
) -> Result<bool, AppError> {
    let items = UserItemModel::new(player_id, db.clone());
    for (item_id, amount) in &rewards.items {
        let current = items
            .get_item(*item_id)
            .await?
            .map(|item| item.quantity)
            .unwrap_or_default();
        if current < *amount {
            return Ok(false);
        }
    }

    let currencies = UserCurrencyModel::new(player_id, db.clone());
    for (currency_id, amount) in &rewards.currencies {
        let current = currencies
            .get_currency(*currency_id)
            .await?
            .map(|currency| currency.quantity)
            .unwrap_or_default();
        if current < *amount {
            return Ok(false);
        }
    }

    Ok(!rewards.items.is_empty() || !rewards.currencies.is_empty())
}
