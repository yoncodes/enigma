use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent},
    fight::versions::FightVersion,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffDurationAdvance},
        hp::{HpCommand, HpHeal, HpHealKind},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

use super::registry::BuffActKind;

pub fn round_start(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !supports(BuffActKind::Cure, &subscriber.args) {
        return None;
    }
    if !matches!(
        event,
        BattleEvent::RoundStart | BattleEvent::Kind(EventKind::RoundStart)
    ) {
        return Some(Vec::new());
    }
    let opcode = subscriber.key.definition.opcode;
    let publishes_activation = managers.fight_version() == FightVersion::V7;
    let config_effect = if publishes_activation { 0 } else { opcode };
    let Some(heal) = heal_command(managers, subscriber, config_effect) else {
        return Some(Vec::new());
    };
    let activation = publishes_activation.then_some(RuleOp::BuffFeatureMarker(
        crate::engine::manager::buff::BuffMarkerResult::new(
            subscriber.owner_uid,
            EffectType::Cure as i32,
            subscriber.buff_id,
            opcode,
        ),
    ));
    Some(
        activation
            .into_iter()
            .chain([RuleOp::Command(BattleCommand::Hp(heal))])
            .collect(),
    )
}

pub fn advanced(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !supports(BuffActKind::AdvancedCure, &subscriber.args) {
        return None;
    }
    if !matches!(
        event,
        BattleEvent::RoundStart | BattleEvent::Kind(EventKind::RoundStart) | BattleEvent::Hit(_)
    ) {
        return Some(Vec::new());
    }
    let attacked = matches!(event, BattleEvent::Hit(_));
    // A holder killed by the hit is not healed back; revival is its own act.
    if attacked
        && (event.target_uid() != Some(subscriber.owner_uid)
            || managers.hp.current(subscriber.owner_uid) <= 0
            || managers
                .hp
                .current(subscriber.owner_uid)
                .saturating_mul(1000)
                >= managers
                    .hp
                    .max(subscriber.owner_uid)
                    .saturating_mul(subscriber.args[3]))
    {
        return Some(Vec::new());
    }
    let opcode = subscriber.key.definition.opcode;
    let is_v7 = managers.fight_version() == FightVersion::V7;
    let config_effect = if is_v7 { 0 } else { opcode };
    let Some(command) = heal_command(managers, subscriber, config_effect) else {
        return Some(Vec::new());
    };
    let mut ops = (0..subscriber.amount.max(1))
        .map(|_| RuleOp::Command(BattleCommand::Hp(command)))
        .collect::<Vec<_>>();
    if attacked {
        let take_stage = managers
            .buff
            .duration_stage(subscriber.owner_uid, subscriber.buff_uid)?;
        let advance = BuffDurationAdvance::new(
            take_stage,
            vec![subscriber.owner_uid],
            Some(vec![subscriber.buff_uid]),
        )?;
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::AdvanceDuration(advance),
        )));
    } else if is_v7 {
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::SetAmount(crate::engine::manager::buff::BuffSetAmount {
                origin: super::command_origin(subscriber)?,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                amount: crate::engine::manager::buff::BuffAmount::Layer(subscriber.amount.max(1)),
            }),
        )));
    }
    Some(ops)
}

pub(crate) fn heal_command(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    config_effect: i32,
) -> Option<HpCommand> {
    heal_command_scaled(managers, subscriber, config_effect, 1000)
}

pub(crate) fn heal_command_scaled(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    config_effect: i32,
    rate: i32,
) -> Option<HpCommand> {
    if rate <= 0 {
        return None;
    }
    let source_uid = if subscriber.source_uid != 0 {
        subscriber.source_uid
    } else {
        subscriber.owner_uid
    };
    let kind = super::subscriber_kind(subscriber)?;
    let base = match kind {
        BuffActKind::Cure => subscriber
            .args
            .chunks_exact(3)
            .try_fold(0_i32, |sum, chunk| {
                let attr = AttrId::from_raw(chunk[1])?;
                let scaled =
                    (i128::from(managers.origin_attribute(subscriber.owner_uid, attr).max(0))
                        * i128::from(chunk[2])
                        * i128::from(rate)
                        / 1_000_000)
                        .clamp(0, i128::from(i32::MAX)) as i32;
                Some(sum.saturating_add(scaled))
            })?,
        BuffActKind::AdvancedCure => {
            let [_mode, raw_attr, permille, _threshold] = subscriber.args.as_slice() else {
                return None;
            };
            (i128::from(
                managers
                    .origin_attribute(source_uid, AttrId::from_raw(*raw_attr)?)
                    .max(0),
            ) * i128::from(*permille)
                * i128::from(rate)
                / 1_000_000)
                .clamp(0, i128::from(i32::MAX)) as i32
        }
        _ => return None,
    };
    let amount = crate::engine::damage::handler::modified_heal(
        base,
        source_uid,
        subscriber.owner_uid,
        managers,
        &[],
    );
    (amount > 0).then(|| {
        HpCommand::Heal(HpHeal {
            origin: super::command_origin(subscriber).expect("registered Cure buff act"),
            source_uid,
            target_uid: subscriber.owner_uid,
            amount,
            config_effect,
            kind: HpHealKind::Normal,
        })
    })
}

pub fn supports(kind: BuffActKind, args: &[i32]) -> bool {
    match kind {
        BuffActKind::Cure => {
            !args.is_empty()
                && args.len().is_multiple_of(3)
                && args
                    .chunks_exact(3)
                    .all(|chunk| AttrId::from_raw(chunk[1]).is_some() && chunk[2] > 0)
        }
        BuffActKind::AdvancedCure => matches!(
            args,
            [_, raw_attr, permille, threshold]
                if AttrId::from_raw(*raw_attr).is_some() && *permille > 0 && *threshold > 0
        ),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
