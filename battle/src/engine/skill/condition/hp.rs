use crate::engine::{
    manager::BattleManagers,
    skill::{
        condition::parse::{ParsedConditionKind, first_i32, parse_fixed},
        target::TargetPool,
    },
};

pub(super) fn more_than_permille(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [threshold_permille] = parse_fixed(args)?;
    (0..=1000)
        .contains(&threshold_permille)
        .then_some(ParsedConditionKind::HpRatioAbove { threshold_permille })
}

pub(super) fn above_ratio(
    threshold_permille: i32,
    condition_targets: &[i64],
    managers: Option<&BattleManagers>,
) -> bool {
    managers.is_some_and(|managers| {
        condition_targets.iter().any(|&uid| {
            let max = i64::from(managers.hp.max(uid));
            let current = i64::from(managers.hp.current(uid));
            max > 0 && current * 1000 > max * i64::from(threshold_permille)
        })
    })
}

pub fn per_hp(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::PerHp {
        interval_permille: first_i32(args)?,
    })
}

pub fn per_lost_hp(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [interval_permille] = parse_fixed(args)?;
    (interval_permille > 0).then_some(ParsedConditionKind::PerLostHp { interval_permille })
}

pub fn per_lost_hp_permille(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [interval_permille] = parse_fixed(args)?;
    (1..=1000)
        .contains(&interval_permille)
        .then_some(ParsedConditionKind::PerLostHp { interval_permille })
}

pub fn action_start_per_lost_hp_permille(
    _: i32,
    _: &str,
    args: &[String],
) -> Option<ParsedConditionKind> {
    let [interval_permille] = parse_fixed(args)?;
    (1..=1000)
        .contains(&interval_permille)
        .then_some(ParsedConditionKind::ActionStartPerLostHp { interval_permille })
}

pub fn life_per_gap_times(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [step_permille] = parse_fixed(args)?;
    (step_permille != 0).then_some(ParsedConditionKind::LifePerGapTimes { step_permille })
}

pub fn life_per_gap_count(
    source_uid: i64,
    condition_targets: &[i64],
    step_permille: i32,
    managers: &BattleManagers,
) -> i32 {
    if step_permille == 0 {
        return 0;
    }
    let self_max = managers.hp.max(source_uid);
    if self_max <= 0 {
        return 0;
    }
    let self_permille =
        (i64::from(managers.hp.current(source_uid).max(0)) * 1000 / i64::from(self_max)) as i32;
    condition_targets
        .iter()
        .filter(|&&uid| uid != source_uid)
        .filter_map(|&uid| {
            let max = managers.hp.max(uid);
            if max <= 0 {
                return None;
            }
            let target_permille =
                (i64::from(managers.hp.current(uid).max(0)) * 1000 / i64::from(max)) as i32;
            let gap = self_permille - target_permille;
            if (step_permille > 0 && gap > 0) || (step_permille < 0 && gap < 0) {
                Some(gap / step_permille)
            } else {
                Some(0)
            }
        })
        .max()
        .unwrap_or(0)
}

pub fn zero_hurt(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty().then_some(ParsedConditionKind::ZeroHurt)
}

pub fn hit_damage_percent_more_than(
    _: i32,
    _: &str,
    args: &[String],
) -> Option<ParsedConditionKind> {
    let [threshold_permille] = parse_fixed(args)?;
    (threshold_permille > 0)
        .then_some(ParsedConditionKind::HitDamagePercentMoreThan { threshold_permille })
}

pub fn lost_hp_interval_count(uid: i64, interval_permille: i32, managers: &BattleManagers) -> i32 {
    lost_hp_interval_count_for(
        managers.hp.current(uid),
        managers.hp.max(uid),
        interval_permille,
    )
}

pub fn lost_hp_interval_count_for(current: i32, max: i32, interval_permille: i32) -> i32 {
    if max <= 0 || interval_permille <= 0 {
        return 0;
    }
    let missing_permille = ((max - current).max(0) as i64 * 1000 / max as i64) as i32;
    missing_permille / interval_permille
}

