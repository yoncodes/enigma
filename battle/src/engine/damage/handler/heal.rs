use crate::engine::{
    damage::scale_permille,
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        hp::{HpCommand, HpHeal, HpHealKind},
    },
    skill::{
        behavior::BehaviorOpContext,
        buff_act::{
            cure_correct::{self, CureSource},
            registry::HealingTaken,
        },
        effect::ParsedBehavior,
        rule::{
            CommandOrigin,
            output::{BattleCommand, RuleOp},
        },
        target::TargetPool,
    },
};

pub(super) fn is_full_restore(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [0 | 1, raw_attr, 1000] if AttrId::from_raw(*raw_attr) == Some(AttrId::Hp)
    )
}

mod missing_hp;
pub use missing_hp::MissingHpHeal;

pub(super) fn noncritical_ops(
    context: BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    origin: CommandOrigin,
) -> Option<Vec<RuleOp>> {
    let [mode, raw_attr, rate] = behavior.args.as_slice() else {
        return None;
    };
    let source_uid = context.source_uid;
    let target_uid = context.target_uid;
    let attr = AttrId::from_raw(*raw_attr)?;
    let basis_uid = if *mode == 0 { source_uid } else { target_uid };
    let repeats = context.transfer_count.max(0);
    if repeats > 1 && attr == AttrId::LostHp {
        let heal = MissingHpHeal {
            origin,
            source_uid,
            target_uid,
            basis_uid,
            rate: *rate,
            config_effect: behavior.config_effect,
            healing_done: attack_healing_done(&context.modifiers.attack_attributes),
        };
        return Some(
            (0..repeats)
                .map(|_| RuleOp::Command(BattleCommand::MissingHpHeal(heal)))
                .collect(),
        );
    }
    let basis = context.managers.origin_attribute(basis_uid, attr);
    let base = scale_permille(basis, *rate);
    let amount = if matches!(
        context.event,
        Some(crate::engine::event::payload::BattleEvent::EntityDied(_))
    ) {
        base
    } else {
        modified(
            base,
            source_uid,
            target_uid,
            context.managers,
            &context.modifiers.attack_attributes,
        )
    };
    if amount <= 0 {
        return Some(Vec::new());
    }
    let heal = HpCommand::Heal(HpHeal {
        origin,
        source_uid,
        target_uid,
        amount,
        config_effect: behavior.config_effect,
        kind: HpHealKind::Normal,
    });
    Some(
        (0..repeats)
            .map(|_| RuleOp::Command(BattleCommand::Hp(heal)))
            .collect(),
    )
}

fn attack_healing_done(attributes: &[(AttrId, i32)]) -> i32 {
    attributes
        .iter()
        .filter(|(attr, _)| *attr == AttrId::HealingDone)
        .map(|(_, delta)| *delta)
        .sum()
}

pub(super) fn two_attribute_amount(
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
    attack_attributes: &[(AttrId, i32)],
    behavior: &ParsedBehavior,
) -> Option<i32> {
    let [_, _, missing_rate, _, _, source_hp_rate] = behavior.args.as_slice() else {
        return None;
    };
    let target = managers.hp.get(target_uid);
    let base = scale_permille((target.max - target.current).max(0), *missing_rate)
        .saturating_add(scale_permille(managers.hp.max(source_uid), *source_hp_rate));
    Some(modified(
        base,
        source_uid,
        target_uid,
        managers,
        attack_attributes,
    ))
}

pub(crate) fn modified(
    base: i32,
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
    attack_attributes: &[(AttrId, i32)],
) -> i32 {
    modified_for(
        base,
        source_uid,
        target_uid,
        managers,
        attack_attributes,
        Some(CureSource::Skill),
    )
}

pub(crate) fn modified_status_heal(
    base: i32,
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
) -> i32 {
    modified_for(
        base,
        source_uid,
        target_uid,
        managers,
        &[],
        Some(CureSource::Status),
    )
}

pub(in crate::engine::damage) fn modified_for(
    base: i32,
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
    attack_attributes: &[(AttrId, i32)],
    source: Option<CureSource>,
) -> i32 {
    if base <= 0 {
        return 0;
    }
    let (healing_done, healing_taken, cure_up) =
        modifier_rates(source_uid, target_uid, managers, source);
    let healing_done = healing_done.saturating_add(attack_healing_done(attack_attributes));
    if healing_done <= 0 || healing_taken <= 0 || cure_up <= 0 {
        return 0;
    }
    let healing = ((i128::from(base) * i128::from(healing_done) * i128::from(healing_taken))
        / 1_000_000)
        .clamp(0, i128::from(i32::MAX)) as i32;
    scale_permille(healing, cure_up).max(1)
}

