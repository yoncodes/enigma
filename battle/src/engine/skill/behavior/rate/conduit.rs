use super::*;

pub(in super::super) fn supports_conduit_rate(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [_, _, rate, threshold, _, _, threshold_rate]
            if *rate >= 0 && *threshold > 0 && *threshold_rate >= 0
    )
}

pub(in super::super) fn supports_conduit_power_up(behavior: &ParsedBehavior) -> bool {
    conduit_power_up_args(behavior).is_some()
}

pub(super) fn conduit_power_up_ops(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let args = conduit_power_up_args(behavior)?;
    context.modifiers.attack_career = Some(args.attack_careers[0]);
    context.modifiers.additional_attack_career = Some(args.attack_careers[1]);
    let spent = args
        .consumed_power_ids
        .iter()
        .map(|power_id| {
            context
                .managers
                .conduit
                .power(context.source_team, *power_id)
        })
        .fold(0i32, i32::saturating_add);
    let mut rate = spent.saturating_mul(args.rate_per_power);
    for (threshold, bonus) in args.thresholds.into_iter().zip(args.threshold_bonuses) {
        if spent >= threshold {
            rate = rate.saturating_add(bonus);
        }
    }
    if rate != 0 {
        context.modifiers.rates.push(SkillRateModifier::fixed(
            0,
            behavior.spec.key.opcode,
            rate,
            true,
        ));
    }
    if spent >= args.thresholds[0] {
        context.modifiers.attack_attributes.push(args.critical_rate);
    }
    if spent >= args.thresholds[1] {
        context.modifiers.attack_attributes.push(args.penetration);
    }
    if spent >= args.thresholds[2] {
        context.modifiers.excess_crit_conversion_rate = context
            .modifiers
            .excess_crit_conversion_rate
            .saturating_add(args.excess_crit_conversion);
    }

    let origin = super::super::command_origin(behavior)?;
    Some(vec![
        RuleOp::Command(BattleCommand::Conduit(ConduitCommand::ClearPowers {
            origin,
            source_uid: context.source_uid,
            team: context.source_team,
            skill_id: context.active_skill_id,
            power_ids: args.consumed_power_ids,
        })),
        RuleOp::EffectMarker {
            target_uid: context.source_uid,
            effect_type: sonettobuf::effect_type_enum::EffectType::Twinspowerupcount as i32,
            effect_num: spent,
            effect_num1: None,
            config_effect: behavior.spec.key.opcode,
            reserve_id: None,
            reserve_str: None,
        },
    ])
}

struct ConduitPowerUpArgs {
    consumed_power_ids: Vec<i32>,
    attack_careers: [i32; 2],
    rate_per_power: i32,
    thresholds: [i32; 3],
    threshold_bonuses: [i32; 3],
    critical_rate: (AttrId, i32),
    penetration: (AttrId, i32),
    excess_crit_conversion: i32,
}

fn conduit_power_up_args(behavior: &ParsedBehavior) -> Option<ConduitPowerUpArgs> {
    let consumed_power_ids = behavior.arg_list(0)?.to_vec();
    let attack_careers = consumed_power_ids
        .iter()
        .copied()
        .filter(|power_id| *power_id > 0)
        .collect::<Vec<_>>();
    let [power_a, power_b] = attack_careers.as_slice() else {
        return None;
    };
    let args = ConduitPowerUpArgs {
        consumed_power_ids,
        attack_careers: [*power_a, *power_b],
        rate_per_power: behavior.arg(1)?,
        thresholds: [behavior.arg(2)?, behavior.arg(3)?, behavior.arg(4)?],
        threshold_bonuses: [behavior.arg(5)?, behavior.arg(6)?, behavior.arg(7)?],
        critical_rate: (AttrId::from_raw(behavior.arg(8)?)?, behavior.arg(9)?),
        penetration: (AttrId::from_raw(behavior.arg(10)?)?, behavior.arg(11)?),
        excess_crit_conversion: behavior.arg(12)?,
    };
    ((2..=3).contains(&args.consumed_power_ids.len())
        && args
            .consumed_power_ids
            .iter()
            .all(|id| (0..=8).contains(id))
        && args
            .consumed_power_ids
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            == args.consumed_power_ids.len()
        && args.rate_per_power >= 0
        && args.thresholds.iter().all(|threshold| *threshold > 0)
        && args.thresholds.windows(2).all(|pair| pair[0] < pair[1])
        && args.threshold_bonuses.iter().all(|bonus| *bonus >= 0)
        && args.critical_rate.0 == AttrId::CriticalRate
        && args.penetration.0 == AttrId::Penetration
        && args.excess_crit_conversion >= 0)
        .then_some(args)
}
