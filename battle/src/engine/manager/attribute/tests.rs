use super::*;

#[test]
fn account_attributes_override_config_baseline() {
    let mut manager = AttributeManager::default();
    manager.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(385),
            cri_dmg: Some(1480),
            ..Default::default()
        },
    );

    assert_eq!(manager.get(10, AttrId::CriticalRate), 385);
    assert_eq!(manager.get(10, AttrId::CriticalDmg), 1480);
}

#[test]
fn account_action_attributes_keep_their_distinct_lanes() {
    let mut manager = AttributeManager::default();
    manager.override_sp(
        10,
        &HeroSpAttribute {
            rebound_dmg: Some(30),
            extra_dmg: Some(60),
            reuse_dmg: Some(100),
            device_skill_rate: Some(140),
            defense_ignore: Some(80),
            normal_skill_rate: Some(120),
            qte_skill_dmg_add: Some(60),
            qte_skill_dmg_reduce: Some(-400),
            ..Default::default()
        },
    );

    assert_eq!(manager.get(10, AttrId::ReboundDmg), 30);
    assert_eq!(manager.get(10, AttrId::ExtraDmg), 60);
    assert_eq!(manager.get(10, AttrId::ReuseDmg), 100);
    assert_eq!(manager.get(10, AttrId::ConduitMight), 140);
    assert_eq!(manager.get(10, AttrId::Penetration), 80);
    assert_eq!(manager.get(10, AttrId::IncantationMight), 120);
    assert_eq!(manager.get(10, AttrId::PursuitDmgBonus), 60);
    assert_eq!(manager.get(10, AttrId::PursuitDmgReduction), -400);
}

#[test]
fn emitter_inherits_the_team_average_combat_attributes() {
    crate::test_support::init_config();
    let entity = |uid, model_id| sonettobuf::FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        entity_type: Some(1),
        level: Some(180),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![entity(10, 3108), entity(11, 3113)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = AttributeManager::default();

    manager.seed(&fight);
    manager.override_ex(
        10,
        &HeroExAttribute {
            add_dmg: Some(100),
            cri_dmg: Some(1400),
            ..Default::default()
        },
    );
    manager.override_ex(
        11,
        &HeroExAttribute {
            add_dmg: Some(300),
            cri_dmg: Some(1600),
            ..Default::default()
        },
    );
    manager.sync_emitter_average(&fight);

    assert_eq!(
        manager.get(crate::engine::manager::emitter::UID, AttrId::DmgBonus),
        200
    );
    assert_eq!(
        manager.get(crate::engine::manager::emitter::UID, AttrId::CriticalDmg),
        1500
    );
}

#[test]
fn assist_boss_seeds_crit_rate_and_crit_dmg_from_team_average_level() {
    crate::test_support::init_config();
    let hero = |uid, level| sonettobuf::FightEntityInfo {
        uid: Some(uid),
        model_id: Some(3108),
        entity_type: Some(1),
        level: Some(level),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![hero(10, 180), hero(11, 180)],
            assist_boss: Some(sonettobuf::FightEntityInfo {
                uid: Some(-1),
                model_id: Some(3),
                entity_type: Some(5),
                level: Some(10),
                current_hp: Some(999_999),
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = AttributeManager::default();
    manager.seed(&fight);

    assert_eq!(manager.get(-1, AttrId::CriticalRate), 289);
    assert_eq!(manager.get(-1, AttrId::CriticalDmg), 1300);

    let pool = TargetPool::from_fight(&fight);
    let boss = pool.entity(-1).expect("assist boss registered in pool");
    assert_eq!(boss.crit_rate, 289);
    assert_eq!(boss.crit_dmg, 1300);
}
