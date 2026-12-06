use super::{marker_balance, previous_balance};
use battle::tooling::scan::buff_act::registry::{BuffActKind, ParsedBuffAct, resolve_feature};
use sonettobuf::{BuffInfo, FightEntityInfo, FightRound, FightStep, effect_type_enum::EffectType};

pub(super) fn can_exclude_grant(
    round: &FightRound,
    index: usize,
    entity: &FightEntityInfo,
) -> bool {
    let (Some(uid), Some(capacity)) = (entity.uid, entity.ex_point_max) else {
        return false;
    };
    round.ex_point_info.iter().any(|state| {
        state.uid == Some(uid)
            && state.current_hp.is_some_and(|hp| hp > 0)
            && state.ex_point.is_some_and(|points| {
                points < capacity
                    || (points == capacity && bank_has_room(round, index, entity, uid))
            })
    }) && entity.buffs.iter().all(permits_gain)
        && round
            .fight_step
            .iter()
            .chain(&round.next_round_begin_step)
            .enumerate()
            .all(|(step_index, step)| preserves_observation(step, uid, step_index > index))
}

fn bank_has_room(round: &FightRound, index: usize, entity: &FightEntityInfo, uid: i64) -> bool {
    entity.buffs.iter().any(|buff| {
        let Some(instance) = buff.uid else {
            return false;
        };
        let Some(capacity) = features(buff)
            .into_iter()
            .flatten()
            .find(|feature| {
                feature.kind == Some(BuffActKind::DeviceExPointOverflowBank)
                    && feature.arguments_supported
            })
            .and_then(|feature| feature.args.first().copied())
        else {
            return false;
        };
        let key = (uid, instance);
        let Some(mut balance) = round.fight_step[..=index]
            .iter()
            .rev()
            .find_map(|step| previous_balance(step, key))
        else {
            return false;
        };
        balance < capacity
            && round.fight_step[index + 1..]
                .iter()
                .chain(&round.next_round_begin_step)
                .all(|step| bank_is_retained(step, key, &mut balance))
    })
}

fn bank_is_retained(step: &FightStep, key: (i64, i64), balance: &mut i32) -> bool {
    step.act_effect.iter().all(|effect| {
        if effect.effect_type == Some(EffectType::Buffdel as i32)
            && effect.target_id == Some(key.0)
            && effect.buff.as_ref().and_then(|buff| buff.uid) == Some(key.1)
        {
            return false;
        }
        if let Some((instance, next)) = marker_balance(effect)
            && instance == key
        {
            if next < *balance {
                return false;
            }
            *balance = next;
        }
        effect
            .fight_step
            .as_ref()
            .is_none_or(|child| bank_is_retained(child, key, balance))
    })
}

fn preserves_observation(step: &FightStep, uid: i64, after_grant: bool) -> bool {
    step.act_effect.iter().all(|effect| {
        if effect.target_id == Some(uid) {
            let kind = effect
                .effect_type
                .and_then(|value| EffectType::try_from(value).ok());
            if matches!(
                kind,
                Some(EffectType::Expointmaxadd | EffectType::Expointcantadd)
            ) || effect.buff.as_ref().is_some_and(|buff| !permits_gain(buff))
            {
                return false;
            }
            if after_grant {
                match kind {
                    Some(EffectType::Expointfix | EffectType::Expointdel) => return false,
                    Some(EffectType::Expointchange)
                        if effect.effect_num.is_none_or(|delta| delta < 0) =>
                    {
                        return false;
                    }
                    _ => {}
                }
            }
        }
        effect
            .fight_step
            .as_ref()
            .is_none_or(|child| preserves_observation(child, uid, after_grant))
    })
}

fn permits_gain(buff: &BuffInfo) -> bool {
    features(buff).is_some_and(|mut features| {
        features.all(|feature| {
            !matches!(
                feature.kind,
                Some(BuffActKind::ExPointCantAdd | BuffActKind::TransferAddExPoint)
            )
        })
    })
}

fn features(buff: &BuffInfo) -> Option<impl Iterator<Item = ParsedBuffAct>> {
    let game = config::configs::get();
    let row = game.skill_buff.get(buff.buff_id?)?;
    Some(
        row.features
            .split('|')
            .filter_map(|raw| resolve_feature(Some(game), raw)),
    )
}
