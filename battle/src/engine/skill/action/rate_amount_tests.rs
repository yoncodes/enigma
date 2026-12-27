use super::*;
use crate::engine::{
    manager::gauge::{GaugeCommand, GaugeManager, GaugeOperation},
    mechanic::lingering_glow,
    skill::rule::{DefinitionKey, RuleDomain},
};

#[test]
fn freezing_dynamic_rates_excludes_later_gauge_changes() {
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60243, "CrystalAddSkillRate"),
    };
    let key = lingering_glow::key(1);
    let mut gauges = GaugeManager::default();
    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::Enable { max: Some(1_000) },
        ))
        .unwrap();
    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::AccumulateRawValue {
                amount: 139_000,
                stream: 60243,
            },
        ))
        .unwrap();
    let mut modifiers = SkillModifiers {
        rates: vec![SkillRateModifier::new(
            0,
            60243,
            SkillRateAmount::gauge_current(key, 1_000, 4, 1),
            true,
        )],
        ..Default::default()
    };

    modifiers.freeze_rate_amounts(&gauges);
    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::AccumulateRawValue {
                amount: 10_000,
                stream: 60243,
            },
        ))
        .unwrap();

    assert_eq!(modifiers.rates[0].fixed_value(), Some(556));
}

#[test]
fn self_buff_type_amount_resolves_against_live_buff_stacks_at_damage_time() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(1001),
                    buff_id: Some(90071),
                    from_uid: Some(10),
                    layer: Some(18),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let amount = SkillRateAmount::self_buff_type_amount(10, 90071, 80);
    assert_eq!(amount.fixed_value(), None);
    assert_eq!(amount.resolve_for_damage(&managers), 18 * 80);

    // Simulates an Immediate-phase buff addition (e.g. 766 Overcharged Ammunition)
    // committing +10 stacks of Dynamo (90071) before SkillPhase::Damage resolves.
    managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
            crate::engine::manager::buff::BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(766, "AddToBuffEntity2"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 90071,
                amount: Some(10),
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))
        .unwrap();
    assert_eq!(amount.resolve_for_damage(&managers), 28 * 80);
}
