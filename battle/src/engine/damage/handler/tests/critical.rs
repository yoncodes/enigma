use super::*;

#[test]
fn crit_chance_reads_teammate_buff_features() {
    crate::test_support::init_config();
    let mut source = entity(10, 1, 1, 1000, 100);
    source.model_id = Some(3114);
    source.entity_type = Some(1);
    source.level = Some(180);
    source.attr.as_mut().unwrap().technic = Some(456);
    source.buffs = vec![BuffInfo {
        buff_id: Some(30630112),
        layer: Some(1),
        ..Default::default()
    }];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    assert_eq!(crit_chance(10, -1, &pool, &managers, &[]), 352);
}
#[test]
fn crit_chance_reads_dynamic_shield_attributes() {
    crate::test_support::init_config();
    let mut source = entity(10, 1, 1, 1000, 100);
    source.shield_value = Some(6000);
    source.buffs = vec![BuffInfo {
        buff_id: Some(31170009),
        layer: Some(1),
        ..Default::default()
    }];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    assert_eq!(crit_chance(10, -1, &pool, &managers, &[]), 150);
}

#[test]
fn emitter_crit_chance_averages_ally_base_and_buff_rates() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1000, 100), entity(11, 1, 1, 1000, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(100),
            ..Default::default()
        },
    );
    managers.attribute.override_ex(
        11,
        &HeroExAttribute {
            cri: Some(300),
            ..Default::default()
        },
    );
    managers.attribute.sync_emitter_average(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31080145, 0);

    assert_eq!(
        crit_chance(
            crate::engine::manager::emitter::UID,
            -1,
            &pool,
            &managers,
            &[]
        ),
        237
    );
}

#[test]
fn emitter_crit_chance_and_excess_rate_include_ally_equip_attr() {
    init_config();
    let mut equip_ally = entity(11, 1, 2, 1000, 100);
    equip_ally.equip_uid = Some(500);
    equip_ally.equips = vec![sonettobuf::EquipRecord {
        equip_uid: Some(500),
        equip_id: Some(1507),
        equip_lv: Some(50),
        refine_lv: Some(1),
        break_lv: Some(2),
    }];
    equip_ally.buffs = vec![BuffInfo {
        uid: Some(100),
        buff_id: Some(30042),
        from_uid: Some(11),
        ..Default::default()
    }];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, 1, 1000, 100),
                equip_ally,
                entity(12, 1, 3, 1000, 100),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(1001),
            ..Default::default()
        },
    );
    managers.attribute.override_ex(
        11,
        &HeroExAttribute {
            cri: Some(1000),
            ..Default::default()
        },
    );
    managers.attribute.override_ex(
        12,
        &HeroExAttribute {
            cri: Some(1000),
            ..Default::default()
        },
    );
    managers.attribute.sync_emitter_average(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31080145, 0);

    // Combined ally CriticalRate sum: (1001 + 75) + (1000 + 140) + 1000 = 3216;
    // 3216 / 3 = 1072 (separate division would yield 1025 + 46 = 1071).
    assert_eq!(
        crit_chance(
            crate::engine::manager::emitter::UID,
            -1,
            &pool,
            &managers,
            &[]
        ),
        1000
    );
    assert_eq!(
        excess_crit_rate(
            crate::engine::manager::emitter::UID,
            -1,
            &pool,
            &managers,
            &[]
        ),
        72
    );
    assert_eq!(excess_crit_rate(11, -1, &pool, &managers, &[]), 140);
}

#[test]
fn excess_crit_conversion_uses_the_same_attack_local_rate_as_the_crit_roll() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1000, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(1100),
            ..Default::default()
        },
    );

    assert_eq!(
        excess_crit_rate(
            10,
            -1,
            &pool,
            &managers,
            &[(crate::engine::entity::attr::AttrId::CriticalRate, 200)],
        ),
        300
    );
}

#[test]
fn active_field_critical_rate_feeds_the_roll_and_overflow() {
    use crate::engine::{
        manager::field::{FieldCommand, FieldDefinition, FieldOperation},
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1000, 100), entity(11, 1, 2, 1000, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        11,
        &HeroExAttribute {
            cri: Some(730),
            ..Default::default()
        },
    );
    assert_eq!(crit_chance(11, -1, &pool, &managers, &[]), 730);
    assert_eq!(excess_crit_rate(11, -1, &pool, &managers, &[]), 0);

    managers
        .field
        .execute_command(FieldCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            },
            team: 1,
            operation: FieldOperation::DeployReplacement {
                definition: FieldDefinition {
                    field_id: 100071,
                    duration: 3,
                },
                owner_uid: 10,
                create_uid: 10,
                level: 1,
            },
        })
        .unwrap();

    assert_eq!(crit_chance(11, -1, &pool, &managers, &[]), 1000);
    assert_eq!(excess_crit_rate(11, -1, &pool, &managers, &[]), 230);
    assert_eq!(crit_chance(-1, 11, &pool, &managers, &[]), 0);
}

#[test]
fn attack_local_critical_resist_opposes_critical_rate() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1, 1000, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1, 0, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(500),
            ..Default::default()
        },
    );

    assert_eq!(
        crit_chance(
            10,
            -1,
            &pool,
            &managers,
            &[
                (crate::engine::entity::attr::AttrId::CriticalRate, 500),
                (crate::engine::entity::attr::AttrId::CriticalResistRate, 300,),
            ],
        ),
        700
    );
}
