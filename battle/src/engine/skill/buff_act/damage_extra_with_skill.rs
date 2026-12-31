use super::registry::RuntimeContext;
use crate::engine::{
    damage::{DamageFormulaInput, calculate_genesis, modifiers},
    entity::attr::AttrId,
    event::payload::BattleEvent,
    manager::hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    skill::rule::output::{BattleCommand, RuleOp},
};
use sonettobuf::effect_type_enum::EffectType;

pub(super) fn supports(args: &[i32]) -> bool {
    matches!(args, [0, 102, rate] if *rate > 0)
}

pub(super) fn after_damage(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let BattleEvent::SkillAction(action) = context.event? else {
        return None;
    };
    let sub = context.subscriber;
    let [0, 102, rate] = sub.args.as_slice() else {
        return None;
    };
    if !sub.owner_alive || action.source_uid != sub.owner_uid || !action.is_attack {
        return Some(Vec::new());
    }
    let managers = context.managers;
    let origin = super::command_origin(sub)?;
    // Counted ammunition spends one charge per attack in the bullet lane.
    // Only actual layers multiply the damage of a timed status.
    let layers = managers.buff.instance_layers(sub.owner_uid, sub.buff_uid);
    let attack = managers.origin_attribute(sub.owner_uid, AttrId::Attack);
    let mut ops = Vec::new();
    for &target_uid in &action.attacked_target_uids {
        if managers.hp.current(target_uid) <= 0
            || context.pool.team_type(target_uid) == Some(sub.team_type)
        {
            continue;
        }
        let amount = calculate_genesis(DamageFormulaInput::genesis(
            attack,
            rate.saturating_mul(layers),
            modifiers::genesis_multiplier(
                managers,
                sub.owner_uid,
                target_uid,
                modifiers::GenesisSource::Direct,
            ),
        ))
        .amount;
        if amount <= 0 {
            continue;
        }
        ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
            HpDamage {
                origin,
                source_uid: sub.owner_uid,
                target_uid,
                amount,
                config_effect: 0,
                effect_kind: DamageEffectKind::Genesis,
                typed_attack: None,
                leech: None,
                assassinate: false,
                ignore_riposte: action.ignore_riposte,
                hurt: HurtInfoData {
                    from_uid: sub.owner_uid,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: action.skill_id,
                    damage_from: HurtDamageFromType::Buff,
                    buff_act_id: sub.key.definition.opcode,
                    buff_uid: sub.buff_uid,
                    hurt_effect_type: EffectType::Origindamage as i32,
                    display_amount: Some(amount),
                },
            },
        ))));
    }
    Some(ops)
}
