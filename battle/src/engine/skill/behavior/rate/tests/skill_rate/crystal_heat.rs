use super::*;

#[test]
fn heat_scale_rate_uses_the_configured_scale_and_limit() {
    use crate::engine::{
        manager::gauge::{GaugeCommand, GaugeManager, GaugeOperation},
        mechanic::lingering_glow,
        skill::{
            action::SkillRateAmount,
            rule::{CommandOrigin, DefinitionKey, RuleDomain},
        },
    };

    let key = lingering_glow::key(1);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60255, "HeatScaleAddSkillRate"),
    };
    let mut gauges = GaugeManager::default();
    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::Enable { max: Some(9999) },
        ))
        .unwrap();
    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::ChangeValue { delta: 12 },
        ))
        .unwrap();
    assert_eq!(
        SkillRateAmount::gauge_scaled(key, 9999, 20, 1000).resolve(&gauges),
        240
    );
    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::ChangeValue { delta: 8 },
        ))
        .unwrap();
    assert_eq!(
        SkillRateAmount::gauge_scaled(key, 9999, 350, 10000).resolve(&gauges),
        700
    );
}

#[test]
fn caster_targeted_heat_scale_rate_stays_live_across_freeze_until_damage() {
    use crate::engine::{
        manager::gauge::{GaugeCommand, GaugeOperation},
        mechanic::lingering_glow,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60255, "HeatScaleAddSkillRate"),
    };
    let mut managers = BattleManagers::default();
    managers
        .gauge
        .execute_command(GaugeCommand::new(
            origin,
            lingering_glow::key(1),
            GaugeOperation::Enable { max: Some(9999) },
        ))
        .unwrap();
    managers
        .gauge
        .execute_command(GaugeCommand::new(
            origin,
            lingering_glow::key(1),
            GaugeOperation::ChangeValue { delta: 12 },
        ))
        .unwrap();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();

    assert!(matches!(
        crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 200,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &ParsedBehavior::new(60255, "HeatScaleAddSkillRate", vec![1000, 20, 9999]),
        ),
        Some(ops) if ops.is_empty()
    ));
    assert_eq!(modifiers.rates[0].target_uid, 0);
    assert_eq!(modifiers.rates[0].fixed_value(), None);

    // Pre-buff freeze (used by 60243 GaugeCurrent) must not snapshot 60255 GaugeScaled.
    modifiers.freeze_rate_amounts(&managers.gauge);
    assert_eq!(modifiers.rates[0].fixed_value(), None);
    managers
        .gauge
        .execute_command(GaugeCommand::new(
            origin,
            lingering_glow::key(1),
            GaugeOperation::ChangeValue { delta: 11 },
        ))
        .unwrap();
    assert_eq!(modifiers.rates[0].amount.resolve(&managers.gauge), 460);
}

#[test]
fn purple_crystal_resolves_visible_lingering_glow_when_damage_is_planned() {
    use crate::engine::{
        manager::gauge::{GaugeCommand, GaugeManager, GaugeOperation},
        mechanic::lingering_glow,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    let key = lingering_glow::key(1);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60243, "CrystalAddSkillRate"),
    };
    let mut gauges = GaugeManager::default();
    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::Enable { max: Some(1000) },
        ))
        .unwrap();
    let modifier = SkillRateModifier::new(
        0,
        60243,
        crate::engine::skill::action::SkillRateAmount::gauge_current(key, 1_000, 4, 1),
        true,
    );

    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::AccumulateRawValue {
                amount: 120_000,
                stream: 60243,
            },
        ))
        .unwrap();
    assert_eq!(modifier.amount.resolve(&gauges), 480);

    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::AccumulateRawValue {
                amount: 30_000,
                stream: 60243,
            },
        ))
        .unwrap();
    assert_eq!(modifier.amount.resolve(&gauges), 600);

    gauges
        .execute_command(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::AccumulateRawValue {
                amount: 500,
                stream: 60243,
            },
        ))
        .unwrap();
    assert_eq!(gauges.raw_value(key), Some(150_500));
    assert_eq!(modifier.amount.resolve(&gauges), 600);
}

