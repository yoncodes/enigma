use super::{bank_marker_uid, conduit_holders, configured_grants, granted_uids, owned};
use battle::tooling::{
    replay::{ConditionOutcomes, ReplayBattle},
    scan::{ConditionDriver, SetupStage, SkillEffectCatalog},
};
use sonettobuf::{ActEffect, FightRound, FightStep, FightTeam, effect_type_enum::EffectType};

mod observability;

pub(in super::super) fn round_start_outcomes(
    runtime: &ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    earlier: &[FightRound],
) -> Vec<ConditionOutcomes> {
    let mut skills = configured_grants(catalog);
    let (Some(rule), None) = (skills.next(), skills.next()) else {
        return Vec::new();
    };
    let Some((index, holders)) = observed_group(catalog, round) else {
        return Vec::new();
    };
    conduit_holders(round)
        .into_iter()
        .filter_map(|source_uid| {
            let entity = runtime.entity_info(source_uid)?;
            let count = rule.count(&entity, runtime.uses_current_round_setup());
            if count == 0 {
                return None;
            }
            let passes =
                observed_passes(round, earlier, index, &holders, &entity, rule.amount, count)?;
            Some(rule.outcomes(source_uid, passes, count))
        })
        .collect()
}

pub(super) fn observed_passes(
    round: &FightRound,
    earlier: &[FightRound],
    index: usize,
    holders: &[i64],
    entity: &sonettobuf::FightEntityInfo,
    amount: i32,
    count: usize,
) -> Option<usize> {
    let uid = entity.uid?;
    let mut receipts = round.fight_step[index]
        .act_effect
        .iter()
        .zip(holders)
        .filter(|(_, holder)| **holder == uid);
    if let Some((effect, _)) = receipts.next() {
        if receipts.next().is_some() {
            return None;
        }
        let child = effect.fight_step.as_ref()?;
        let receipts = child.act_effect.iter().collect::<Vec<_>>();
        return passes_from_receipts(round, earlier, index, &receipts, entity, amount, count);
    }
    passes_from_receipts(round, earlier, index, &[], entity, amount, count)
}

pub(super) fn passes_from_receipts(
    round: &FightRound,
    earlier: &[FightRound],
    index: usize,
    receipts: &[&ActEffect],
    entity: &sonettobuf::FightEntityInfo,
    amount: i32,
    count: usize,
) -> Option<usize> {
    if receipts.is_empty() {
        return observability::can_exclude_grant(round, index, entity).then_some(0);
    }
    let before = &round.fight_step[..index];
    if count == 1 {
        return proves_grant(receipts, before, earlier, amount).then_some(1);
    }
    let points = owned::credited_points(receipts, before, earlier)?;
    if points <= 0 {
        return None;
    }
    let amount = i64::from(amount);
    let passes = usize::try_from((points - 1) / amount + 1).ok()?;
    (passes == count
        || (passes < count
            && points % amount == 0
            && observability::can_exclude_grant(round, index, entity)))
    .then_some(passes)
}

