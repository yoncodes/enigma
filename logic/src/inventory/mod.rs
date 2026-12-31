use crate::{error::AppError, reward, types::red_dot_id::RedDotId};
use common::time::ServerTime;
use database::{
    db::game::{currencies, equipment as equipment_db, items, player_infos, red_dots},
    models::game::{
        heros::{HeroModel, InsightUpgrade, UserHeroModel},
        items::UserItemModel,
    },
};
use sonettobuf::{
    AutoUseExpirePowerItemReply, BuyPowerReply, Currency, CurrencyExchangeNo, EatEquip, Equip,
    EquipBreakReply, EquipDecomposeReply, EquipLockReply, EquipRefineReply, ExchangeDiamondReply,
    ExchangeSameCurrencyReply, ExpireItem, GetBuyPowerInfoReply, GetCurrencyListReply,
    GetEquipInfoReply, GetItemListReply, InsightItem, Item, ItemSubTypeUsePush, M2qEntry,
    MarkReadSubType21Reply, PopExchangeSameCurrencyReply, PowerItem, TalentItem,
    UseInsightItemReply, UseItemReply, UsePowerItemInfo, UsePowerItemListReply, UsePowerItemReply,
};
use sqlx::SqlitePool;
use std::collections::BTreeMap;

#[repr(i32)]
enum ItemSubType {
    InsightMaterial = 11,
    ResonanceMaterial = 12,
    SpecifiedGift = 48,
    RandomGift = 49,
    CommonGift = 50,
    OptionalHeroGift = 52,
    OptionalGift = 53,
    LifeCircleHeroInvite = 55,
    DestinyStone = 64,
    SelfSelectSix = 65,
    EquipmentLevelUp = 84,
    NewDestinyStone = 86,
    SelfSelectSixInvite = 401,
}

#[repr(i32)]
enum EquipmentLevelEffectType {
    All = 1,
    Specify = 2,
}

impl EquipmentLevelEffectType {
    fn from_id(id: i32) -> Option<Self> {
        match id {
            id if id == Self::All as i32 => Some(Self::All),
            id if id == Self::Specify as i32 => Some(Self::Specify),
            _ => None,
        }
    }
}
mod account;
mod currency;
mod equipment;
mod item;
mod item_effect;
mod power;

use currency::*;
#[cfg(test)]
use item::item_rewards;
use item::*;
use item_effect::{
    convert_maxed_destiny_stone_item, optional_gift_rewards, random_gift_rewards,
    resolve_hero_invite_rewards, target_item_rewards, use_destiny_stone_item,
    use_equipment_level_item,
};
use power::*;

#[derive(Clone, Copy, Debug)]
pub struct InventoryManager {
    player_id: i64,
}

pub struct ItemChanges {
    pub items: Vec<Item>,
    pub power_items: Vec<PowerItem>,
    pub insight_items: Vec<InsightItem>,
    pub expire_items: Vec<ExpireItem>,
    pub talent_items: Vec<TalentItem>,
}

pub struct UseItemsOutcome {
    pub reply: UseItemReply,
    pub changed: reward::AppliedRewards,
    pub consumed_items: Vec<u32>,
    pub material_changes: Vec<(u32, u32, i32)>,
    pub subtype_use_pushes: Vec<ItemSubTypeUsePush>,
}

impl InventoryManager {
    pub fn new(player_id: i64) -> Self {
        Self { player_id }
    }

    pub async fn currency_list(
        self,
        db: &SqlitePool,
        currency_ids: Vec<i32>,
    ) -> Result<GetCurrencyListReply, AppError> {
        currency_list(db, self.player_id, currency_ids).await
    }

    pub async fn currency_snapshots(
        self,
        db: &SqlitePool,
        currency_ids: impl IntoIterator<Item = i32>,
    ) -> Result<Vec<Currency>, AppError> {
        let mut snapshots = Vec::new();
        for currency_id in currency_ids {
            if let Some(currency) =
                currencies::get_currency(db, self.player_id, currency_id).await?
            {
                snapshots.push(currency.into());
            }
        }
        Ok(snapshots)
    }