#[test]
fn crystal_focus_prefers_the_first_enemy_tied_for_the_highest_halo() {
    crate::test_support::init_config();
    let enemy = |uid, layer| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(100),
        buffs: vec![BuffInfo {
            uid: Some(-uid),
            buff_id: Some(31340001),
            from_uid: Some(10),
            layer: Some(layer),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-1, 1), enemy(-2, 2), enemy(-3, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let context = BehaviorOpContext {
        source_uid: 10,
        source_team: 1,
        target_uid: 10,
        active_skill_id: 31340151,
        transfer_count: 1,
        event: None,
        managers: &managers,
        pool: &pool,
        determinism: &mut determinism,
        modifiers: &mut modifiers,
        target: &mut target,
    };

    assert_eq!(crystal_focus_target(&context, 31340001), Some(-2));
}

#[test]
fn crystal_focus_breaks_tied_halo_by_boss_and_runtime_target_skipping_dead() {
    crate::test_support::init_config();
    let enemy = |uid, model_id, hp, layer| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(2),
        current_hp: Some(hp),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        buffs: vec![BuffInfo {
            uid: Some(-uid),
            buff_id: Some(31340001),
            from_uid: Some(10),
            layer: Some(layer),
            ..Default::default()
        }],
        ..Default::default()
    };
    let attacker = FightEntityInfo {
        uid: Some(10),
        team_type: Some(1),
        current_hp: Some(100),
        ..Default::default()
    };
    let focus_for = |pool: &TargetPool, managers: &BattleManagers, runtime_target_uid: i64| {
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext {
            runtime_target_uid,
            ..Default::default()
        };
        let context = BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31340151,
            transfer_count: 1,
            event: None,
            managers,
            pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        };
        crystal_focus_target(&context, 31340001)
    };

    // Boss model (900022101) beats tied non-boss (900022103) even when non-boss is runtime_target_uid.
    let boss_fight = Fight {
        battle_id: Some(9000221),
        cur_wave: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![attacker.clone()],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-2, 900022103, 200, 6), enemy(-4, 900022101, 500, 6)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let boss_managers = BattleManagers::seeded(&boss_fight);
    let boss_pool = TargetPool::from_fight(&boss_fight);
    assert_eq!(focus_for(&boss_pool, &boss_managers, -2), Some(-4));

    // Among tied non-boss enemies, dead enemies are skipped and runtime_target_uid breaks the tie
    // regardless of HP (even when the other tied enemy has lower current HP).
    let tie_fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                enemy(-1, 900030301, 0, 10),
                enemy(-2, 900030301, 600, 6),
                enemy(-3, 900030301, 300, 6),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let tie_managers = BattleManagers::seeded(&tie_fight);
    let tie_pool = TargetPool::from_fight(&tie_fight);
    assert_eq!(focus_for(&tie_pool, &tie_managers, -2), Some(-2));
    assert_eq!(focus_for(&tie_pool, &tie_managers, -3), Some(-3));
    assert_eq!(focus_for(&tie_pool, &tie_managers, 0), Some(-2));
}

#[test]
fn selected_crystal_rank_row_scales_mass_and_focus_damage_by_matching_crystals() {
    let mut managers = BattleManagers::default();
    assert_eq!(
        crystal_fixed_skill_rates(&managers, 10, &[1200, 800, 1]),
        Some((0, 0))
    );
    assert!(managers.emanation.select(10, 210));
    assert_eq!(
        crystal_fixed_skill_rates(&managers, 10, &[1200, 800, 1]),
        Some((2400, 1600))
    );
    assert_eq!(
        crystal_fixed_skill_rates(&managers, 10, &[1200, 800, 2]),
        Some((1200, 800))
    );
    assert_eq!(
        crystal_fixed_skill_rates(&managers, 10, &[1200, 800, 4]),
        None
    );
}

#[test]
fn crystal_damage_components_declare_their_career_scope() {
    assert!(crystal_rate_career_scaled(
        BehaviorKind::CrystalAddSkillRate,
        false
    ));
    assert!(crystal_rate_career_scaled(
        BehaviorKind::CrystalAddSkillRate,
        true
    ));
    assert!(crystal_rate_career_scaled(
        BehaviorKind::CrystalAddCardRank,
        false
    ));
    assert!(crystal_rate_career_scaled(
        BehaviorKind::CrystalAddCardRank,
        true
    ));
}
