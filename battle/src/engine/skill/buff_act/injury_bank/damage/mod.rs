use crate::engine::{
    damage::scale_permille,
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffMarkerResult, BuffSetState},
        entity::RosterLane,
        hp::{HpCommandError, HpHeal, HpHealKind},
    },
    skill::buff_act::{feature_command_origin, wire},
};

pub(crate) struct Gain {
    pub(crate) update: BuffCommand,
    pub(crate) marker: BuffMarkerResult,
    pub(crate) heals: Vec<HpHeal>,
    pub(crate) remaining_crossings: usize,
}

pub(crate) fn plan(
    managers: &BattleManagers,
    uid: i64,
    loss: i32,
) -> Result<Option<Gain>, HpCommandError> {
    if loss <= 0 {
        return Ok(None);
    }
    let Some(feature) = super::feature(managers, uid) else {
        return Ok(None);
    };
    let [act, attr, cap, _, threshold, heal, store] = feature.values.as_slice() else {
        return Err(HpCommandError::InvalidHpLossState);
    };
    if AttrId::from_raw(*attr) != Some(AttrId::Hp)
        || *cap <= 0
        || *threshold <= 0
        || *heal <= 0
        || *store <= 0
    {
        return Err(HpCommandError::InvalidHpLossState);
    }
    let max_hp = managers.hp.max(uid);
    let state = super::read_state(managers, &feature).unwrap_or(super::InjuryBankState {
        current: 0,
        cap: scale_permille(max_hp, *cap),
    });
    let stored = scale_permille(loss, *store).min((state.cap - state.current).max(0));
    if stored <= 0 {
        return Ok(None);
    }
    let threshold = scale_permille(max_hp, *threshold);
    let next = state.current + stored;
    let (heals, remaining_crossings) = if threshold > 0 {
        let settled = state.current / threshold;
        (next / threshold - settled, state.cap / threshold - settled)
    } else {
        (0, 0)
    };
    let origin = feature_command_origin(&feature).ok_or(HpCommandError::InvalidHpLossState)?;
    let amount = scale_permille(max_hp, *heal);
    let team = managers.entity.team_type(uid);
    let heal_commands = (0..heals)
        .flat_map(|_| managers.entity.ordered_uids())
        .filter(|ally| {
            amount > 0
                && team.is_some()
                && managers.entity.team_type(*ally) == team
                && matches!(
                    managers.entity.roster_lane(*ally),
                    Some(RosterLane::Main | RosterLane::Reserve | RosterLane::Special)
                )
                && managers.hp.current(*ally) > 0
        })
        .map(|ally| HpHeal {
            origin,
            source_uid: uid,
            target_uid: ally,
            amount,
            config_effect: *act,
            kind: HpHealKind::Normal,
        })
        .collect();
    let marker = wire::find(*act, &feature.act_type)
        .and_then(|wire| wire.markers(wire::WirePhase::Refresh).first())
        .ok_or(HpCommandError::InvalidHpLossState)?;
    Ok(Some(Gain {
        update: BuffCommand::SetState(BuffSetState {
            ex_info: None,
            origin,
            target_uid: uid,
            buff_uid: feature.buff_uid,
            params: Some(format!("{act}#{next}#{}", state.cap)),
            act_info: None,
        }),
        marker: BuffMarkerResult {
            target_uid: uid,
            effect_type: *marker,
            effect_num: stored,
            buff_act_id: 0,
            team_type: 0,
        },
        heals: heal_commands,
        remaining_crossings: usize::try_from(remaining_crossings)
            .map_err(|_| HpCommandError::InvalidHpLossState)?,
    }))
}

#[cfg(test)]
mod tests;
