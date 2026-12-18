use crate::engine::{
    manager::{BattleManagers, buff::ActiveBuffFeature, qte::QteCommand},
    skill::{
        buff_act::registry::BuffActKind,
        rule::{
            SetupStage,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub fn setup_rule_ops(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    stage: SetupStage,
) -> Option<Vec<RuleOp>> {
    if stage != SetupStage::BattleStart
        || !super::is_kind(feature, BuffActKind::QteTag)
        || !super::is_primary_team_feature(managers, feature, BuffActKind::QteTag)
    {
        return Some(Vec::new());
    }
    let team_type = managers
        .entity
        .team_type(feature.owner_uid)
        .or_else(|| managers.buff.team_type(feature.owner_uid))?;
    let mut feature = feature.clone();
    feature.team_type = team_type;
    let origin = super::feature_command_origin(&feature)?;
    Some(vec![RuleOp::Command(BattleCommand::Qte(
        QteCommand::Create { origin, team_type },
    ))])
}
