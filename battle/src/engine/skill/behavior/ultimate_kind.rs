use crate::engine::{
    manager::entity::{EntitySkillCommand, EntitySkillEffect},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        condition::extra::ExtraSkillKind,
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        match behavior.spec.kind {
            BehaviorKind::UltimateExtraAction => behavior.args.is_empty(),
            BehaviorKind::UltimateWeapon3 => {
                matches!(
                    behavior.args.as_slice(),
                    [a, b, c, d, e, f] if [*a, *b, *c, *d, *e, *f].iter().all(|value| *value > 0)
                )
            }
            _ => false,
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if !Self::supports(behavior) {
            return None;
        }
        let effect = if behavior.spec.kind == BehaviorKind::UltimateExtraAction {
            EntitySkillEffect::UltimateKind(ExtraSkillKind::ExtraAction)
        } else if behavior.spec.kind == BehaviorKind::UltimateWeapon3 {
            EntitySkillEffect::RedirectAssassinationToGenesis
        } else {
            return None;
        };
        Some(vec![RuleOp::Command(BattleCommand::EntitySkill(
            EntitySkillCommand {
                origin: super::command_origin(behavior)?,
                target_uid: context.target_uid,
                effect,
            },
        ))])
    }
}
