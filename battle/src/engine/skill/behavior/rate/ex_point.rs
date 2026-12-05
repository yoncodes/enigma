use super::*;

pub(in super::super) fn supports_consume_ex_point_add_attr(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [attr, per_point, ally_gain, double_at, multiplier_attr, multiplier]
            if AttrId::from_raw(*attr) == Some(AttrId::UltimateMight)
                && *per_point > 0
                && *ally_gain > 0
                && *double_at > 0
                && AttrId::from_raw(*multiplier_attr) == Some(AttrId::UltimateMightMultiplier)
                && *multiplier >= 0
    )
}

pub(super) fn consume_ex_point_ops(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    if context.event.is_some() {
        return None;
    }
    let [_, _, ally_gain, _, _, _] = behavior.args.as_slice() else {
        return None;
    };
    let action_source_uid = if context.target.active_skill_source_uid != 0 {
        context.target.active_skill_source_uid
    } else {
        context.source_uid
    };
    let action_skill_id = if context.target.active_skill_id != 0 {
        context.target.active_skill_id
    } else {
        context.active_skill_id
    };
    let base_cost = context.target.action_moxie_cost.unwrap_or_else(|| {
        context
            .pool
            .catalog()
            .skill_big_skill_point(action_skill_id)
            .max(0)
    });
    let additional_moxie = context
        .managers
        .ex_point
        .get(action_source_uid)
        .saturating_sub(base_cost)
        .max(0);
    let first_consumption = context.target.additional_moxie == 0;
    if first_consumption {
        context.target.additional_moxie = additional_moxie;
    }
    let additional_moxie = context.target.additional_moxie.max(0);
    if !emit(
        context.modifiers,
        context.source_uid,
        context.target_uid,
        Some(context.managers),
        context.active_skill_id,
        additional_moxie,
        behavior,
    ) {
        return None;
    }
    if additional_moxie == 0 {
        return Some(Vec::new());
    }
    let origin = super::super::command_origin(behavior)?;
    let mut ops = first_consumption
        .then_some(RuleOp::DebitUltimate {
            action: SkillRequest {
                source_uid: action_source_uid,
                skill_id: action_skill_id,
            },
            cost: ExPointCommand::Spend(ExPointChange {
                origin,
                source_uid: action_source_uid,
                target_uid: action_source_uid,
                delta: -additional_moxie,
                config_effect: 0,
                effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
            }),
        })
        .into_iter()
        .collect::<Vec<_>>();
    if *ally_gain <= 0 {
        return Some(ops);
    }
    let candidates = context
        .pool
        .main_allies(action_source_uid)
        .iter()
        .filter(|ally| ally.uid != action_source_uid)
        .map(|ally| (ally.uid, ally.position))
        .collect::<Vec<_>>();
    if !candidates.is_empty() {
        ops.extend((0..additional_moxie).map(|_| {
            RuleOp::Command(BattleCommand::LowestExPoint(LowestExPointChange {
                origin,
                source_uid: action_source_uid,
                candidates: candidates.clone(),
                delta: *ally_gain,
                config_effect: 0,
                effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
            }))
        }));
    }
    Some(ops)
}
