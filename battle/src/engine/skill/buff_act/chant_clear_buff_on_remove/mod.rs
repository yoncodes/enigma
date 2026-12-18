use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{ActiveBuffFeature, BuffCommand, BuffRemove, BuffRemoveSelector},
    },
    skill::{
        buff_act::registry::{BuffActKind, ParsedBuffAct},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub fn parse_feature(raw_args: &[String]) -> Option<Vec<i32>> {
    let [arg] = raw_args else {
        return None;
    };
    let mut ids = Vec::new();
    for part in arg.split(',') {
        let id = part.trim().parse::<i32>().ok()?;
        if id <= 0 {
            return None;
        }
        ids.push(id);
    }
    (!ids.is_empty()).then_some(ids)
}

pub fn supports(args: &[i32]) -> bool {
    !args.is_empty() && args.iter().all(|id| *id > 0)
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    if !supports(&feature.args) {
        return RuleReferences::default();
    }
    RuleReferences {
        buffs: feature.args.clone(),
        ..Default::default()
    }
}

pub fn transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let BattleEvent::BuffRemoved(change) = event else {
        return Vec::new();
    };
    let mut ops = Vec::new();
    for (feature, _) in
        super::transaction::changed_features(managers, event, BuffActKind::ChantClearBuffOnRemove)
    {
        let Some(origin) = super::feature_command_origin(&feature) else {
            continue;
        };
        for &buff_or_type_id in feature.values.iter().skip(1) {
            if buff_or_type_id <= 0
                || !managers
                    .buff
                    .has_buff_id_or_type(change.target_uid, buff_or_type_id)
            {
                continue;
            }
            ops.push((
                feature.clone(),
                RuleOp::Command(BattleCommand::Buff(BuffCommand::EndChannel(BuffRemove {
                    origin,
                    target_uid: change.target_uid,
                    selector: BuffRemoveSelector::IdOrType(buff_or_type_id),
                }))),
            ));
        }
    }
    ops
}

#[cfg(test)]
mod tests;
