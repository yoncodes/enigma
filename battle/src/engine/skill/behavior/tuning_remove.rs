use crate::engine::{
    fight::rules::ATTACKER_SIDE_UID,
    manager::card::CardCommand,
    mechanic::card::CardMechanic,
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.raw_arity == 1 && matches!(behavior.args.as_slice(), [2])
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if context.source_uid != ATTACKER_SIDE_UID || context.target_uid != ATTACKER_SIDE_UID {
            return Some(Vec::new());
        }
        let origin = super::command_origin(behavior)?;
        let index = context.managers.card.hand().iter().position(|card| {
            card.uid
                .and_then(|uid| context.pool.entity(uid))
                .is_some_and(|owner| !CardMechanic.is_ultimate(context.managers, card, owner))
        });
        Some(
            index
                .into_iter()
                .map(|index| {
                    RuleOp::Command(BattleCommand::Card(CardCommand::RemoveByTuning {
                        origin,
                        index,
                        team_type: context.source_team,
                    }))
                })
                .collect(),
        )
    }
}
