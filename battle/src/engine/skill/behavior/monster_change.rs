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

fn is_supported_transform(behavior: &ParsedBehavior) -> bool {
    let valid_arity = match behavior.raw_args.as_slice() {
        [_, _, _] => true,
        [_, _, _, trailing] => trailing.trim().is_empty(),
        _ => false,
    };
    valid_arity && matches!(behavior.args.as_slice(), [model_id, _, _] if *model_id > 0)
}

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    is_supported_transform(behavior)
}

pub(super) fn supports_clear_self_card(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 3
        && matches!(behavior.args.as_slice(), [model_id, 0 | 1000, 0] if *model_id > 0)
}

impl BehaviorHandler for Handler {
    fn unsupported_args(behavior: &ParsedBehavior) -> bool {
        if behavior.raw_args.iter().any(|cell| cell.trim().is_empty()) {
            return false;
        }
        match behavior.spec.kind {
            BehaviorKind::MonsterChange => match (behavior.raw_arity, behavior.args.as_slice()) {
                (2, [model_id, 0..=1000]) => *model_id > 0,
                (4, [model_id, 0..=1000, 0 | 1, 0..=1000]) => *model_id > 0,
                (5, [model_id, 0..=1000, 0 | 1, 0..=1000, 0..=1000]) => *model_id > 0,
                _ => false,
            },
            BehaviorKind::MonsterChangeClearSelfCard => {
                match (behavior.raw_arity, behavior.args.as_slice()) {
                    (3, [model_id, 0..=1000, 0 | 1]) => {
                        *model_id > 0 && !supports_clear_self_card(behavior)
                    }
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
        let [model_id, parameter1, parameter2] = behavior.args.as_slice() else {
            return None;
        };
        (*model_id > 0).then(|| {
            vec![RuleOp::Command(BattleCommand::MonsterChange(
                MonsterChangeCommand {
                    cleanup: match behavior.spec.kind {
                        BehaviorKind::MonsterChangeClearSelfCard => {
                            TransformCleanup::ClearSelfCards
                        }
                        _ => TransformCleanup::OnStateReset,
                    },
                    entity: EntityCommand {
                        origin: super::command_origin(behavior).expect("registered behavior"),
                        source_uid: context.source_uid,
                        target_uid: context.target_uid,
                        operation: EntityOperation::Transform {
                            model_id: *model_id,
                            parameters: [*parameter1, *parameter2],
                        },
                    },
                },
            ))]
        })
    }
}

#[cfg(test)]
mod tests;
