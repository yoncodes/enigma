use std::collections::{HashMap, HashSet};

use battle::tooling::{
    replay::ReplayBattle,
    scan::buff_act::registry::{BuffActKind, resolve_feature},
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

const DETONATE_2: i32 = 20009;
const SETTLE_DOT_AND_COST_DOT_DURATION: i32 = 60073;
const SETTLE_DOT_IMMEDIATE: i32 = 60083;
const REPEAT_POISON: i32 = 1110;
const POISON_ACT_ID: i32 = 803;
pub(super) const POWERFUL_POISON_ACT_ID: i32 = 1105;

type ScheduledDotCrit = ((i32, i64, i64), bool);
type SourceTargetKey = (i64, i64);

#[derive(Default)]
struct ReferenceAmounts {
    non_crit: HashSet<i32>,
    crit: HashSet<i32>,
}

impl ReferenceAmounts {
    fn resolve(&self, damage: i32) -> Option<bool> {
        let is_non_crit = self.non_crit.contains(&damage);
        let is_crit = self.crit.contains(&damage);
        match (is_non_crit, is_crit) {
            (true, false) => Some(false),
            (false, true) => Some(true),
            _ => None,
        }
    }

    fn is_disjoint(&self) -> bool {
        self.non_crit.is_disjoint(&self.crit)
    }
}

struct ObservedTick {
    step_index: usize,
    skill_id: i32,
    config_effect: i32,
    source_uid: i64,
    target_uid: i64,
    damage: i32,
    unlatched_crit: Option<bool>,
    permille: Option<i32>,
}

// Once any tick in a (target_uid, hurtMergeFlag) batch crits, live latches ORIGINCRIT across the
// remaining ticks of that batch. Pre-crit ORIGINDAMAGE and the first ORIGINCRIT are directly exact;
// subsequent latched ticks with unclamped damage > 1 are resolved from unlatched round references
// or permille-normalized two-cluster separation of the active 803 Poison buffs.
pub(super) fn choices(
    runtime: &ReplayBattle,
    game_data: &'static config::GameDB,
    round: &FightRound,
) -> Vec<ScheduledDotCrit> {
    let mut target_uids = HashSet::new();
    collect_dot_targets(&round.fight_step, &mut target_uids);
    let mut initial_poison: HashMap<SourceTargetKey, Vec<(i64, i32)>> = HashMap::new();
    for target_uid in target_uids {
        let Some(entity) = runtime.entity_info(target_uid) else {
            continue;
        };
        for buff in entity.buffs {
            let Some(buff_id) = buff.buff_id else {
                continue;
            };
            let Some(permille) = poison_permille(game_data, buff_id) else {
                continue;
            };
            let buff_uid = buff.uid.unwrap_or_default();
            let source_uid = buff.from_uid.filter(|uid| *uid != 0).unwrap_or(target_uid);
            initial_poison
                .entry((source_uid, target_uid))
                .or_default()
                .push((buff_uid, permille));
        }
    }
    choices_with_poison_lookup(round, initial_poison, |buff_id| {
        poison_permille(game_data, buff_id)
    })
}

fn poison_permille(game_data: &config::GameDB, buff_id: i32) -> Option<i32> {
    let buff = game_data.skill_buff.get(buff_id)?;
    buff.features.split('|').find_map(|raw| {
        let feature = resolve_feature(Some(game_data), raw)?;
        (feature.arguments_supported && feature.kind == Some(BuffActKind::Poison))
            .then(|| feature.args.first().copied())
            .flatten()
            .filter(|&permille| permille > 0)
    })
}

fn collect_dot_targets(steps: &[FightStep], out: &mut HashSet<i64>) {
    for step in steps {
        if step.act_type == Some(ActType::Skill as i32) && step.act_id.is_some_and(|id| id > 0) {
            for effect in &step.act_effect {
                if matches!(
                    effect.config_effect,
                    Some(SETTLE_DOT_AND_COST_DOT_DURATION | SETTLE_DOT_IMMEDIATE | DETONATE_2)
                ) && let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0)
                {
                    out.insert(target_uid);
                }
            }
        } else if step.act_type == Some(ActType::Effect as i32)
            && step.act_id.is_some_and(|id| id > 0)
        {
            for effect in &step.act_effect {
                if effect.config_effect.unwrap_or_default() == 0
                    && effect.buff_act_id == Some(REPEAT_POISON)
                    && let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0)
                {
                    out.insert(target_uid);
                }
            }
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_dot_targets(std::slice::from_ref(child), out);
        }
    }
}

