use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrantChild, BuffMarkerResult},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub fn rule_ops(managers: &BattleManagers, subscriber: &BuffActSubscriber) -> Vec<RuleOp> {
    if !super::subscriber_is_kind(
        subscriber,
        super::registry::BuffActKind::SpecialCountContinueChannelBuff,
    ) {
        return Vec::new();
    }

    let outputs = managers
        .buff
        .special_count_outputs(&managers.hp)
        .into_iter()
        .filter(|output| {
            output.source_uid == subscriber.owner_uid && output.marker_buff_id == subscriber.buff_id
        })
        .collect::<Vec<_>>();
    if outputs.is_empty() {
        return Vec::new();
    }

    let team_type = managers
        .buff
        .team_type(outputs[0].target_uid)
        .unwrap_or_default();
    let mut ops = vec![RuleOp::BuffFeatureMarker(
        BuffMarkerResult::new(
            subscriber.owner_uid,
            sonettobuf::effect_type_enum::EffectType::Triggeranalysis as i32,
            0,
            0,
        )
        .with_team_type(team_type),
    )];
    for output in outputs {
        let Some(origin) = managers.catalog().buff_act_origin(
            output.output_act_id,
            super::registry::BuffActKind::AddAttrBySpecialCount,
        ) else {
            continue;
        };
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::GrantChild(BuffGrantChild {
                origin,
                source_uid: output.source_uid,
                target_uid: output.target_uid,
                buff_id: output.output_buff_id,
                amount: Some(0),
                params: Some(format!("{}#{}", output.output_act_id, output.amount)),
                act_info: None,
            }),
        )));
        ops.push(RuleOp::BuffFeatureMarker(BuffMarkerResult::new(
            output.target_uid,
            sonettobuf::effect_type_enum::EffectType::Attr as i32,
            0,
            0,
        )));
    }
    ops
}

#[cfg(test)]
mod tests;
