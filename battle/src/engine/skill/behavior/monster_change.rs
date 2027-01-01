use crate::engine::{
    manager::entity::{EntityCommand, EntityOperation},
    mechanic::monster_change::{MonsterChangeCommand, TransformCleanup},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

fn transform_parameters(behavior: &ParsedBehavior) -> Option<(i32, [i32; 2])> {
    let has_empty_trailing = behavior
        .raw_args
        .get(3)
        .is_some_and(|trailing| trailing.trim().is_empty());
    let valid_three_arg = behavior.raw_args.is_empty()
        || matches!(behavior.raw_args.as_slice(), [_, _, _])
        || (matches!(behavior.raw_args.as_slice(), [_, _, _, _]) && has_empty_trailing);
    if valid_three_arg
        && let [model_id, parameter1, parameter2] = behavior.args.as_slice()
        && *model_id > 0
    {
        return Some((*model_id, [*parameter1, *parameter2]));
    }
    if behavior.spec.kind == BehaviorKind::MonsterChange
        && (behavior.raw_args.is_empty() || matches!(behavior.raw_args.as_slice(), [_, _, _, _]))
        && let [model_id, 1000, 1, 1000] = behavior.args.as_slice()
        && *model_id > 0
    {
        return Some((*model_id, [1000, 1]));
    }
    None
}

fn is_supported_transform(behavior: &ParsedBehavior) -> bool {
    transform_parameters(behavior).is_some()
}

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    is_supported_transform(behavior)
}

pub(super) fn supports_clear_self_card(behavior: &ParsedBehavior) -> bool {
    // The ordinary transform path already applies permille restoration and state reset.
    // This variant additionally invalidates the holder's remaining actions.
    behavior.raw_arity == 3
        && matches!(behavior.args.as_slice(), [model_id, 0..=1000, 0 | 1] if *model_id > 0)
}

impl BehaviorHandler for Handler {
    fn unsupported_args(behavior: &ParsedBehavior) -> bool {
        if behavior.raw_args.iter().any(|cell| cell.trim().is_empty()) {
            return false;
        }
        match behavior.spec.kind {
            BehaviorKind::MonsterChange => match (behavior.raw_arity, behavior.args.as_slice()) {
                (2, [model_id, 0..=1000]) => *model_id > 0,
                (4, [model_id, 0..=1000, 0 | 1, 0..=1000]) => {
                    *model_id > 0 && !is_supported_transform(behavior)
                }
                (5, [model_id, 0..=1000, 0 | 1, 0..=1000, 0..=1000]) => *model_id > 0,
                _ => false,
            },
            BehaviorKind::MonsterChangeClearSelfCard => {
                match (behavior.raw_arity, behavior.args.as_slice()) {
                    (5, [model_id, 0..=1000, 0 | 1, 0..=1000, 0..=1000]) => *model_id > 0,
                    _ => false,
                }
            }
            _ => false,
        }
    }

    fn references(behavior: &ParsedBehavior) -> crate::engine::skill::rule::RuleReferences {
        crate::engine::skill::rule::RuleReferences {
            models: behavior.arg(0).into_iter().collect(),
            ..Default::default()
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (model_id, parameters) = transform_parameters(behavior)?;
        Some(vec![RuleOp::Command(BattleCommand::MonsterChange(
            MonsterChangeCommand {
                cleanup: match behavior.spec.kind {
                    BehaviorKind::MonsterChangeClearSelfCard => TransformCleanup::ClearSelfCards,
                    _ => TransformCleanup::OnStateReset,
                },
                entity: EntityCommand {
                    origin: super::command_origin(behavior).expect("registered behavior"),
                    source_uid: context.source_uid,
                    target_uid: context.target_uid,
                    operation: EntityOperation::Transform {
                        model_id,
                        parameters,
                    },
                },
            },
        ))])
    }
}

#[cfg(test)]
mod tests;
