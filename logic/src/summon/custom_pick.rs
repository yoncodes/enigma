use super::{AppError, parse_ids};
use config::summon_pool::SummonPool;

const FULL_RATE: i32 = 1_000;
const SIX_STAR_RARITY: i32 = 5;

pub(super) struct CustomPick {
    count: usize,
    total_rate: i32,
}

impl CustomPick {
    pub(super) fn from_pool(pool: &SummonPool) -> Result<Self, AppError> {
        let (count, rates) = pool.param.split_once('|').ok_or(AppError::InvalidRequest)?;
        let count = count.parse().map_err(|_| AppError::InvalidRequest)?;
        let total_rate = if pool.total_posibility == 0 {
            parse_ids(rates).into_iter().sum()
        } else {
            pool.total_posibility
        };
        if count == 0 || !(0..=FULL_RATE).contains(&total_rate) {
            return Err(AppError::InvalidRequest);
        }
        Ok(Self { count, total_rate })
    }

    pub(super) fn six_up_rate(&self) -> f64 {
        f64::from(self.total_rate) / f64::from(FULL_RATE)
    }

    pub(super) fn validate_selection(
        &self,
        pool: &SummonPool,
        ids: &[i32],
    ) -> Result<(), AppError> {
        let offered = if pool.param2.is_empty() {
            config::configs::get()
                .summon_entries(pool.id)
                .filter(|row| row.rare == SIX_STAR_RARITY)
                .flat_map(|row| parse_ids(&row.summon_id))
                .collect()
        } else {
            parse_ids(&pool.param2)
        };
        if ids.len() != self.count
            || ids
                .iter()
                .enumerate()
                .any(|(index, id)| !offered.contains(id) || ids[..index].contains(id))
        {
            return Err(AppError::InvalidRequest);
        }
        Ok(())
    }
}
