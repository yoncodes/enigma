use crate::engine::{
    fight::rules::ATTACKER_SIDE_UID,
    manager::card::{CardCommand, selected_precast_card},
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
        target::{TargetEntity, TargetPool},
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.raw_arity == 3 && matches!(behavior.args.as_slice(), [3, 1, 1])
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let ally = eligible_ally(context.pool, context.source_uid, context.target_uid)?;
        let first = *ally.skill_group1.first()?;
        let second = *ally.skill_group2.first()?;
        let origin = super::command_origin(behavior)?;
        Some(
            [first, second]
                .into_iter()
                .flat_map(|skill_id| {
                    [
                        RuleOp::Command(BattleCommand::Card(CardCommand::AddTuningPrecast {
                            origin,
                            card: selected_precast_card(ally.uid, ally.model_id, skill_id),
                            team_type: context.source_team,
                        })),
                        RuleOp::ActionHandSettlement { origin },
                    ]
                })
                .collect(),
        )
    }
}

pub(crate) fn eligible_ally(
    pool: &TargetPool,
    source_uid: i64,
    target_uid: i64,
) -> Option<&TargetEntity> {
    if source_uid != ATTACKER_SIDE_UID {
        return None;
    }
    pool.main_allies(source_uid).iter().find(|entity| {
        entity.uid == target_uid
            && !entity.skill_group1.is_empty()
            && !entity.skill_group2.is_empty()
    })
}