fn choices_with_poison_lookup(
    round: &FightRound,
    mut active_poison: HashMap<SourceTargetKey, Vec<(i64, i32)>>,
    permille_of: impl Fn(i32) -> Option<i32>,
) -> Vec<ScheduledDotCrit> {
    fn visit(
        step: &FightStep,
        step_counter: &mut usize,
        active_poison: &mut HashMap<SourceTargetKey, Vec<(i64, i32)>>,
        permille_of: &impl Fn(i32) -> Option<i32>,
        ticks: &mut Vec<ObservedTick>,
        periodic_by_target: &mut HashMap<SourceTargetKey, ReferenceAmounts>,
        periodic_by_source: &mut HashMap<i64, ReferenceAmounts>,
    ) {
        let step_index = *step_counter;
        *step_counter += 1;
        let is_skill = step.act_type == Some(ActType::Skill as i32);
        let is_effect = step.act_type == Some(ActType::Effect as i32);
        let skill_id = step.act_id.filter(|id| *id > 0);
        let pre_step_poison = ((is_skill
            && skill_id.is_some()
            && step.act_effect.iter().any(|effect| {
                matches!(
                    effect.config_effect,
                    Some(SETTLE_DOT_AND_COST_DOT_DURATION | SETTLE_DOT_IMMEDIATE)
                )
            }))
            || (is_effect
                && skill_id.is_some()
                && step.act_effect.iter().any(|effect| {
                    effect.config_effect.unwrap_or_default() == 0
                        && effect.buff_act_id == Some(REPEAT_POISON)
                })))
        .then(|| active_poison.clone());
        let mut latched = HashSet::<(i64, i32)>::new();
        let start_tick = ticks.len();

        for effect in &step.act_effect {
            match effect.effect_type {
                Some(value) if value == EffectType::Buffadd as i32 => {
                    if let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0)
                        && let Some(buff) = effect.buff.as_ref()
                        && let Some(buff_id) = buff.buff_id
                        && let Some(permille) = permille_of(buff_id)
                    {
                        let buff_uid = buff.uid.unwrap_or_default();
                        let source_uid =
                            buff.from_uid.filter(|uid| *uid != 0).unwrap_or(target_uid);
                        let list = active_poison.entry((source_uid, target_uid)).or_default();
                        if buff_uid == 0 || !list.iter().any(|(uid, _)| *uid == buff_uid) {
                            list.push((buff_uid, permille));
                        }
                    }
                }
                Some(value) if value == EffectType::Buffdel as i32 => {
                    if let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0)
                        && let Some(buff) = effect.buff.as_ref()
                        && let Some(buff_uid) = buff.uid.filter(|uid| *uid != 0)
                    {
                        if let Some(source_uid) = buff.from_uid.filter(|uid| *uid != 0) {
                            if let Some(list) = active_poison.get_mut(&(source_uid, target_uid)) {
                                list.retain(|(uid, _)| *uid != buff_uid);
                            }
                        } else {
                            for ((_, owner_uid), list) in active_poison.iter_mut() {
                                if *owner_uid == target_uid {
                                    list.retain(|(uid, _)| *uid != buff_uid);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }

            if is_effect
                && effect.config_effect.unwrap_or_default() == 0
                && matches!(
                    effect.buff_act_id,
                    Some(POISON_ACT_ID | POWERFUL_POISON_ACT_ID)
                )
                && let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0)
                && let Some(hurt) = effect.hurt_info.as_ref()
                && let Some(source_uid) = hurt.from_uid.filter(|uid| *uid != 0)
            {
                let damage = hurt.damage.or(effect.effect_num).unwrap_or_default();
                if damage > 1 {
                    match effect.effect_type {
                        Some(value) if value == EffectType::Origindamage as i32 => {
                            periodic_by_target
                                .entry((source_uid, target_uid))
                                .or_default()
                                .non_crit
                                .insert(damage);
                            periodic_by_source
                                .entry(source_uid)
                                .or_default()
                                .non_crit
                                .insert(damage);
                        }
                        Some(value) if value == EffectType::Origincrit as i32 => {
                            periodic_by_target
                                .entry((source_uid, target_uid))
                                .or_default()
                                .crit
                                .insert(damage);
                            periodic_by_source
                                .entry(source_uid)
                                .or_default()
                                .crit
                                .insert(damage);
                        }
                        _ => {}
                    }
                }
            }

            let matched_config = if is_skill {
                effect.config_effect.filter(|&code| {
                    matches!(
                        code,
                        SETTLE_DOT_AND_COST_DOT_DURATION | SETTLE_DOT_IMMEDIATE | DETONATE_2
                    )
                })
            } else if is_effect
                && effect.config_effect.unwrap_or_default() == 0
                && effect.buff_act_id == Some(REPEAT_POISON)
            {
                Some(REPEAT_POISON)
            } else {
                None
            };

            if let Some(skill_id) = skill_id
                && let Some(config_effect) = matched_config
                && let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0)
                && let Some(hurt) = effect.hurt_info.as_ref()
                && let Some(source_uid) = hurt.from_uid.filter(|uid| *uid != 0)
            {
                let damage = hurt.damage.or(effect.effect_num).unwrap_or_default();
                let merge_flag = hurt.hurt_merge_flag.unwrap_or_default();
                let batch_key = (target_uid, merge_flag);
                let is_latched = latched.contains(&batch_key);
                let unlatched_crit = match effect.effect_type {
                    Some(value) if value == EffectType::Origindamage as i32 && !is_latched => {
                        Some(false)
                    }
                    Some(value) if value == EffectType::Origincrit as i32 && !is_latched => {
                        latched.insert(batch_key);
                        Some(true)
                    }
                    Some(value) if value == EffectType::Origincrit as i32 && is_latched => None,
                    _ => continue,
                };
                ticks.push(ObservedTick {
                    step_index,
                    skill_id,
                    config_effect,
                    source_uid,
                    target_uid,
                    damage,
                    unlatched_crit,
                    permille: None,
                });
            }

            if let Some(child) = effect.fight_step.as_ref() {
                visit(
                    child,
                    step_counter,
                    active_poison,
                    permille_of,
                    ticks,
                    periodic_by_target,
                    periodic_by_source,
                );
            }
        }

        if let Some(pre_step_poison) = pre_step_poison.as_ref()
            && ticks.len() > start_tick
        {
            let mut counts: HashMap<SourceTargetKey, usize> = HashMap::new();
            for tick in &ticks[start_tick..] {
                if tick.step_index == step_index
                    && matches!(
                        tick.config_effect,
                        SETTLE_DOT_AND_COST_DOT_DURATION | SETTLE_DOT_IMMEDIATE | REPEAT_POISON
                    )
                {
                    *counts
                        .entry((tick.source_uid, tick.target_uid))
                        .or_default() += 1;
                }
            }
            for (key, count) in counts {
                let Some(buffs) = pre_step_poison.get(&key) else {
                    continue;
                };
                if buffs.is_empty() || count % buffs.len() != 0 {
                    continue;
                }
                let mut buff_iter = buffs.iter().cycle().map(|(_, permille)| *permille);
                for tick in &mut ticks[start_tick..] {
                    if tick.step_index == step_index
                        && matches!(
                            tick.config_effect,
                            SETTLE_DOT_AND_COST_DOT_DURATION | SETTLE_DOT_IMMEDIATE | REPEAT_POISON
                        )
                        && (tick.source_uid, tick.target_uid) == key
                    {
                        tick.permille = buff_iter.next();
                    }
                }
            }
        }
    }

    let mut ticks = Vec::new();
    let mut periodic_by_target = HashMap::new();
    let mut periodic_by_source = HashMap::new();
    let mut step_counter = 0;
    for step in &round.fight_step {
        visit(
            step,
            &mut step_counter,
            &mut active_poison,
            &permille_of,
            &mut ticks,
            &mut periodic_by_target,
            &mut periodic_by_source,
        );
    }

    let mut exact_by_target: HashMap<(i32, i64, i64), ReferenceAmounts> = HashMap::new();
    let mut exact_by_source: HashMap<(i32, i64), ReferenceAmounts> = HashMap::new();
    for tick in &ticks {
        let Some(is_crit) = tick.unlatched_crit else {
            continue;
        };
        if tick.damage <= 1 {
            continue;
        }
        let target_ref = exact_by_target
            .entry((tick.skill_id, tick.source_uid, tick.target_uid))
            .or_default();
        let source_ref = exact_by_source
            .entry((tick.skill_id, tick.source_uid))
            .or_default();
        if is_crit {
            target_ref.crit.insert(tick.damage);
            source_ref.crit.insert(tick.damage);
        } else {
            target_ref.non_crit.insert(tick.damage);
            source_ref.non_crit.insert(tick.damage);
        }
    }

    let mut cluster_resolved: Vec<Option<bool>> = vec![None; ticks.len()];
    let mut grouped_indices: HashMap<(usize, i32, i64, i64), Vec<usize>> = HashMap::new();
    for (index, tick) in ticks.iter().enumerate() {
        if !matches!(
            tick.config_effect,
            SETTLE_DOT_AND_COST_DOT_DURATION | SETTLE_DOT_IMMEDIATE | REPEAT_POISON
        ) {
            continue;
        }
        grouped_indices
            .entry((
                tick.step_index,
                tick.skill_id,
                tick.source_uid,
                tick.target_uid,
            ))
            .or_default()
            .push(index);
    }
    for indices in grouped_indices.into_values() {
        if indices.len() < 2 {
            continue;
        }
        let units: Option<Vec<i64>> = indices
            .iter()
            .map(|&index| {
                let tick = &ticks[index];
                let permille = tick.permille?;
                (tick.damage > 1 && permille > 0)
                    .then(|| i64::from(tick.damage) * 1000 / i64::from(permille))
            })
            .collect();
        let Some(units) = units else {
            continue;
        };
        if let Some(flags) = classify_two_clusters(&units) {
            for (index, is_crit) in indices.into_iter().zip(flags) {
                cluster_resolved[index] = Some(is_crit);
            }
        }
    }

    let mut blocked_keys: HashSet<(i32, i64, i64)> = HashSet::new();
    let mut out = Vec::new();
    for (index, tick) in ticks.iter().enumerate() {
        let key = (tick.skill_id, tick.source_uid, tick.target_uid);
        if blocked_keys.contains(&key) {
            continue;
        }
        let resolved = tick.unlatched_crit.or_else(|| {
            if tick.damage <= 1 {
                return None;
            }
            exact_by_target
                .get(&key)
                .and_then(|refs| refs.resolve(tick.damage))
                .or_else(|| {
                    exact_by_source
                        .get(&(tick.skill_id, tick.source_uid))
                        .filter(|refs| refs.is_disjoint())
                        .and_then(|refs| refs.resolve(tick.damage))
                })
                .or_else(|| {
                    (tick.config_effect == REPEAT_POISON).then(|| {
                        periodic_by_target
                            .get(&(tick.source_uid, tick.target_uid))
                            .and_then(|refs| refs.resolve(tick.damage))
                            .or_else(|| {
                                periodic_by_source
                                    .get(&tick.source_uid)
                                    .filter(|refs| refs.is_disjoint())
                                    .and_then(|refs| refs.resolve(tick.damage))
                            })
                    })?
                })
                .or(cluster_resolved[index])
        });
        if let Some(is_crit) = resolved {
            out.push((key, is_crit));
        } else {
            blocked_keys.insert(key);
        }
    }
    out
}

fn classify_two_clusters(units: &[i64]) -> Option<Vec<bool>> {
    let min_unit = *units.iter().min()?;
    let max_unit = *units.iter().max()?;
    if min_unit <= 0 || max_unit * 100 < min_unit * 108 {
        return None;
    }
    let mut flags = Vec::with_capacity(units.len());
    let mut saw_low = false;
    let mut saw_high = false;
    for &unit in units {
        let near_low = (unit - min_unit).abs() * 100 <= min_unit * 2;
        let near_high = (unit - max_unit).abs() * 100 <= max_unit * 2;
        match (near_low, near_high) {
            (true, false) => {
                saw_low = true;
                flags.push(false);
            }
            (false, true) => {
                saw_high = true;
                flags.push(true);
            }
            _ => return None,
        }
    }
    (saw_low && saw_high).then_some(flags)
}

#[cfg(test)]
mod tests {
    use sonettobuf::{ActEffect, BuffInfo, FightHurtInfo, FightRound, FightStep};

    use super::*;

    fn dot_effect(
        effect_type: EffectType,
        source_uid: i64,
        target_uid: i64,
        merge_flag: i32,
        damage: i32,
    ) -> ActEffect {
        ActEffect {
            effect_type: Some(effect_type as i32),
            target_id: Some(target_uid),
            config_effect: Some(SETTLE_DOT_AND_COST_DOT_DURATION),
            effect_num: Some(damage),
            hurt_info: Some(FightHurtInfo {
                from_uid: Some(source_uid),
                hurt_merge_flag: Some(merge_flag),
                hurt_effect: Some(effect_type as i32),
                damage: Some(damage),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn buff_add_effect(target_uid: i64, source_uid: i64, buff_id: i32, buff_uid: i64) -> ActEffect {
        ActEffect {
            effect_type: Some(EffectType::Buffadd as i32),
            target_id: Some(target_uid),
            buff: Some(BuffInfo {
                buff_id: Some(buff_id),
                from_uid: Some(source_uid),
                uid: Some(buff_uid),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn skill_step(skill_id: i32, target_uid: i64, effects: Vec<ActEffect>) -> FightStep {
        FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(skill_id),
            from_id: Some(target_uid),
            to_id: Some(target_uid),
            act_effect: effects,
            ..Default::default()
        }
    }

    #[test]
    fn extracts_pre_crit_and_first_crit_then_skips_unresolvable_latched_ticks_per_batch() {
        let round = FightRound {
            fight_step: vec![
                // Target -10: all ORIGINDAMAGE (all unambiguously non-crit).
                skill_step(
                    30980151,
                    -10,
                    vec![
                        dot_effect(EffectType::Origindamage, 10, -10, 17, 1),
                        dot_effect(EffectType::Origindamage, 11, -10, 17, 1),
                    ],
                ),
                // Target -9: ORIGINDAMAGE, then first ORIGINCRIT, then clamped latched ORIGINCRIT.
                skill_step(
                    30980151,
                    -9,
                    vec![
                        dot_effect(EffectType::Origindamage, 10, -9, 18, 1),
                        dot_effect(EffectType::Origincrit, 10, -9, 18, 1),
                        dot_effect(EffectType::Origincrit, 11, -9, 18, 1),
                        dot_effect(EffectType::Origincrit, 10, -9, 18, 1),
                    ],
                ),
                // Target -11: single ORIGINCRIT killing hit (unambiguously crit).
                skill_step(
                    30980151,
                    -11,
                    vec![dot_effect(EffectType::Origincrit, 12, -11, 19, 1)],
                ),
            ],
            ..Default::default()
        };

        assert_eq!(
            choices_with_poison_lookup(&round, HashMap::new(), |_| None),
            vec![
                ((30980151, 10, -10), false),
                ((30980151, 11, -10), false),
                ((30980151, 10, -9), false),
                ((30980151, 10, -9), true),
                ((30980151, 12, -11), true),
            ]
        );
    }

    #[test]
    fn resolves_latched_ticks_from_unlatched_round_references() {
        let round = FightRound {
            fight_step: vec![
                skill_step(
                    30980151,
                    -4,
                    vec![
                        dot_effect(EffectType::Origindamage, 10, -4, 2, 538),
                        dot_effect(EffectType::Origincrit, 10, -4, 2, 718),
                    ],
                ),
                skill_step(
                    30980151,
                    -5,
                    vec![
                        dot_effect(EffectType::Origincrit, 10, -5, 3, 718),
                        dot_effect(EffectType::Origincrit, 10, -5, 3, 718),
                        dot_effect(EffectType::Origincrit, 10, -5, 3, 538),
                        dot_effect(EffectType::Origincrit, 10, -5, 3, 718),
                        dot_effect(EffectType::Origincrit, 10, -5, 3, 538),
                    ],
                ),
            ],
            ..Default::default()
        };

        assert_eq!(
            choices_with_poison_lookup(&round, HashMap::new(), |_| None),
            vec![
                ((30980151, 10, -4), false),
                ((30980151, 10, -4), true),
                ((30980151, 10, -5), true),
                ((30980151, 10, -5), true),
                ((30980151, 10, -5), false),
                ((30980151, 10, -5), true),
                ((30980151, 10, -5), false),
            ]
        );
    }

    #[test]
    fn resolves_latched_multi_permille_poison_ticks_by_normalized_clusters() {
        let round = FightRound {
            fight_step: vec![
                skill_step(
                    30090115,
                    -5,
                    vec![
                        buff_add_effect(-5, 20, 30091133, 101),
                        buff_add_effect(-5, 20, 300901412, 102),
                        buff_add_effect(-5, 20, 300901412, 103),
                        buff_add_effect(-5, 20, 30980145, 104),
                        buff_add_effect(-5, 20, 30980145, 105),
                    ],
                ),
                skill_step(
                    30980151,
                    -5,
                    vec![
                        dot_effect(EffectType::Origincrit, 10, -5, 3, 718),
                        dot_effect(EffectType::Origincrit, 20, -5, 3, 1737),
                        dot_effect(EffectType::Origincrit, 20, -5, 3, 1302),
                        dot_effect(EffectType::Origincrit, 20, -5, 3, 1302),
                        dot_effect(EffectType::Origincrit, 20, -5, 3, 868),
                        dot_effect(EffectType::Origincrit, 20, -5, 3, 673),
                    ],
                ),
            ],
            ..Default::default()
        };

        let permille = |buff_id| match buff_id {
            30091133 => Some(400),
            300901412 => Some(300),
            30980145 => Some(200),
            _ => None,
        };

        assert_eq!(
            choices_with_poison_lookup(&round, HashMap::new(), permille),
            vec![
                ((30980151, 10, -5), true),
                ((30980151, 20, -5), true),
                ((30980151, 20, -5), true),
                ((30980151, 20, -5), true),
                ((30980151, 20, -5), true),
                ((30980151, 20, -5), false),
            ]
        );
    }

    #[test]
    fn extracts_pre_crit_and_first_crit_for_detonate2_batches() {
        let mut non_crit = dot_effect(EffectType::Origindamage, 10, -10, 39, 1);
        non_crit.config_effect = Some(DETONATE_2);
        let mut first_crit = dot_effect(EffectType::Origincrit, 10, -10, 39, 1);
        first_crit.config_effect = Some(DETONATE_2);
        let mut latched_crit = dot_effect(EffectType::Origincrit, 11, -10, 39, 1);
        latched_crit.config_effect = Some(DETONATE_2);

        let round = FightRound {
            fight_step: vec![skill_step(
                300901321,
                -10,
                vec![non_crit, first_crit, latched_crit],
            )],
            ..Default::default()
        };

        assert_eq!(
            choices_with_poison_lookup(&round, HashMap::new(), |_| None),
            vec![((300901321, 10, -10), false), ((300901321, 10, -10), true)]
        );
    }

    #[test]
    fn blocks_later_ticks_for_key_after_unresolvable_single_cluster_latched_tick() {
        let round = FightRound {
            fight_step: vec![
                skill_step(
                    30090115,
                    -5,
                    vec![
                        buff_add_effect(-5, 20, 30980145, 201),
                        buff_add_effect(-5, 20, 30980145, 202),
                    ],
                ),
                skill_step(
                    30980151,
                    -5,
                    vec![
                        dot_effect(EffectType::Origincrit, 10, -5, 3, 718),
                        // Both ticks from source 20 have identical normalized rate (single cluster)
                        // and no unlatched reference, so neither can be inferred.
                        dot_effect(EffectType::Origincrit, 20, -5, 3, 673),
                        dot_effect(EffectType::Origincrit, 20, -5, 3, 673),
                    ],
                ),
                // A later unlatched tick for (30980151, 20, -5) must also be suppressed so the
                // per-key VecDeque never skips ahead over the unresolved latched ticks.
                skill_step(
                    30980151,
                    -5,
                    vec![dot_effect(EffectType::Origindamage, 20, -5, 4, 500)],
                ),
            ],
            ..Default::default()
        };

        let permille = |buff_id| (buff_id == 30980145).then_some(200);
        assert_eq!(
            choices_with_poison_lookup(&round, HashMap::new(), permille),
            vec![((30980151, 10, -5), true)]
        );
    }

    #[test]
    fn skips_cluster_inference_for_duration_scaled_detonate2_latched_ticks() {
        let mut first_crit = dot_effect(EffectType::Origincrit, 10, -5, 39, 718);
        first_crit.config_effect = Some(DETONATE_2);
        // Same permille (200) but differing remaining durations (1 turn vs 2 turns) -> 2:1 ratio
        // even if both ticks have the same crit outcome.
        let mut detonate_1_turn = dot_effect(EffectType::Origincrit, 20, -5, 39, 673);
        detonate_1_turn.config_effect = Some(DETONATE_2);
        let mut detonate_2_turns = dot_effect(EffectType::Origincrit, 20, -5, 39, 1346);
        detonate_2_turns.config_effect = Some(DETONATE_2);

        let round = FightRound {
            fight_step: vec![
                skill_step(
                    30090115,
                    -5,
                    vec![
                        buff_add_effect(-5, 20, 30980145, 301),
                        buff_add_effect(-5, 20, 30980145, 302),
                    ],
                ),
                skill_step(
                    300901321,
                    -5,
                    vec![first_crit, detonate_1_turn, detonate_2_turns],
                ),
            ],
            ..Default::default()
        };

        let permille = |buff_id| (buff_id == 30980145).then_some(200);
        assert_eq!(
            choices_with_poison_lookup(&round, HashMap::new(), permille),
            vec![((300901321, 10, -5), true)]
        );
    }

    #[test]
    fn resolves_latched_repeat_poison_1110_ticks_using_round_end_803_references() {
        let poison_803 =
            |effect_type: EffectType, source_uid: i64, target_uid: i64, damage: i32| FightStep {
                act_type: Some(ActType::Effect as i32),
                act_id: Some(31420000),
                from_id: Some(source_uid),
                to_id: Some(target_uid),
                act_effect: vec![ActEffect {
                    effect_type: Some(effect_type as i32),
                    target_id: Some(target_uid),
                    config_effect: Some(0),
                    buff_act_id: Some(POISON_ACT_ID),
                    effect_num: Some(damage),
                    hurt_info: Some(FightHurtInfo {
                        from_uid: Some(source_uid),
                        damage: Some(damage),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            };
        let repeat_1110_tick =
            |effect_type: EffectType, source_uid: i64, target_uid: i64, flag: i32, damage: i32| {
                ActEffect {
                    effect_type: Some(effect_type as i32),
                    target_id: Some(target_uid),
                    config_effect: Some(0),
                    buff_act_id: Some(REPEAT_POISON),
                    effect_num: Some(damage),
                    hurt_info: Some(FightHurtInfo {
                        from_uid: Some(source_uid),
                        damage: Some(damage),
                        hurt_merge_flag: Some(flag),
                        ..Default::default()
                    }),
                    ..Default::default()
                }
            };
        let repeat_step = FightStep {
            act_type: Some(ActType::Effect as i32),
            act_id: Some(31425002),
            from_id: Some(10),
            to_id: Some(-2),
            act_effect: vec![
                repeat_1110_tick(EffectType::Origincrit, 10, -2, 1, 2001),
                repeat_1110_tick(EffectType::Origincrit, 10, -2, 1, 1373),
                repeat_1110_tick(EffectType::Origincrit, 11, -2, 1, 499),
                repeat_1110_tick(EffectType::Origincrit, 11, -2, 1, 582),
            ],
            ..Default::default()
        };
        let round = FightRound {
            fight_step: vec![
                poison_803(EffectType::Origindamage, 10, -2, 1373),
                poison_803(EffectType::Origincrit, 10, -2, 2001),
                poison_803(EffectType::Origindamage, 11, -2, 499),
                poison_803(EffectType::Origincrit, 11, -2, 582),
                repeat_step,
            ],
            ..Default::default()
        };

        assert_eq!(
            choices_with_poison_lookup(&round, HashMap::new(), |_| None),
            vec![
                ((31425002, 10, -2), true),
                ((31425002, 10, -2), false),
                ((31425002, 11, -2), false),
                ((31425002, 11, -2), true),
            ]
        );
    }

    #[test]
    fn resolves_multi_pass_mixed_permille_repeat_poison_1110_ticks() {
        let repeat_1110_tick = |source_uid: i64, flag: i32, damage: i32| ActEffect {
            effect_type: Some(EffectType::Origincrit as i32),
            target_id: Some(-2),
            config_effect: Some(0),
            buff_act_id: Some(REPEAT_POISON),
            effect_num: Some(damage),
            hurt_info: Some(FightHurtInfo {
                from_uid: Some(source_uid),
                damage: Some(damage),
                hurt_merge_flag: Some(flag),
                ..Default::default()
            }),
            ..Default::default()
        };
        let repeat_step = FightStep {
            act_type: Some(ActType::Effect as i32),
            act_id: Some(31425002),
            from_id: Some(20),
            to_id: Some(-2),
            act_effect: vec![
                // Pass 1 (flag=1): source 11 latches ORIGINCRIT, then source 10 ticks 400/300/200‰.
                repeat_1110_tick(11, 1, 2001),
                repeat_1110_tick(10, 1, 1471),
                repeat_1110_tick(10, 1, 982),
                repeat_1110_tick(10, 1, 655),
                // Pass 2 (flag=2): source 11 latches ORIGINCRIT, then source 10 ticks 400/300/200‰.
                repeat_1110_tick(11, 2, 2001),
                repeat_1110_tick(10, 2, 1310),
                repeat_1110_tick(10, 2, 1102),
                repeat_1110_tick(10, 2, 655),
            ],
            ..Default::default()
        };
        let round = FightRound {
            fight_step: vec![repeat_step],
            ..Default::default()
        };
        let mut active = HashMap::new();
        active.insert((10, -2), vec![(1136, 400), (1140, 300), (1150, 200)]);

        let source_10_choices: Vec<_> = choices_with_poison_lookup(&round, active, |_| None)
            .into_iter()
            .filter(|&((_, source_uid, _), _)| source_uid == 10)
            .collect();
        assert_eq!(
            source_10_choices,
            vec![
                ((31425002, 10, -2), true),
                ((31425002, 10, -2), false),
                ((31425002, 10, -2), false),
                ((31425002, 10, -2), false),
                ((31425002, 10, -2), true),
                ((31425002, 10, -2), false),
            ]
        );
    }
}
