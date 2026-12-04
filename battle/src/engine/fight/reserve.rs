use crate::engine::fight::rules::Side;
use sonettobuf::FightEntityInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClearReserves {
    pub origin: crate::engine::skill::rule::CommandOrigin,
    pub owner_uid: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReservesCleared {
    pub team_type: i32,
    pub uids: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Promotion {
    pub defeated_uid: i64,
    pub entering_uid: i64,
    pub position: i32,
    pub team_type: i32,
    pub entering: FightEntityInfo,
    pub queued_reserve: Option<ReserveQueued>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CycleCommand {
    pub defeated_uid: i64,
    pub entering_uid: i64,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReserveQueued {
    pub team_type: i32,
    pub entity: FightEntityInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReserveRetired {
    pub uid: i64,
    pub team_type: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PromotionBatch {
    promotions: Vec<Promotion>,
}

impl PromotionBatch {
    pub fn new(promotions: Vec<Promotion>) -> Self {
        Self { promotions }
    }

    pub fn is_empty(&self) -> bool {
        self.promotions.is_empty()
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.promotions.len()
    }

    pub fn promotions(&self) -> &[Promotion] {
        &self.promotions
    }

    pub(crate) fn is_regular_defender_entry(&self) -> bool {
        !self.is_empty()
            && self.promotions.iter().all(|promotion| {
                Side::Defender.is(promotion.team_type) && promotion.queued_reserve.is_none()
            })
    }
}
