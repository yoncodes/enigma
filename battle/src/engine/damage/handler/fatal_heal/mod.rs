use crate::engine::{
    entity::attr::AttrId,
    manager::hp::{HpCommand, HpHeal, HpHealKind},
    skill::{
        behavior::{
            BehaviorOpContext, command_origin,
            registry::{BehaviorConfigError, BehaviorHandler},
        },
        condition::{ParsedConditionKind, registry::OWNER_DEATH_EVENT_KEY},
        effect::{ParsedBehavior, SkillEffectSlot},
        rule::output::{BattleCommand, RuleOp},
        target::request::SOURCE_TARGET_CODE,
    },
};

pub(crate) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        behavior.raw_arity == 3
            && matches!(
                behavior.args.as_slice(),
                [0, attr, 1000] if AttrId::from_raw(*attr) == Some(AttrId::Hp)
            )
    }

    fn validate_slot(slot: &SkillEffectSlot, _: &str) -> Result<(), BehaviorConfigError> {
        let owns_defeat = matches!(
            slot.conditions.as_slice(),
            [condition] if OWNER_DEATH_EVENT_KEY.matches(condition.opcode, &condition.type_name)
                && condition.kind == ParsedConditionKind::EntityDead
        );
        if owns_defeat
            && !slot.target_from_condition
            && [&slot.condition_target, &slot.target]
                .into_iter()
                .all(|target| target.code == SOURCE_TARGET_CODE && target.raw.is_empty())
        {
            Ok(())
        } else {
            Err(BehaviorConfigError::Unsupported)
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let heal = HpHeal {
            origin: command_origin(behavior)?,
            source_uid: context.source_uid,
            target_uid: context.target_uid,
            amount: context.managers.hp.max(context.source_uid),
            config_effect: behavior.config_effect,
            kind: HpHealKind::Normal,
        };
        Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
            heal,
        )))])
    }
}

#[cfg(test)]
mod tests;