pub(crate) fn modified_fraction(
    base_numerator: i128,
    base_denominator: i128,
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
    final_multiplier: super::critical::CriticalHealMultiplier,
) -> i32 {
    if base_numerator <= 0 || base_denominator <= 0 {
        return 0;
    }
    let base = (base_numerator / base_denominator).clamp(1, i128::from(i32::MAX)) as i32;
    // The shell retrieval buff supplies this fractional heal and its own critical roll.
    final_multiplier.apply(modified_status_heal(base, source_uid, target_uid, managers))
}

fn modifier_rates(
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
    source: Option<CureSource>,
) -> (i32, i32, i32) {
    let healing_done = managers.attribute.get(source_uid, AttrId::HealingDone)
        + managers
            .buff
            .attribute_delta(source_uid, AttrId::HealingDone)
        + crate::engine::skill::buff_act::attr_from_entity::active_delta(
            managers,
            source_uid,
            AttrId::HealingDone,
        );
    let (healing_taken, cure_up_delta) = healing_taken_terms(target_uid, managers, source);
    (
        1000_i32.saturating_add(healing_done).max(0),
        1000_i32.saturating_add(healing_taken).max(0),
        1000_i32.saturating_add(cure_up_delta).max(0),
    )
}

pub(super) fn healing_taken_terms(
    target_uid: i64,
    managers: &BattleManagers,
    source: Option<CureSource>,
) -> (i32, i32) {
    let target = managers.hp.get(target_uid);
    let missing_permille = if target.max > 0 {
        ((i64::from((target.max - target.current).max(0)) * 1000) / i64::from(target.max))
            .clamp(0, i64::from(i32::MAX)) as i32
    } else {
        0
    };
    let mut sum = 0_i32;
    let mut lowest: Option<i32> = None;
    let mut multiplier_sum = 0_i32;
    for feature in managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| feature.owner_uid == target_uid)
    {
        let Some(term) = feature.act_id().and_then(|opcode| {
            crate::engine::skill::buff_act::registry::healing_taken(opcode, &feature.act_type)
        }) else {
            continue;
        };
        match term {
            HealingTaken::CureCorrect => {
                if let Some(source) = source {
                    sum = sum.saturating_add(cure_correct::correction(&feature, source));
                }
            }
            HealingTaken::Sum(read) => {
                sum = sum.saturating_add(read(&feature, missing_permille).unwrap_or_default());
            }
            HealingTaken::Lowest(read) => {
                if let Some(value) = read(&feature, missing_permille) {
                    lowest = Some(lowest.map_or(value, |current| current.min(value)));
                }
            }
            HealingTaken::MultiplierSum(read) => {
                multiplier_sum = multiplier_sum
                    .saturating_add(read(&feature, missing_permille).unwrap_or_default());
            }
        }
    }
    (
        sum.saturating_add(lowest.unwrap_or_default()),
        multiplier_sum,
    )
}

pub(super) fn amount(
    source_uid: i64,
    target_uid: i64,
    pool: &TargetPool,
    managers: &BattleManagers,
    attack_attributes: &[(AttrId, i32)],
    is_crit: bool,
    behavior: &ParsedBehavior,
) -> Option<i32> {
    let amount = if let [mode, attr_id, rate] = behavior.args.as_slice() {
        let basis_uid = if *mode == 0 { source_uid } else { target_uid };
        let attr_id = AttrId::from_raw(*attr_id)?;
        let basis = managers.origin_attribute(basis_uid, attr_id);
        let base = scale_permille(basis, *rate);
        if is_full_restore(behavior) {
            base
        } else {
            modified(base, source_uid, target_uid, managers, attack_attributes)
        }
    } else {
        behavior.args.first().copied()?
    };
    Some(if is_crit && !is_full_restore(behavior) {
        super::critical::heal_multiplier(source_uid, target_uid, pool, managers).apply(amount)
    } else {
        amount
    })
}

#[cfg(test)]
#[path = "heal/tests.rs"]
mod tests;
