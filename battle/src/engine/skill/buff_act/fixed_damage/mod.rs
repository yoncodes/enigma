use crate::catalog::BattleCatalog;
use crate::engine::{
    event::payload::BattleEvent, fight::versions::FightVersion, manager::BattleManagers,
    skill::subscriber::BuffActSubscriber,
};

use super::{BuffActRuleOp, is_kind, owner_attack_expiry, registry::BuffActKind};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount > 0)
}

pub(super) fn supports_carrier(
    game: &config::GameDB,
    buff: &config::skill_buff::SkillBuff,
) -> bool {
    buff.effect_count > 0 && BattleCatalog::owner_attack_expiry(game, buff)
}

pub(crate) fn attack_amount(
    managers: &BattleManagers,
    source_uid: i64,
    targets: &[i64],
) -> Option<i32> {
    if managers.fight_version() != FightVersion::V7
        || !matches!(targets, [_])
        || !managers
            .buff
            .has_buff_act_kind(source_uid, BuffActKind::FixedDamage)
    {
        return None;
    }
    let mut features = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == source_uid
                && feature.owner_alive
                && feature.amount > 0
                && is_kind(feature, BuffActKind::FixedDamage)
        });
    let feature = features.next().filter(|_| features.next().is_none())?;
    feature.values.get(1).copied()
}

pub(super) fn expiry_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    if managers.fight_version() != FightVersion::V7 {
        return Some(Vec::new());
    }
    owner_attack_expiry::rule_ops(managers, subscriber, event)
}

#[cfg(test)]
mod tests;
