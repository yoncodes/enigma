use crate::engine::{
    event::payload::BattleEvent,
    manager::{BattleManagers, buff::ActiveBuffFeature, qte::QteCommand},
    skill::{
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub fn transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    super::changed_features(managers, event, BuffActKind::QteTag)
        .into_iter()
        .filter_map(|(mut feature, _)| {
            let team_type = managers
                .entity
                .team_type(feature.owner_uid)
                .or_else(|| managers.buff.team_type(feature.owner_uid))?;
            feature.team_type = team_type;
            let origin = super::feature_command_origin(&feature)?;
            let create =
                RuleOp::Command(BattleCommand::Qte(QteCommand::Create { origin, team_type }));
            Some((feature, create))
        })
        .collect()
}
