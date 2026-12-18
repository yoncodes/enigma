use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffConsume, BuffMarkerResult, BuffSelector, DepletedBuff},
    },
    runtime::record::FrameOwner,
    skill::{
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub struct ConsumedEnlightenment {
    pub frame_owner: FrameOwner,
    pub share_frame: bool,
    pub ops: Vec<RuleOp>,
}

pub fn collect_and_consume(
    managers: &BattleManagers,
    source_uid: i64,
) -> (i32, Vec<ConsumedEnlightenment>) {
    let mut total_bonus = 0_i32;
    let mut frames = Vec::new();
    for feature in managers.buff.active_features(&managers.hp) {
        if feature.owner_uid != source_uid
            || !feature.owner_alive
            || !super::is_kind(&feature, BuffActKind::RealHurtRateByOriginDmg)
        {
            continue;
        }
        let rate = feature.values.get(1).copied().unwrap_or_default();
        if rate <= 0 {
            continue;
        }
        let Some(origin) = super::feature_command_origin(&feature) else {
            continue;
        };
        let act_id = feature.act_id().unwrap_or(1179);
        total_bonus = total_bonus.saturating_add(rate);
        let frame_owner = FrameOwner::BuffAct {
            owner_uid: feature.owner_uid,
            source_uid: feature.source_uid,
            buff_uid: feature.buff_uid,
            buff_id: feature.buff_id,
            key: origin.key,
        };
        let ops = vec![
            RuleOp::BuffFeatureMarker(BuffMarkerResult::new(
                source_uid,
                EffectType::None as i32,
                feature.buff_id,
                act_id,
            )),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                origin,
                target_uid: source_uid,
                selector: BuffSelector::Uid(feature.buff_uid),
                amount: 1,
                depleted: DepletedBuff::Remove,
            }))),
        ];
        frames.push(ConsumedEnlightenment {
            frame_owner,
            share_frame: feature.amount > 1,
            ops,
        });
    }
    (total_bonus, frames)
}

#[cfg(test)]
mod tests;
