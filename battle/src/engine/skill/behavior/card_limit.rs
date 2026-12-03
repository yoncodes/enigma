use crate::engine::{
    entity::passive::PassiveSourceKind,
    manager::card::{CardCommand, CardHandLimitChange},
    round::modifier::RoundModifiers,
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        condition::registry::ROUND_START_KEY,
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::output::{BattleCommand, RuleOp},
        target::request::SOURCE_TARGET_CODE,
    },
};

pub struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(
            (behavior.spec.kind, behavior.args.as_slice()),
            (BehaviorKind::AddActAndCardLimit, [action_points, card_limit])
                if *action_points != 0 || *card_limit != 0
        )
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        emit(context, behavior, false)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        _: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        let tuning = context.target.active_skill_passive_source == PassiveSourceKind::Tuning
            && matches!(slot.conditions.as_slice(), [condition]
                if condition.opcode == ROUND_START_KEY.opcode
                    && condition.type_name == ROUND_START_KEY.type_name
                    && condition.raw_args.is_empty())
            && [&slot.condition_target, &slot.target]
                .into_iter()
                .all(|target| target.code == SOURCE_TARGET_CODE && target.raw.is_empty());
        emit(context, &slot.behavior, tuning)
    }

    fn collect_round_modifier(behavior: &ParsedBehavior) -> Option<RoundModifiers> {
        Self::supports(behavior).then(|| RoundModifiers {
            action_points: behavior.args[0],
        })
    }
}

fn emit(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    tuning: bool,
) -> Option<Vec<RuleOp>> {
    let [_, delta] = behavior.args.as_slice() else {
        return None;
    };
    if *delta == 0 {
        return Some(Vec::new());
    }
    let base = crate::engine::manager::card::start::hand_size_from_count(
        context
            .pool
            .attacker_main
            .iter()
            .filter(|entity| context.managers.hp.current(entity.uid) > 0)
            .count(),
        context.managers.fight_version(),
    );
    let cards = crate::engine::mechanic::card::CardMechanic;
    let resulting_limit = if tuning {
        i32::try_from(cards.tuning_hand_limit(base, context.managers, context.pool, *delta))
            .unwrap_or(i32::MAX)
    } else {
        i32::try_from(cards.normal_hand_limit(base, context.managers, context.pool))
            .unwrap_or(i32::MAX)
            .saturating_add(*delta)
    };
    let change = CardHandLimitChange {
        origin: super::command_origin(behavior)?,
        target_uid: context.target_uid,
        delta: *delta,
        resulting_limit,
    };
    let command = if tuning {
        CardCommand::SetTuningHandLimit(change)
    } else {
        CardCommand::ChangeHandLimit(change)
    };
    Some(vec![RuleOp::Command(BattleCommand::Card(command))])
}

#[cfg(test)]
mod tests;