pub fn team_lost_hp(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [team_type, interval_permille, max_count] = parse_fixed(args)?;
    Some(ParsedConditionKind::TeamLostHpPercent {
        team_type,
        interval_permille,
        max_count,
    })
}

pub fn team_lost_hp_count(
    team_type: i32,
    interval_permille: i32,
    max_count: i32,
    managers: &BattleManagers,
    pool: &TargetPool,
) -> i32 {
    if interval_permille <= 0 || max_count <= 0 {
        return 0;
    }
    let team = match team_type {
        1 => &pool.attacker_main,
        2 => &pool.defender_main,
        _ => return 0,
    };
    let (current, max) = team.iter().fold((0_i64, 0_i64), |(current, max), entity| {
        (
            current + i64::from(managers.hp.current(entity.uid).max(0)),
            max + i64::from(managers.hp.max(entity.uid).max(0)),
        )
    });
    if max <= 0 {
        return 0;
    }
    let missing_permille = (max - current).max(0).saturating_mul(1000) / max;
    (missing_permille / i64::from(interval_permille))
        .min(i64::from(max_count))
        .clamp(0, i64::from(i32::MAX)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_per_hp_condition() {
        assert_eq!(
            per_hp(744203, "PerHp", &["200".into()]),
            Some(ParsedConditionKind::PerHp {
                interval_permille: 200,
            })
        );
    }

    #[test]
    fn parses_exact_per_lost_hp_condition() {
        assert_eq!(
            per_lost_hp(12203, "LostLifePer", &["100".into()]),
            Some(ParsedConditionKind::PerLostHp {
                interval_permille: 100,
            })
        );
    }

    #[test]
    fn parses_team_lost_hp_steps_without_collapsing_the_exact_key() {
        let args = ["1".into(), "50".into(), "5".into()];
        assert_eq!(
            team_lost_hp(697101, "TeamLostHpPercent", &args),
            Some(ParsedConditionKind::TeamLostHpPercent {
                team_type: 1,
                interval_permille: 50,
                max_count: 5,
            })
        );
    }

    #[test]
    fn parses_exact_life_per_gap_times_condition() {
        assert_eq!(
            life_per_gap_times(72203, "LifePerGapTimes", &["-200".into()]),
            Some(ParsedConditionKind::LifePerGapTimes {
                step_permille: -200,
            })
        );
        assert_eq!(
            life_per_gap_times(72204, "LifePerGapTimes", &["100".into()]),
            Some(ParsedConditionKind::LifePerGapTimes { step_permille: 100 })
        );
        assert_eq!(
            life_per_gap_times(72203, "LifePerGapTimes", &["0".into()]),
            None
        );
        assert_eq!(life_per_gap_times(72203, "LifePerGapTimes", &[]), None);
    }

    #[test]
    fn counts_signed_life_per_gap_steps_against_other_allies() {
        use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

        let fight = Fight {
            defender: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(-2),
                        team_type: Some(2),
                        current_hp: Some(248_201),
                        attr: Some(HeroAttribute {
                            hp: Some(323_943),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-3),
                        team_type: Some(2),
                        current_hp: Some(381_109),
                        attr: Some(HeroAttribute {
                            hp: Some(381_109),
                            ..Default::default()
                        }),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        // -2 is at 766 permille vs -3 at 1000 permille (gap = -234): 1 step of -200, 0 steps of +200.
        assert_eq!(life_per_gap_count(-2, &[-3], -200, &managers), 1);
        assert_eq!(life_per_gap_count(-2, &[-3], 200, &managers), 0);
        // -3 is at 1000 permille vs -2 at 766 permille (gap = +234): 2 steps of +100, 0 steps of -200.
        assert_eq!(life_per_gap_count(-3, &[-2], 100, &managers), 2);
        assert_eq!(life_per_gap_count(-3, &[-2], -200, &managers), 0);
    }
}
