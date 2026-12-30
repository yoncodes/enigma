use battle::tooling::{
    replay::SkillTargetChoice,
    scan::{
        SkillEffectCatalog, behavior, behavior::classify::BehaviorKind, is_random_ally_by_rng,
        is_random_enemy_by_rng,
    },
};
use sonettobuf::{
    ActEffect, FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ShiftKind {
    Front,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ShiftSlot {
    kind: ShiftKind,
    distance: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ObservedShift {
    kind: ShiftKind,
    target_uid: i64,
    displaced_uids: Vec<i64>,
}

#[derive(Clone, Debug, Default)]
struct TeamOrder {
    attacker: Vec<i64>,
    defender: Vec<i64>,
}

impl TeamOrder {
    fn from_prior_round(prior: &FightRound) -> Self {
        let mut order = Self::default();
        for info in &prior.ex_point_info {
            let Some(uid) = info.uid.filter(|uid| *uid != 0) else {
                continue;
            };
            if info.current_hp.is_some_and(|hp| hp <= 0) {
                continue;
            }
            if uid > 0 {
                order.attacker.push(uid);
            } else {
                order.defender.push(uid);
            }
        }
        order
    }

    fn team_for(&self, source_uid: i64, target_code: i32) -> &[i64] {
        let same_team = is_random_ally_by_rng(target_code);
        let is_attacker = (source_uid > 0) == same_team;
        if is_attacker {
            &self.attacker
        } else {
            &self.defender
        }
    }

    fn apply_observed_shift(&mut self, shift: &ObservedShift) {
        let team = if shift.target_uid > 0 {
            &mut self.attacker
        } else {
            &mut self.defender
        };
        let Some(index) = team.iter().position(|uid| *uid == shift.target_uid) else {
            return;
        };
        let count = shift.displaced_uids.len();
        if count == 0 {
            return;
        }
        match shift.kind {
            ShiftKind::Front => {
                if count <= index {
                    let uid = team.remove(index);
                    team.insert(index - count, uid);
                }
            }
            ShiftKind::Back => {
                if index + count < team.len() {
                    let uid = team.remove(index);
                    team.insert(index + count, uid);
                }
            }
        }
    }

    fn remove_dead(&mut self, uid: i64) {
        self.attacker.retain(|member| *member != uid);
        self.defender.retain(|member| *member != uid);
    }
}

pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    earlier: &[FightRound],
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    let Some(prior) = earlier.last() else {
        return Vec::new();
    };
    let mut order = TeamOrder::from_prior_round(prior);
    let mut out = Vec::new();
    for step in &round.fight_step {
        visit_step(catalog, step, &mut order, &mut out);
    }
    out
}

fn visit_step(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    order: &mut TeamOrder,
    out: &mut Vec<SkillTargetChoice>,
) {
    if let Some((skill_id, source_uid, target_code, slots)) = shift_slots(catalog, step) {
        let observed = direct_shifts(step);
        if !observed.is_empty() {
            let team = order.team_for(source_uid, target_code);
            if let Some(targets) = solve_slots(&slots, &observed, team) {
                for target in targets {
                    out.push(SkillTargetChoice {
                        skill_id,
                        source_uid,
                        target_code,
                        targets: vec![target],
                        additional_targets: Vec::new(),
                        crit_targets: Vec::new(),
                        additional_crit_targets: Vec::new(),
                    });
                }
            }
        }
    }

    for effect in &step.act_effect {
        if let Some(shift) = parse_shift_effect(effect) {
            order.apply_observed_shift(&shift);
        } else if effect.effect_type == Some(EffectType::Dead as i32)
            && let Some(uid) = effect.target_id.filter(|uid| *uid != 0)
        {
            order.remove_dead(uid);
        }
        if let Some(child) = effect.fight_step.as_ref() {
            visit_step(catalog, child, order, out);
        }
    }
}

fn shift_slots(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
) -> Option<(i32, i64, i32, Vec<ShiftSlot>)> {
    if step.act_type != Some(ActType::Skill as i32) {
        return None;
    }
    let skill_id = step.act_id?;
    let source_uid = step.from_id.filter(|uid| *uid != 0)?;
    let entry = catalog.get(skill_id)?;
    let matched = entry
        .slots
        .iter()
        .filter(|slot| {
            matches!(
                slot.behavior.spec.kind,
                BehaviorKind::MoveFront | BehaviorKind::MoveBack
            ) && behavior::is_slot_supported(slot)
                && (is_random_ally_by_rng(slot.target.code)
                    || is_random_enemy_by_rng(slot.target.code))
                && slot.target.raw.is_empty()
        })
        .collect::<Vec<_>>();
    let first = *matched.first()?;
    let target_code = first.target.code;
    if catalog.logic_target(skill_id) == target_code {
        return None;
    }
    if matched.len() == 1
        && first.behavior.spec.kind == BehaviorKind::MoveFront
        && is_random_enemy_by_rng(target_code)
    {
        // Single-slot MoveFront on RandomEnemyByRng is already owned by random_grant_target::move_front_choices.
        return None;
    }
    let mut slots = Vec::with_capacity(matched.len());
    for slot in matched {
        if slot.target.code != target_code || slot.compiled_route != first.compiled_route {
            return None;
        }
        let kind = match slot.behavior.spec.kind {
            BehaviorKind::MoveFront => ShiftKind::Front,
            BehaviorKind::MoveBack => ShiftKind::Back,
            _ => return None,
        };
        let [distance] = slot.behavior.args.as_slice() else {
            return None;
        };
        let distance = usize::try_from(*distance).ok().filter(|d| *d > 0)?;
        slots.push(ShiftSlot { kind, distance });
    }
    Some((skill_id, source_uid, target_code, slots))
}

fn direct_shifts(step: &FightStep) -> Vec<ObservedShift> {
    step.act_effect
        .iter()
        .filter_map(parse_shift_effect)
        .collect()
}

fn parse_shift_effect(effect: &ActEffect) -> Option<ObservedShift> {
    let kind = match effect.effect_type {
        Some(value) if value == EffectType::Movefront as i32 => ShiftKind::Front,
        Some(value) if value == EffectType::Moveback as i32 => ShiftKind::Back,
        _ => return None,
    };
    let target_uid = effect.target_id.filter(|uid| *uid != 0)?;
    let displaced_uids = parse_displaced_uids(effect.reserve_str.as_deref().unwrap_or_default())?;
    Some(ObservedShift {
        kind,
        target_uid,
        displaced_uids,
    })
}

fn parse_displaced_uids(raw: &str) -> Option<Vec<i64>> {
    if raw.is_empty() {
        return Some(Vec::new());
    }
    raw.split('|')
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            let (uid, _pos) = entry.split_once('#')?;
            uid.parse::<i64>().ok().filter(|uid| *uid != 0)
        })
        .collect()
}

