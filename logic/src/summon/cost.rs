use super::*;

enum SummonConstId {
    SinglePullCurrencyCost = 70,
}

pub(super) struct Payment {
    pub cost: reward::RewardSet,
    pub discount: Option<i32>,
}

#[derive(Default)]
struct ItemCostBucket {
    items: Vec<(u32, i32)>,
    seen_items: Vec<u32>,
    total_owned: i32,
    discounted: bool,
}

impl ItemCostBucket {
    fn take_items(&self, target: i32) -> Vec<(u32, i32)> {
        let mut remaining = target;
        let mut taken = Vec::new();
        for &(item_id, owned) in &self.items {
            if remaining <= 0 {
                break;
            }
            let take = owned.min(remaining);
            if take > 0 {
                taken.push((item_id, take));
                remaining -= take;
            }
        }
        taken
    }
}

enum CostFallback {
    None,
    Unconvertible,
    SingleItem { required: i32, discounted: bool },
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
    let mut discounts = BTreeMap::new();
    if count == 10
        && pool.discount_time10 > 0
        && let Some(prices) = parse_item_discounts(&pool.discount_cost10)
        && let Some(window) = scheduled_pools()
            .into_iter()
            .find(|window| window.pool_id == pool.id)
    {
        remaining = summon::sync_summon_pool(db, player_id, window).await?;
        if remaining > 0 {
            discounts = prices;
        }
    }
    let (cost, used_discount) = select_summon_cost(db, player_id, cost, &discounts).await?;
    Ok(Payment {
        cost,
        discount: used_discount.then_some(remaining),
    })
}

fn parse_item_discounts(value: &str) -> Option<BTreeMap<u32, i32>> {
    let mut prices = BTreeMap::new();
    for option in value.split('|').filter(|part| !part.is_empty()) {
        let parsed = reward::parse(option);
        if let [(item_id, amount)] = parsed.items.as_slice()
            && parsed.currencies.is_empty()
            && *amount > 0
        {
            prices.insert(*item_id, *amount);
        } else {
            return None;
        }
    }
    (!prices.is_empty()).then_some(prices)
}

pub(super) async fn select_summon_cost(
    db: &SqlitePool,
    player_id: i64,
    cost: &str,
    discounts: &BTreeMap<u32, i32>,
) -> Result<(reward::RewardSet, bool), AppError> {
    let items_model = UserItemModel::new(player_id, db.clone());
    let mut buckets: BTreeMap<i32, ItemCostBucket> = BTreeMap::new();
    let mut fallback = CostFallback::None;

    for raw_option in cost.split('|').filter(|part| !part.is_empty()) {
        let mut option = reward::parse(raw_option);
        if let [(item_id, amount)] = option.items.as_mut_slice()
            && option.currencies.is_empty()
            && *amount > 0
        {
            let mut discounted = false;
            if let Some(&reduced) = discounts.get(item_id)
                && reduced < *amount
            {
                *amount = reduced;
                discounted = true;
            }
            let required = *amount;
            let bucket = buckets.entry(required).or_default();
            bucket.discounted |= discounted;

            if !bucket.seen_items.contains(item_id) {
                bucket.seen_items.push(*item_id);
                let owned = items_model
                    .get_item(*item_id)
                    .await?
                    .map(|item| item.quantity)
                    .unwrap_or_default()
                    .max(0);
                if owned > 0 {
                    bucket.items.push((*item_id, owned));
                    bucket.total_owned = bucket.total_owned.saturating_add(owned);
                }
            }

            if bucket.total_owned >= required {
                let payment = reward::RewardSet {
                    items: bucket.take_items(required),
                    ..Default::default()
                };
                return Ok((payment, bucket.discounted));
            }

            fallback = CostFallback::SingleItem {
                required,
                discounted,
            };
            continue;
        }

        if can_pay(db, player_id, &option).await? {
            return Ok((option, false));
        }
        fallback = CostFallback::Unconvertible;
    }

    let (required, fallback_discounted) = match fallback {
        CostFallback::None => return Err(AppError::InvalidRequest),
        CostFallback::Unconvertible => return Err(AppError::InsufficientCurrency),
        CostFallback::SingleItem {
            required,
            discounted,
        } => (required, discounted),
    };
    let bucket = buckets.remove(&required).unwrap_or_default();
    let owned = bucket.total_owned.clamp(0, required);
    let missing = required.saturating_sub(owned);
    let currency_cost = config::configs::get()
        .r#const
        .get(SummonConstId::SinglePullCurrencyCost as i32)
        .map(|row| reward::parse(&row.value))
        .and_then(|cost| cost.currencies.into_iter().next())
        .filter(|(_, amount)| *amount > 0)
        .ok_or(AppError::InvalidRequest)?;

    let mut payment = reward::RewardSet {
        items: bucket.take_items(owned),
        ..Default::default()
    };
    payment
        .currencies
        .push((currency_cost.0, currency_cost.1.saturating_mul(missing)));
    if can_pay(db, player_id, &payment).await? {
        return Ok((payment, bucket.discounted || fallback_discounted));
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
