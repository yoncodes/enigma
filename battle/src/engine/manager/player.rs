use crate::{
    catalog::BattleCatalog,
    engine::{manager::card::CardChangeKind, round::power::ClothPower},
};

#[derive(Debug, Clone, Default)]
pub struct BattlePlayerManager {
    level: i32,
    tuning_passive: Option<i32>,
    cloth: Option<ClothPower>,
    power: i32,
}

impl BattlePlayerManager {
    pub const fn new(level: i32) -> Self {
        Self {
            level,
            tuning_passive: None,
            cloth: None,
            power: 0,
        }
    }

    pub(crate) fn seed(catalog: BattleCatalog, fight: &sonettobuf::Fight) -> Self {
        let cloth = catalog.cloth_power(fight);
        Self {
            tuning_passive: crate::catalog::tuning_passive(catalog.game_data(), fight),
            power: ClothPower::initial_value(cloth.as_ref(), fight),
            cloth,
            ..Self::new(0)
        }
    }

    pub(crate) const fn tuning_passive(&self) -> Option<i32> {
        self.tuning_passive
    }

    pub const fn level(&self) -> i32 {
        self.level
    }

    pub(crate) fn set_level(&mut self, level: i32) {
        self.level = level;
    }

    pub(crate) const fn power(&self) -> i32 {
        self.power
    }

    pub(crate) fn pay(&mut self, amount: i32) -> Option<()> {
        if self.power < amount {
            return None;
        }
        self.power -= amount;
        Some(())
    }

    pub(crate) fn grant_power(&mut self, amount: i32) -> Option<()> {
        let cloth = self.cloth.as_ref()?;
        self.power = cloth.add(self.power, amount);
        Some(())
    }

    pub(crate) fn increase_power_cap(&mut self, amount: i32) -> Option<()> {
        self.cloth.as_mut()?.increase_cap(amount);
        Some(())
    }

    pub(crate) fn recover_power(&mut self, round: i32) {
        if let Some(cloth) = &self.cloth {
            self.power = cloth.recover_round(self.power, round);
        }
    }

    pub(crate) fn settle_card_power(
        &mut self,
        kind: CardChangeKind,
        device: bool,
        composed: usize,
    ) {
        if let Some(cloth) = &self.cloth {
            self.power = cloth.after_card_change(self.power, kind, device, composed);
        }
    }

    #[cfg(test)]
    pub(crate) fn set_power(&mut self, power: i32) {
        self.power = power;
    }
}
