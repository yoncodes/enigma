#[derive(Debug, Clone, Copy, Default)]
pub struct BattlePlayerManager {
    level: i32,
    tuning_passive: Option<i32>,
}

impl BattlePlayerManager {
    pub const fn new(level: i32) -> Self {
        Self {
            level,
            tuning_passive: None,
        }
    }

    pub(crate) fn seed(
        level: i32,
        catalog: crate::catalog::BattleCatalog,
        fight: &sonettobuf::Fight,
    ) -> Self {
        Self {
            tuning_passive: crate::catalog::tuning_passive(catalog.game_data(), fight),
            ..Self::new(level)
        }
    }

    pub(crate) const fn tuning_passive(self) -> Option<i32> {
        self.tuning_passive
    }

    pub const fn level(self) -> i32 {
        self.level
    }
}
