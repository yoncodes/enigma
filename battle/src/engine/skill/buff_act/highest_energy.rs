use super::registry::{BuffActKind, RuntimeContext};
use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffActInfoMarkerResult, BuffCommand, BuffSetState},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        target::TargetPool,
    },
};

fn value_at(history: &str, round: i32) -> Option<i32> {
    if round < 1 {
        return None;
    }
    history.split('|').find_map(|record| {
        let (turn, energy) = record.split_once('#')?;
        let amount = energy.parse::<i32>().ok()?;
        (turn.parse::<i32>().ok()? == round && amount >= 0).then_some(amount)
    })
}

/// R006 FightASFDHelper reads the first normal ally with a matching round,
/// including a recorded zero. The prepared spell itself can have a side UID.
pub(crate) fn previous(
    managers: &BattleManagers,
    pool: &TargetPool,
    source_uid: i64,
    current_round: i32,
) -> Option<i32> {
    let previous = current_round.checked_sub(1)?;
    pool.main_allies(source_uid)
        .iter()
        .filter(|ally| !pool.is_special(ally.uid) && managers.hp.current(ally.uid) > 0)
        .find_map(|ally| {
            let (uid, act, _) = managers
                .buff
                .buff_act_carrier(ally.uid, BuffActKind::NoUseCardEnergyRecordByRound)?;
            let buff = managers.buff.snapshot(ally.uid, uid)?;
            buff.act_info
                .iter()
                .filter(|info| info.act_id == Some(act))
                .find_map(|info| value_at(info.str_param.as_deref()?, previous))
        })
}

pub(crate) fn record(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let subscriber = context.subscriber;
    let (team, round) = match context.event? {
        BattleEvent::ActionQueueCommitted {
            team,
            current_round,
            ..
        }
        | BattleEvent::EmptyActionAreaResolving {
            team,
            current_round,
            ..
        } => (*team, *current_round),
        _ => return Some(Vec::new()),
    };
    let owner = subscriber.owner_uid;
    if round < 1
        || team != subscriber.team_type
        || !subscriber.owner_alive
        || context.pool.is_special(owner)
        || context.pool.is_reserve(owner)
    {
        return Some(Vec::new());
    }
    // Queue submission has already removed played cards and resolved adjacent
    // merges. Energy on remaining cards is cleared later by Impromptu settlement.
    let maximum = context
        .managers
        .card
        .hand()
        .iter()
        .filter_map(|card| card.energy)
        .max()
        .unwrap_or_default()
        .max(0);
    let act_id = subscriber.key.definition.opcode;
    let mut infos = context
        .managers
        .buff
        .snapshot(owner, subscriber.buff_uid)?
        .act_info;
    let old = infos.iter().find(|info| info.act_id == Some(act_id));
    let last = old
        .and_then(|info| info.str_param.as_deref())
        .and_then(|history| value_at(history, round - 1));
    // During the current action the previous round still supplies the card.
    let record = match last {
        Some(value) => format!("{}#{value}|{round}#{maximum}", round - 1),
        None => format!("{round}#{maximum}"),
    };
    if old.and_then(|info| info.str_param.as_deref()) == Some(record.as_str()) {
        return Some(Vec::new());
    }
    let mut entry = old.cloned().unwrap_or_default();
    entry.act_id = Some(act_id);
    entry.str_param = Some(record.clone());
    let params = entry.param.clone();
    if let Some(current) = infos.iter_mut().find(|info| info.act_id == Some(act_id)) {
        *current = entry;
    } else {
        infos.push(entry);
    }
    let state = BuffSetState {
        origin: super::command_origin(subscriber)?,
        target_uid: owner,
        buff_uid: subscriber.buff_uid,
        ex_info: None,
        params: None,
        act_info: Some(infos),
    };
    Some(vec![
        RuleOp::Command(BattleCommand::Buff(BuffCommand::SetInternalState(state))),
        RuleOp::BuffActInfoMarker(BuffActInfoMarkerResult {
            target_uid: owner,
            buff_uid: subscriber.buff_uid,
            act_id,
            params,
            str_param: Some(record),
            team_type: 0,
        }),
    ])
}
