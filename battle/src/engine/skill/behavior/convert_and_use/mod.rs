use crate::engine::skill::{
    behavior::{
        BehaviorOpContext,
        registry::{BehaviorConfigError, BehaviorHandler},
    },
    condition::registry::AFTER_ATTACK_KEY,
    effect::{ParsedBehavior, SkillEffectSlot},
    rule::output::RuleOp,
    target::request::SOURCE_TARGET_CODE,
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.raw_arity == 3 && behavior.args == [2, 2, 1]
    }

    fn validate_slot(slot: &SkillEffectSlot, _: &str) -> Result<(), BehaviorConfigError> {
        Self::supports_slot(slot)
            .then_some(())
            .ok_or(BehaviorConfigError::Unsupported)
    }

    fn supports_slot(slot: &SkillEffectSlot) -> bool {
        matches!(slot.conditions.as_slice(), [condition]
            if AFTER_ATTACK_KEY.matches(condition.opcode, &condition.type_name)
                && condition.raw_args.is_empty())
            && slot.target.code == SOURCE_TARGET_CODE
            && slot.target.raw.is_empty()
            && slot.condition_target.code == SOURCE_TARGET_CODE
            && slot.condition_target.raw.is_empty()
            && !slot.target_from_condition
    }

    fn emit_ops(context: BehaviorOpContext<'_>, _: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Some(vec![RuleOp::ConvertAndUse {
            owner_uid: context.target_uid,
        }])
    }
}