fn solve_slots(slots: &[ShiftSlot], observed: &[ObservedShift], team: &[i64]) -> Option<Vec<i64>> {
    if team.is_empty() {
        return None;
    }
    let mut picked = Vec::with_capacity(slots.len());
    solve_slots_rec(slots, observed, 0, 0, team, &mut picked).then_some(picked)
}

fn solve_slots_rec(
    slots: &[ShiftSlot],
    observed: &[ObservedShift],
    slot_idx: usize,
    obs_idx: usize,
    team: &[i64],
    picked: &mut Vec<i64>,
) -> bool {
    if slot_idx == slots.len() {
        return obs_idx == observed.len();
    }
    let remaining_slots = slots.len() - slot_idx;
    let remaining_obs = observed.len() - obs_idx;
    if remaining_obs > remaining_slots {
        return false;
    }

    let slot = slots[slot_idx];
    if obs_idx < observed.len() && observed[obs_idx].kind == slot.kind {
        let shift = &observed[obs_idx];
        if let Some(next_team) = simulate_shift(team, slot, shift) {
            picked.push(shift.target_uid);
            if solve_slots_rec(
                slots,
                observed,
                slot_idx + 1,
                obs_idx + 1,
                &next_team,
                picked,
            ) {
                return true;
            }
            picked.pop();
        }
    }

    let boundary_target = match slot.kind {
        ShiftKind::Front => *team.first().expect("non-empty team"),
        ShiftKind::Back => *team.last().expect("non-empty team"),
    };
    picked.push(boundary_target);
    if solve_slots_rec(slots, observed, slot_idx + 1, obs_idx, team, picked) {
        return true;
    }
    picked.pop();
    false
}

