use super::*;
use crate::engine::skill::{
    buff_act::assassination::{self, AssassinationModifier},
    rule::CommandOrigin,
};

pub(crate) struct Handler;

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    let &[group, increment, base, threshold, enhanced, critical] = behavior.args.as_slice() else {
        return false;
    };
    (behavior.raw_args.is_empty() || behavior.raw_arity == 6)
        && group > 0
        && increment > 0
        && base > 0
        && threshold > 0
        && enhanced >= increment
        && critical >= threshold
}

impl BehaviorHandler for Handler {
    fn emit_ops(
        mut context: BehaviorOpContext<'_>,
        behavior: &ParsedBehavior,
    ) -> Option<Vec<RuleOp>> {
        let params = behavior.args.as_slice().try_into().ok()?;
        let modifier = assassination::target_modifier(
            context.managers,
            context.source_uid,
            context.target_uid,
            context.target.active_skill_assassinate,
            None,
            None,
        );
        let origin = crate::engine::skill::behavior::command_origin(behavior)?;
        Some(attack(
            &mut context,
            params,
            modifier,
            origin,
            behavior.config_effect,
        ))
    }
}

fn attack(
    context: &mut BehaviorOpContext<'_>,
    params: [i32; 6],
    modifier: AssassinationModifier,
    origin: CommandOrigin,
    config_effect: i32,
) -> Vec<RuleOp> {
    let [group, increment, base, threshold, enhanced, critical] = params;
    let source = context.source_uid;
    let target = context.target_uid;
    let managers = context.managers;
    let count = managers.buff.buff_group_amount(target, group);
    if count <= 0 || managers.hp.current(target) <= 0 {
        return Vec::new();
    }
    let per_stack = if count >= threshold {
        enhanced
    } else {
        increment
    };
    let rate = base.saturating_add(count.saturating_mul(per_stack));
    let performs_extra_action = crate::engine::skill::action::performs_extra_action(
        context.target.active_card_index,
        context.target.active_skill_mode,
        context.target.extra_skill_kind,
    );
    let runtime = origin::OriginRuntime {
        managers,
        pool: context.pool,
        performs_extra_action,
        origin_damage_rate_bonus: context
            .modifiers
            .origin_damage_rate_bonus
            .saturating_add(modifier.genesis_damage_bonus),
    };
    let skill = context.target.active_skill_id;
    let attack_attributes = context.modifiers.origin_attack_attributes(target);
    let is_crit = count >= critical
        && context.determinism.roll_hidden_crit(
            skill,
            source,
            target,
            crit_chance(source, target, context.pool, managers, &attack_attributes),
        );
    let crit_multiplier = if is_crit {
        origin::critical_multiplier(source, target, runtime, &attack_attributes)
    } else {
        1000
    };
    let attack = managers.origin_attribute(source, AttrId::Attack);
    let amount = origin::scaled_genesis(
        source,
        target,
        runtime,
        crit_multiplier,
        is_crit,
        attack,
        rate,
    )
    .amount;
    if amount <= 0 {
        return Vec::new();
    }
    let effect = if is_crit {
        EffectType::Origincrit
    } else {
        EffectType::Origindamage
    };
    vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
        HpDamage {
            origin,
            source_uid: source,
            target_uid: target,
            amount,
            config_effect,
            effect_kind: DamageEffectKind::Genesis,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: source,
                is_crit,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: context.active_skill_id,
                skill_id: skill,
                damage_from: HurtDamageFromType::SkillEffect,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: effect as i32,
                display_amount: None,
            },
            leech: None,
        },
    )))]
}
