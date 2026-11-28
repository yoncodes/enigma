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