fn simulate_shift(team: &[i64], slot: ShiftSlot, observed: &ObservedShift) -> Option<Vec<i64>> {
    let index = team.iter().position(|uid| *uid == observed.target_uid)?;
    match slot.kind {
        ShiftKind::Front => {
            let take = slot.distance.min(index);
            if take == 0 {
                return None;
            }
            let displaced = team[index - take..index]
                .iter()
                .rev()
                .copied()
                .collect::<Vec<_>>();
            if displaced != observed.displaced_uids {
                return None;
            }
            let mut next = team.to_vec();
            let uid = next.remove(index);
            next.insert(index - take, uid);
            Some(next)
        }
        ShiftKind::Back => {
            let take = slot.distance.min(team.len().saturating_sub(1 + index));
            if take == 0 {
                return None;
            }
            let displaced = team[index + 1..=index + take].to_vec();
            if displaced != observed.displaced_uids {
                return None;
            }
            let mut next = team.to_vec();
            let uid = next.remove(index);
            next.insert(index + take, uid);
            Some(next)
        }
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{ActEffect, FightExPointInfo, FightRound, FightStep};

    use super::*;

    fn prior_round(uids: &[i64]) -> FightRound {
        FightRound {
            ex_point_info: uids
                .iter()
                .map(|&uid| FightExPointInfo {
                    uid: Some(uid),
                    current_hp: Some(1000),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    fn shift_effect(kind: EffectType, target_uid: i64, reserve_str: &str) -> ActEffect {
        ActEffect {
            effect_type: Some(kind as i32),
            target_id: Some(target_uid),
            reserve_str: Some(reserve_str.to_string()),
            ..Default::default()
        }
    }

    #[test]
    fn reconstructs_multi_slot_truth_and_falsehood_shifts_with_boundary_noops() {
        crate::init_test_config();
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [7253201], []);
        let earlier = vec![prior_round(&[10, -2, -3, -4, -5])];
        let round = FightRound {
            fight_step: vec![
                // Cast 1 (@-2): MF(2) noop -> -2, MB(1) @-2 (-3#1), MF(1) @-2 (-3#2), MF(2) noop -> -2.
                FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(7253201),
                    from_id: Some(-2),
                    act_effect: vec![
                        shift_effect(EffectType::Moveback, -2, "-3#1"),
                        shift_effect(EffectType::Movefront, -2, "-3#2"),
                    ],
                    ..Default::default()
                },
                // Cast 2 (@-3): MF(2) @-5 (-4#4|-3#3), MB(1) noop -> -4, MF(1) noop -> -2, MF(2) @-4 (-3#4|-5#3).
                FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(7253201),
                    from_id: Some(-3),
                    act_effect: vec![
                        shift_effect(EffectType::Movefront, -5, "-4#4|-3#3"),
                        shift_effect(EffectType::Movefront, -4, "-3#4|-5#3"),
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        let picked = choices(&catalog, &earlier, &round);
        let summary = picked
            .iter()
            .map(|c| (c.skill_id, c.source_uid, c.target_code, c.targets.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            summary,
            vec![
                (7253201, -2, 106, vec![-2]),
                (7253201, -2, 106, vec![-2]),
                (7253201, -2, 106, vec![-2]),
                (7253201, -2, 106, vec![-2]),
                (7253201, -3, 106, vec![-5]),
                (7253201, -3, 106, vec![-4]),
                (7253201, -3, 106, vec![-2]),
                (7253201, -3, 106, vec![-4]),
            ]
        );
    }

    #[test]
    fn skips_non_shift_branches_and_impossible_shifts_and_single_slot_move_front_enemy() {
        crate::init_test_config();
        let catalog =
            SkillEffectCatalog::from_roots(config::configs::get(), [7253201, 104332132], []);
        let earlier = vec![prior_round(&[10, 11, -1, -2, -3, -4, -5])];
        let round = FightRound {
            fight_step: vec![
                // Non-shift branch of 7253201 (e.g. Dead -> BUFFADD 7253204) emits no MOVEFRONT/MOVEBACK.
                FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(7253201),
                    from_id: Some(-2),
                    act_effect: vec![ActEffect {
                        effect_type: Some(EffectType::Buffadd as i32),
                        target_id: Some(-3),
                        effect_num: Some(7253204),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                // Impossible displaced list fails closed.
                FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(7253201),
                    from_id: Some(-3),
                    act_effect: vec![shift_effect(EffectType::Movefront, -2, "-5#4")],
                    ..Default::default()
                },
                // Single-slot MoveFront on RandomEnemyByRng (104332132) is owned by random_grant_target.
                FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(104332132),
                    from_id: Some(-1),
                    act_effect: vec![shift_effect(EffectType::Movefront, 11, "10#2")],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        assert!(choices(&catalog, &earlier, &round).is_empty());
    }
}