    pub async fn item_snapshots(
        self,
        db: &SqlitePool,
        item_ids: Vec<u32>,
        power_item_ids: Vec<i32>,
        insight_item_ids: Vec<i32>,
    ) -> Result<ItemChanges, AppError> {
        self.item_snapshots_all(
            db,
            item_ids,
            power_item_ids,
            insight_item_ids,
            Vec::new(),
            Vec::new(),
        )
        .await
    }

    pub async fn item_snapshots_all(
        self,
        db: &SqlitePool,
        item_ids: Vec<u32>,
        power_item_ids: Vec<i32>,
        insight_item_ids: Vec<i32>,
        expire_item_ids: Vec<i32>,
        talent_item_ids: Vec<i32>,
    ) -> Result<ItemChanges, AppError> {
        let mut changes = ItemChanges {
            items: Vec::new(),
            power_items: Vec::new(),
            insight_items: Vec::new(),
            expire_items: Vec::new(),
            talent_items: Vec::new(),
        };
        let mut seen_items = std::collections::BTreeSet::new();
        for item_id in item_ids {
            if !seen_items.insert(item_id) {
                continue;
            }
            if let Some(item) = items::get_item(db, self.player_id, item_id).await? {
                changes.items.push(item.into());
            }
        }
        let mut seen_power = std::collections::BTreeSet::new();
        for item_id in power_item_ids {
            if !seen_power.insert(item_id) {
                continue;
            }
            let power_items =
                items::get_power_items_by_item_id(db, self.player_id, item_id as u32).await?;
            changes
                .power_items
                .extend(power_items.into_iter().map(PowerItem::from));
        }
        let mut seen_insight = std::collections::BTreeSet::new();
        for item_id in insight_item_ids {
            if !seen_insight.insert(item_id) {
                continue;
            }
            let insight_items =
                items::get_insight_items_by_item_id(db, self.player_id, item_id as u32).await?;
            changes
                .insight_items
                .extend(insight_items.into_iter().map(InsightItem::from));
        }
        let mut seen_expire = std::collections::BTreeSet::new();
        for item_id in expire_item_ids {
            if !seen_expire.insert(item_id) {
                continue;
            }
            let expire_items =
                items::get_expire_items_by_item_id(db, self.player_id, item_id).await?;
            changes
                .expire_items
                .extend(expire_items.into_iter().map(ExpireItem::from));
        }
        let mut seen_talent = std::collections::BTreeSet::new();
        for item_id in talent_item_ids {
            if !seen_talent.insert(item_id) {
                continue;
            }
            let talent_items =
                items::get_talent_items_by_item_id(db, self.player_id, item_id).await?;
            changes
                .talent_items
                .extend(talent_items.into_iter().map(TalentItem::from));
        }
        Ok(changes)
    }

    pub async fn equipment_snapshots(
        self,
        db: &SqlitePool,
        equip_uids: impl IntoIterator<Item = i64>,
    ) -> Result<Vec<Equip>, AppError> {
        let mut snapshots = Vec::new();
        for uid in equip_uids {
            snapshots.push(
                equipment_db::get_equipment_by_uid(db, self.player_id, uid)
                    .await?
                    .into(),
            );
        }
        Ok(snapshots)
    }

    pub async fn exchange_same_currency(
        self,
        db: &SqlitePool,
    ) -> Result<ExchangeSameCurrencyReply, AppError> {
        exchange_same_currency(db, self.player_id).await
    }

    pub async fn pop_exchange_same_currency(
        self,
        db: &SqlitePool,
        currency_ids: Vec<i32>,
    ) -> Result<PopExchangeSameCurrencyReply, AppError> {
        pop_exchange_same_currency(db, self.player_id, currency_ids).await
    }

    pub async fn exchange_diamond(
        self,
        db: &SqlitePool,
        amount: i32,
        op_type: i32,
    ) -> Result<ExchangeDiamondReply, AppError> {
        exchange_diamond(db, self.player_id, amount, op_type).await
    }

