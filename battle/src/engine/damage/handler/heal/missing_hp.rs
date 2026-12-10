use super::*;
use crate::engine::manager::{HpExecution, hp::HpCommandError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissingHpHeal {
    pub(super) origin: CommandOrigin,
    pub(super) source_uid: i64,
    pub(super) target_uid: i64,
    pub(super) basis_uid: i64,
    pub(super) rate: i32,
    pub(super) config_effect: i32,
    pub(super) healing_done: i32,
}

impl MissingHpHeal {
    pub(crate) fn settle(
        self,
        managers: &mut BattleManagers,
    ) -> Result<Option<HpExecution>, HpCommandError> {
        let missing = managers.origin_attribute(self.basis_uid, AttrId::LostHp);
        let amount = modified(
            scale_permille(missing, self.rate),
            self.source_uid,
            self.target_uid,
            managers,
            &[(AttrId::HealingDone, self.healing_done)],
        );
        if amount <= 0 {
            return Ok(None);
        }
        managers
            .execute_rule_hp(HpCommand::Heal(HpHeal {
                origin: self.origin,
                source_uid: self.source_uid,
                target_uid: self.target_uid,
                amount,
                config_effect: self.config_effect,
                kind: HpHealKind::Normal,
            }))
            .map(Some)
    }
}
