use crate::engine::{
    fight::rules::ATTACKER_SIDE_UID,
    skill::{
        behavior::{
            BehaviorOpContext,
            registry::{BehaviorConfigError, BehaviorHandler},
        },
        effect::{ParsedBehavior, SkillEffectSlot},
        rule::output::{BattleCommand, RuleOp},
        target::request::SOURCE_TARGET_CODE,
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.raw_arity == 1 && matches!(behavior.args.as_slice(), [amount] if *amount > 0)
    }

    fn validate_slot(slot: &SkillEffectSlot, _: &str) -> Result<(), BehaviorConfigError> {
        Self::supports_slot(slot)
            .then_some(())
            .ok_or(BehaviorConfigError::Unsupported)
    }

    fn supports_slot(slot: &SkillEffectSlot) -> bool {
        matches!(slot.conditions.as_slice(), [condition]
            if crate::engine::skill::condition::registry::AFTER_DAMAGE_KEY
                .matches(condition.opcode, &condition.type_name)
                && condition.raw_args.is_empty())
            && slot.condition_target.code == SOURCE_TARGET_CODE
            && slot.condition_target.raw.is_empty()
            && slot.target.code == SOURCE_TARGET_CODE
            && slot.target.raw.is_empty()
            && !slot.target_from_condition
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if context.source_uid != ATTACKER_SIDE_UID || context.target_uid != ATTACKER_SIDE_UID {
            return Some(Vec::new());
        }
        Some(vec![RuleOp::Command(BattleCommand::GrantClothPower {
            origin: super::command_origin(behavior)?,
            amount: behavior.arg(0)?,
        })])
    }
}