    pub async fn item_list(self, db: &SqlitePool) -> Result<GetItemListReply, AppError> {
        item_list(db, self.player_id).await
    }

    pub async fn buy_power_info(self, db: &SqlitePool) -> Result<GetBuyPowerInfoReply, AppError> {
        buy_power_info(db, self.player_id).await
    }

    pub async fn buy_power(self, db: &SqlitePool) -> Result<(BuyPowerReply, (i32, i32)), AppError> {
        buy_power(db, self.player_id).await
    }

    pub async fn auto_use_expired_power_items(
        self,
        db: &SqlitePool,
    ) -> Result<AutoUseExpirePowerItemReply, AppError> {
        auto_use_expired_power_items(db, self.player_id).await
    }

    pub async fn use_power_item(
        self,
        db: &SqlitePool,
        uid: i64,
    ) -> Result<(UsePowerItemReply, Vec<PowerItem>), AppError> {
        use_power_item(db, self.player_id, uid).await
    }

    pub async fn use_power_item_list(
        self,
        db: &SqlitePool,
        requested: Vec<UsePowerItemInfo>,
    ) -> Result<(UsePowerItemListReply, Vec<PowerItem>), AppError> {
        use_power_item_list(db, self.player_id, requested).await
    }

    pub async fn use_items(
        self,
        db: &SqlitePool,
        entries: Vec<M2qEntry>,
        target_id: Option<u64>,
    ) -> Result<UseItemsOutcome, AppError> {
        use_items(db, self.player_id, entries, target_id).await
    }

    pub async fn use_insight_item(
        self,
        db: &SqlitePool,
        uid: i64,
        hero_id: i32,
    ) -> Result<(UseInsightItemReply, i32), AppError> {
        use_insight_item(db, self.player_id, uid, hero_id).await
    }

    pub async fn mark_read_sub_type21(
        self,
        db: &SqlitePool,
        item_id: i32,
    ) -> Result<MarkReadSubType21Reply, AppError> {
        mark_read_sub_type21(db, self.player_id, item_id).await
    }

    pub async fn equip_info(self, db: &SqlitePool) -> Result<GetEquipInfoReply, AppError> {
        equipment::equip_info(db, self.player_id).await
    }

    pub async fn max_equip(self, db: &SqlitePool, target_uid: i64) -> Result<Equip, AppError> {
        equipment::max_equip(db, self.player_id, target_uid).await
    }

    pub async fn equip_lock(
        self,
        db: &SqlitePool,
        target_uid: i64,
        lock: bool,
    ) -> Result<EquipLockReply, AppError> {
        equipment::equip_lock(db, self.player_id, target_uid, lock).await
    }

    pub async fn strengthen_equip(
        self,
        db: &SqlitePool,
        target_uid: i64,
        eat_equips: Vec<EatEquip>,
    ) -> Result<equipment::StrengthenCompletion, AppError> {
        equipment::strengthen(db, self.player_id, target_uid, eat_equips).await
    }

    pub async fn break_equip(
        self,
        db: &SqlitePool,
        target_uid: i64,
    ) -> Result<(EquipBreakReply, Vec<(i32, i32)>, Vec<u32>, Vec<i64>), AppError> {
        equipment::break_equip(db, self.player_id, target_uid).await
    }

    pub async fn refine_equip(
        self,
        db: &SqlitePool,
        target_uid: i64,
        eat_uids: Vec<i64>,
    ) -> Result<(EquipRefineReply, Vec<i64>, Vec<i64>), AppError> {
        equipment::refine(db, self.player_id, target_uid, eat_uids).await
    }

    pub async fn decompose_equips(
        self,
        db: &SqlitePool,
        equip_uids: Vec<i64>,
    ) -> Result<(EquipDecomposeReply, Vec<i64>), AppError> {
        equipment::decompose(db, self.player_id, equip_uids).await
    }
}

#[cfg(test)]
mod tests;
