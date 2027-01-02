use crate::catalog::ConfiguredWinTarget;
use crate::engine::fight::rules::Side;
use sonettobuf::Fight;

use crate::engine::{
    manager::{BattleManagers, entity::RosterLane},
    round::state::RoundState,
    skill::target::TargetPool,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BattleOutcome {
    Victory,
    Defeat,
    OutOfRounds,
    Unfinished,
}

impl BattleOutcome {
    pub const fn winning_team(self) -> Option<i32> {
        match self {
            Self::Victory => Some(Side::Attacker.team_type()),
            Self::Defeat => Some(Side::Defender.team_type()),
            Self::OutOfRounds | Self::Unfinished => None,
        }
    }
}

fn team_defeated(team_type: i32, managers: &BattleManagers) -> bool {
    let roster = managers
        .entity
        .ordered_uids()
        .filter(|uid| managers.entity.team_type(*uid) == Some(team_type))
        .filter(|uid| managers.entity.roster_lane(*uid) == Some(RosterLane::Main))
        .collect::<Vec<_>>();
    !roster.is_empty()
        && roster.iter().all(|uid| managers.hp.current(*uid) <= 0)
        && (!Side::Defender.is(team_type)
            || roster.iter().all(|uid| {
                !managers
                    .entity
                    .has_pending_reserve_promotion(*uid, &managers.hp)
            }))
}

pub(crate) fn opponents_defeated(team_type: i32, managers: &BattleManagers) -> bool {
    let opponent_team = match team_type {
        1 => 2,
        2 => 1,
        _ => return false,
    };
    let roster = managers
        .entity
        .ordered_uids()
        .filter(|uid| managers.entity.team_type(*uid) == Some(opponent_team))
        .filter(|uid| managers.entity.roster_lane(*uid) == Some(RosterLane::Main))
        .collect::<Vec<_>>();
    !roster.is_empty() && roster.iter().all(|uid| managers.hp.current(*uid) <= 0)
}

pub(crate) fn defenders_defeated(_pool: &TargetPool, managers: &BattleManagers) -> bool {
    team_defeated(2, managers)
}

pub(crate) fn attackers_defeated(_pool: &TargetPool, managers: &BattleManagers) -> bool {
    team_defeated(1, managers)
}

pub(crate) fn battle_ended(fight: &Fight, pool: &TargetPool, managers: &BattleManagers) -> bool {
    battle_ended_for_battle_id(fight.battle_id.unwrap_or_default(), pool, managers)
}

pub(crate) fn should_advance_wave(
    fight: &Fight,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> bool {
    defenders_defeated(pool, managers) && !battle_ended(fight, pool, managers)
}

pub(crate) fn battle_ended_for_battle_id(
    battle_id: i32,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> bool {
    terminal_outcome_for_battle_id(battle_id, pool, managers).is_some()
}

pub(crate) fn terminal_outcome_for_battle_id(
    battle_id: i32,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> Option<BattleOutcome> {
    let cleared = || defenders_defeated(pool, managers) && !managers.wave.has_next_wave();
    let victory = match managers.catalog().battle_win_target(battle_id) {
        Some(ConfiguredWinTarget::Indicator { id, required }) => {
            managers.indicator.value(id) >= required
        }
        Some(ConfiguredWinTarget::Protect(model_id)) => {
            let mut protected = managers
                .entity
                .ordered_uids()
                .filter(|&uid| {
                    Side::Attacker.is(managers.entity.team_type(uid))
                        && managers.entity.model_id(uid) == Some(model_id)
                })
                .peekable();
            let cleared = cleared();
            if (cleared && protected.peek().is_none())
                || protected.any(|uid| managers.hp.current(uid) <= 0)
            {
                return Some(BattleOutcome::Defeat);
            }
            cleared
        }
        Some(ConfiguredWinTarget::AllSurvive) => {
            let cleared = cleared();
            if cleared
                && managers
                    .entity
                    .defeated_combatant_count(Side::Attacker.team_type(), &managers.hp)
                    > 0
            {
                return Some(BattleOutcome::Defeat);
            }
            cleared
        }
        Some(ConfiguredWinTarget::Immediate(model_id)) => target_model_defeated(model_id, managers),
        Some(ConfiguredWinTarget::RoundEnd(_)) => false,
        Some(ConfiguredWinTarget::EnemyHp { model_id, permille }) => {
            defender_models(model_id, managers).any(|uid| {
                let hp = managers.hp.get(uid);
                hp.max > 0
                    && i64::from(hp.current) * 1000 <= i64::from(hp.max) * i64::from(permille)
            })
        }
        None => cleared(),
    };
    if victory {
        return Some(BattleOutcome::Victory);
    }
    attackers_defeated(pool, managers).then_some(BattleOutcome::Defeat)
}

pub(crate) fn battle_outcome(
    fight: &Fight,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> BattleOutcome {
    let battle_id = fight.battle_id.unwrap_or_default();
    if let Some(outcome) = terminal_outcome_for_battle_id(battle_id, pool, managers) {
        return outcome;
    }
    if round_end_win_target_defeated(fight, managers) {
        return BattleOutcome::Victory;
    }
    if survival_round_reached(fight, managers) {
        return BattleOutcome::Victory;
    }
    if round_limit_reached(fight, managers) {
        BattleOutcome::OutOfRounds
    } else {
        BattleOutcome::Unfinished
    }
}

pub(crate) fn finish_if_battle_ended(
    state: &mut RoundState,
    fight: &Fight,
    pool: &TargetPool,
    managers: &BattleManagers,
) -> bool {
    if battle_ended(fight, pool, managers)
        || round_end_win_target_defeated(fight, managers)
        || survival_round_reached(fight, managers)
        || round_limit_reached(fight, managers)
    {
        state.is_finish = true;
        return true;
    }
    false
}

pub(crate) fn round_end_win_target_defeated(fight: &Fight, managers: &BattleManagers) -> bool {
    match managers
        .catalog()
        .battle_win_target(fight.battle_id.unwrap_or_default())
    {
        Some(ConfiguredWinTarget::RoundEnd(model_id)) => target_model_defeated(model_id, managers),
        _ => false,
    }
}

pub(crate) fn survival_round_reached(fight: &Fight, managers: &BattleManagers) -> bool {
    survival_round_reached_at(
        fight.battle_id.unwrap_or_default(),
        fight.cur_round.unwrap_or_default(),
        managers,
    )
}

pub(crate) fn survival_round_reached_at(
    battle_id: i32,
    round: i32,
    managers: &BattleManagers,
) -> bool {
    // Setup starts at 1, and each played round has already advanced the counter.
    managers
        .catalog()
        .battle_win_survival_round(battle_id)
        .is_some_and(|target_round| round > target_round)
}

pub(crate) fn round_limit_reached(fight: &Fight, managers: &BattleManagers) -> bool {
    round_limit_reached_at(fight.cur_round.unwrap_or_default(), managers)
}

pub(crate) fn round_limit_reached_at(round: i32, managers: &BattleManagers) -> bool {
    // Setup starts at 1, and each played round has already advanced the counter.
    managers
        .battle_rule
        .max_round()
        .is_some_and(|max_round| max_round > 0 && round > max_round)
}

fn defender_models(model_id: i32, managers: &BattleManagers) -> impl Iterator<Item = i64> + '_ {
    managers.entity.ordered_uids().filter(move |&uid| {
        Side::Defender.is(managers.entity.team_type(uid))
            && managers.entity.model_id(uid) == Some(model_id)
    })
}

fn target_model_defeated(model_id: i32, managers: &BattleManagers) -> bool {
    defender_models(model_id, managers).any(|uid| managers.hp.current(uid) <= 0)
}

#[cfg(test)]
mod tests;
