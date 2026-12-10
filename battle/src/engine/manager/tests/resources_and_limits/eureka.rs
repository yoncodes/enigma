use super::*;
use crate::engine::manager::buff::BuffDurationAdvance;
use crate::engine::manager::eureka::{
    EUREKA_RESOURCE_ID, EurekaChange, EurekaChanges, EurekaCommand,
};
use crate::engine::skill::buff_act::effect_time::ROUND_START_DURATION;
use sonettobuf::effect_type_enum::EffectType;

#[test]
fn mapping_prevents_eureka_loss_while_it_is_active() {
    crate::test_support::init_config();
    let mut managers = BattleManagers::seeded(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30770131),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(2),
                    max: Some(5),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50017, "ChangePower"),
    };
    let change = |delta| {
        EurekaCommand::Change(EurekaChange {
            origin,
            source_uid: 10,
            target_uid: 10,
            power_id: EUREKA_RESOURCE_ID,
            delta,
            effect_type: EffectType::Powerchange as i32,
        })
    };
    assert_eq!(
        managers.execute_eureka(change(-2)).unwrap(),
        EurekaChanges::Unchanged { origin }
    );
    assert_eq!(
        managers
            .eureka
            .round_change(10, EUREKA_RESOURCE_ID)
            .consumed,
        0
    );
    let gain = managers.execute_eureka(change(1)).unwrap();
    assert_eq!(gain.events().len(), 1);
    assert_eq!(managers.eureka.get(10, EUREKA_RESOURCE_ID).current, 3);

    let expiry = BuffDurationAdvance::new(ROUND_START_DURATION, vec![10], None).unwrap();
    managers
        .execute_buff(BuffCommand::AdvanceDuration(expiry))
        .unwrap();
    let paid = managers.execute_eureka(change(-2)).unwrap();
    assert_eq!(paid.events().len(), 1);
    assert_eq!(managers.eureka.get(10, EUREKA_RESOURCE_ID).current, 1);
}

#[test]
fn power_unobtainable_blocks_only_gain_of_the_configured_resource() {
    crate::test_support::init_config();
    const ATOMIC_ENERGY: i32 = 11;
    let mut managers = BattleManagers::seeded(&Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(116385520),
                    from_uid: Some(-2),
                    ..Default::default()
                }],
                power_infos: [ATOMIC_ENERGY, EUREKA_RESOURCE_ID]
                    .map(|power_id| PowerInfo {
                        power_id: Some(power_id),
                        num: Some(2),
                        max: Some(5),
                    })
                    .into(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50017, "ChangePower"),
    };
    let change = |power_id, delta| {
        EurekaCommand::Change(EurekaChange {
            origin,
            source_uid: -2,
            target_uid: -2,
            power_id,
            delta,
            effect_type: EffectType::Powerchange as i32,
        })
    };
    let blocked = managers.execute_eureka(change(ATOMIC_ENERGY, 1)).unwrap();
    assert_eq!(blocked, EurekaChanges::Unchanged { origin });
    assert!(blocked.events().is_empty());
    assert_eq!(managers.eureka.get(-2, ATOMIC_ENERGY).current, 2);

    managers.execute_eureka(change(ATOMIC_ENERGY, -1)).unwrap();
    managers
        .execute_eureka(change(EUREKA_RESOURCE_ID, 1))
        .unwrap();
    assert_eq!(managers.eureka.get(-2, ATOMIC_ENERGY).current, 1);
    assert_eq!(managers.eureka.get(-2, EUREKA_RESOURCE_ID).current, 3);
}
