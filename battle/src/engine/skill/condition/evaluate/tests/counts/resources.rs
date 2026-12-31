use super::super::*;
use crate::engine::{
    event::kind::EventKind,
    manager::{eureka::EUREKA_RESOURCE_ID, indicator::IndicatorCommand},
    skill::{action::SkillPhase, condition::registry::ConditionRole},
};

#[test]
fn per_aura_repeats_once_per_current_eureka() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(4),
                    max: Some(5),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let condition = exact_condition(765203, "PerAura", &[]);

    assert_eq!(condition.kind, ParsedConditionKind::PerEureka);
    assert_eq!(
        crate::engine::skill::condition::registry::find_key(765203, "PerAura")
            .map(|definition| definition.role),
        Some(ConditionRole::Trigger {
            event: EventKind::SkillAction,
            phase: Some(SkillPhase::Immediate),
        })
    );
    assert_eq!(
        conditions_fire_count(
            &[condition],
            10,
            &[10],
            Some(&BattleManagers::seeded(&fight)),
            &TargetPool::from_fight(&fight),
            TargetContext::default(),
        ),
        4
    );
}

#[test]
fn indicator_threshold_reads_the_configured_indicator() {
    init_config();
    let fight = Fight::default();
    let mut managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(98306, "IndicatorNum", &["3713", "15"]);

    managers.indicator.add(IndicatorCommand {
        indicator_id: 3713,
        amount: 14,
        config_effect: 60016,
    });
    assert!(!conditions_match(
        std::slice::from_ref(&condition),
        0,
        &[],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));

    managers.indicator.add(IndicatorCommand {
        indicator_id: 3713,
        amount: 1,
        config_effect: 60016,
    });
    assert!(conditions_match(
        &[condition],
        0,
        &[],
        Some(&managers),
        &TargetPool::from_fight(&fight),
        TargetContext::default(),
    ));
}

#[test]
fn consumed_red_blue_totals_are_local_to_the_cast_and_combine_half_talons_before_rounding() {
    use crate::engine::skill::action::RedOrBlueCounts;
    init_config();
    for opcode in [703203, 703210] {
        for (color, divisor, expected) in
            [("1", "1", 3), ("2", "1", 1), ("3", "1", 5), ("3", "2", 2)]
        {
            let condition = exact_condition(opcode, "PerRedOrBlue", &[color, divisor]);
            let count = |context| {
                conditions_fire_count(
                    std::slice::from_ref(&condition),
                    10,
                    &[10],
                    None,
                    &TargetPool::default(),
                    context,
                )
            };
            assert_eq!(
                count(TargetContext {
                    red_or_blue_counts: RedOrBlueCounts {
                        justice_twice: 3,
                        peace_twice: 7
                    },
                    ..Default::default()
                }),
                expected
            );
            assert_eq!(count(TargetContext::default()), 0);
        }
    }
    for raw in [["4", "1"], ["0", "1"], ["1", "0"]] {
        assert!(
            crate::engine::skill::condition::registry::parse(
                703203,
                "PerRedOrBlue",
                &raw.map(str::to_owned)
            )
            .is_none()
        );
    }
}
