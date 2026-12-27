use crate::engine::diagnostics::{self, TraceArea};
use crate::engine::manager::{
    buff::{ActiveBuffFeature, BuffManager},
    hp::{HpCommand, HpManager},
};

use super::{is_kind, registry::BuffActKind};

pub fn amount(buffs: &BuffManager, hp: &HpManager, owner_uid: i64) -> Option<i32> {
    buffs
        .active_features(hp)
        .iter()
        .find_map(|feature| amount_from_feature(feature, owner_uid))
}

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount >= 0)
}

pub fn resolve_command(buffs: &BuffManager, hp: &HpManager, mut command: HpCommand) -> HpCommand {
    let damage = match &mut command {
        HpCommand::Damage(damage)
        | HpCommand::MergedDotDamage { damage, .. }
        | HpCommand::PreCappedMultiHitDamage(damage) => {
            Some((damage.target_uid, &mut damage.amount, damage.leech.as_mut()))
        }
        HpCommand::Lose(loss)
        | HpCommand::MergedDotLoss { loss, .. }
        | HpCommand::DeadlyPoisonLoss { loss, .. }
            if loss.hurt.is_some() =>
        {
            Some((loss.target_uid, &mut loss.amount, None))
        }
        _ => None,
    };
    if let Some((target_uid, damage, leech)) = damage
        && *damage > 0
        && let Some(amount) = amount(buffs, hp, target_uid)
    {
        if diagnostics::enabled(TraceArea::Damage) {
            eprintln!(
                "fixed hurt target={} input={} output={amount}",
                target_uid, *damage
            );
        }
        *damage = amount;
        if let Some(leech) = leech {
            leech.hit_amount = amount;
        }
    }
    command
}

fn amount_from_feature(feature: &ActiveBuffFeature, owner_uid: i64) -> Option<i32> {
    (feature.owner_uid == owner_uid && is_kind(feature, BuffActKind::FixedHurt))
        .then_some(feature.values.as_slice())
        .and_then(|values| match values {
            [_, amount] if *amount >= 0 => Some(*amount),
            _ => None,
        })
}