pub(super) fn observed_group(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Option<(usize, Vec<i64>)> {
    let transition = round_change_index(&round.fight_step)?;
    let entrants = round.fight_step[..transition]
        .last()
        .and_then(wave_defenders);
    let (index, group) = round
        .fight_step
        .iter()
        .enumerate()
        .skip(transition + 1)
        .find(|(_, step)| !early_setup_frame(catalog, step, entrants))
        .filter(|(_, step)| {
            is_wrapper(step)
                && step
                    .act_effect
                    .iter()
                    .all(|effect| effect.effect_type == Some(EffectType::Fightstep as i32))
        })?;
    let granted = granted_uids(group)?;
    let conduit = conduit_holders(round);
    granted
        .iter()
        .all(|uid| conduit.contains(uid))
        .then_some((index, granted))
}

fn proves_grant(
    receipts: &[&ActEffect],
    before: &[FightStep],
    earlier: &[FightRound],
    amount: i32,
) -> bool {
    match receipts {
        [receipt] => {
            bank_balance(receipt).is_some_and(|(_, balance)| balance > 0)
                || gauge_gain(receipt) == Some(amount)
        }
        [bank, gain] => {
            let (Some((instance, balance)), Some(gain)) = (bank_balance(bank), gauge_gain(gain))
            else {
                return false;
            };
            earlier_balance(before, earlier, instance)
                .is_some_and(|previous| balance > previous && balance - previous == amount - gain)
        }
        [first, gain, last] => matches!(
            (bank_balance(first), gauge_gain(gain), bank_balance(last)),
            (Some((spent, residual)), Some(gain), Some((credited, balance)))
                if spent == credited && gain < amount && balance > residual
                    && balance - residual <= amount
        ),
        _ => false,
    }
}

pub(super) fn gauge_gain(effect: &ActEffect) -> Option<i32> {
    (effect.effect_type == Some(EffectType::Expointchange as i32))
        .then_some(effect.effect_num?)
        .filter(|gain| *gain > 0)
}

pub(super) fn bank_balance(effect: &ActEffect) -> Option<((i64, i64), i32)> {
    let [marker] = effect.fight_step.as_ref()?.act_effect.as_slice() else {
        return None;
    };
    marker_balance(marker)
}

fn marker_balance(marker: &ActEffect) -> Option<((i64, i64), i32)> {
    let uid = bank_marker_uid(marker)?;
    let [balance] = marker.buff_act_info.as_ref()?.param.as_slice() else {
        return None;
    };
    (*balance >= 0).then_some(((uid, marker.reserve_id?), *balance))
}

// The latest captured balance of a bank instance: this reply's earlier steps first, then earlier
// replies, newest first. Instance uids are unique per battle, so a later marker on the same uid
// proves continuity.
pub(super) fn earlier_balance(
    before: &[FightStep],
    earlier: &[FightRound],
    instance: (i64, i64),
) -> Option<i32> {
    before
        .iter()
        .rev()
        .chain(earlier.iter().rev().flat_map(|round| {
            round
                .fight_step
                .iter()
                .chain(&round.next_round_begin_step)
                .rev()
        }))
        .find_map(|step| previous_balance(step, instance))
}

pub(super) fn previous_balance(step: &FightStep, instance: (i64, i64)) -> Option<i32> {
    step.act_effect.iter().rev().find_map(|effect| {
        if let Some((key, balance)) = marker_balance(effect)
            && key == instance
        {
            return Some(balance);
        }
        if effect.effect_type == Some(EffectType::Buffadd as i32)
            && effect.target_id == Some(instance.0)
            && let Some(buff) = effect
                .buff
                .as_ref()
                .filter(|buff| buff.uid == Some(instance.1))
            && let Some(info) = buff
                .act_info
                .iter()
                .find(|info| info.act_id == Some(super::conduit_ex_point_overflow_bank_act()))
            && let [balance] = info.param.as_slice()
        {
            return (*balance >= 0).then_some(*balance);
        }
        previous_balance(effect.fight_step.as_ref()?, instance)
    })
}

fn round_change_index(steps: &[FightStep]) -> Option<usize> {
    let mut transitions = steps.iter().enumerate().filter(|(_, step)| {
        step.act_effect
            .iter()
            .any(|effect| effect.effect_type == Some(EffectType::Changeround as i32))
    });
    let (index, transition) = transitions.next()?;
    if transitions.next().is_some() || !is_wrapper(transition) || transition.act_effect.len() != 1 {
        return None;
    }
    Some(index)
}

fn wave_defenders(step: &FightStep) -> Option<&FightTeam> {
    let [effect] = step.act_effect.as_slice() else {
        return None;
    };
    if effect.effect_type != Some(EffectType::Newchangewave as i32) {
        return None;
    }
    effect.fight.as_ref()?.defender.as_ref()
}

fn early_setup_frame(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    entrants: Option<&FightTeam>,
) -> bool {
    if is_wrapper(step) {
        return !step.act_effect.is_empty()
            && step.act_effect.iter().all(|effect| {
                effect.effect_type == Some(EffectType::Fightstep as i32)
                    && effect
                        .fight_step
                        .as_ref()
                        .is_some_and(|child| early_setup_frame(catalog, child, entrants))
            });
    }
    let (Some(skill), Some(source)) = (step.act_id, step.from_id) else {
        return false;
    };
    if source == 0 || !catalog.issues(skill).is_empty() {
        return false;
    }
    let Some(effect) = catalog.get(skill) else {
        return false;
    };
    let is_entrant =
        entrants.is_some_and(|team| team.entitys.iter().any(|entity| entity.uid == Some(source)));
    !effect.slots.is_empty()
        && effect.slots.iter().all(|slot| {
            slot.compiled_route.as_ref().is_ok_and(|route| {
                !route.branches.is_empty()
                    && route.branches.iter().all(|branch| {
                        let Some(ConditionDriver::Setup(setup)) = branch.driver else {
                            return false;
                        };
                        match (setup.stage, setup.priority) {
                            (SetupStage::RoundStart, -1) => true,
                            (SetupStage::EnterFight, 0) => is_entrant,
                            _ => false,
                        }
                    })
            })
        })
}

fn is_wrapper(step: &FightStep) -> bool {
    step.act_id.unwrap_or_default() == 0 && step.from_id.unwrap_or_default() == 0
}
