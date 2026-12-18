use sonettobuf::{
    EquipRecord, Fight, FightEntityInfo, FightTeam, HeroAttribute, effect_type_enum::EffectType,
};

use super::*;
use crate::engine::{
    damage,
    manager::buff::{BuffCommand, BuffGrant},
    skill::{
        buff_act,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::TargetPool,
    },
};

#[test]
fn supports_only_critical_rate_and_leaves_atk_fail_loud() {
    crate::test_support::init_config();
    let game = config::configs::get();

    for feature in ["101#201#1000", "101#201#500"] {
        let resolved = buff_act::registry::resolve_feature(Some(game), feature).unwrap();
        assert!(resolved.arguments_supported, "{feature}");
    }

    let unsupported = buff_act::registry::resolve_feature(Some(game), "101#102#50").unwrap();
    assert!(!unsupported.arguments_supported);
}

#[test]
fn granting_equip_attr_emits_attr_effect_and_scales_equipped_critical_rate() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(8_056),
                    attr: Some(HeroAttribute {
                        hp: Some(8_056),
                        ..Default::default()
                    }),
                    equips: vec![EquipRecord {
                        equip_id: Some(1507),
                        equip_lv: Some(50),
                        break_lv: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(8_056),
                    attr: Some(HeroAttribute {
                        hp: Some(8_056),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(20),
                level: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let base_chance = damage::handler::raw_crit_chance(10, 20, &pool, &managers, &managers.buff);

    let grant = |target_uid, buff_id| {
        BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: target_uid,
            target_uid,
            buff_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    let changes = managers.execute_buff(grant(10, 30042)).unwrap();
    let effects = crate::engine::packet::timeline::project_change_for_test(
        &crate::engine::runtime::change::BattleChange::Buff(Box::new(changes)),
    )
    .unwrap();
    let attr_effect = effects
        .iter()
        .find(|effect| effect.effect_type == Some(EffectType::Attr as i32))
        .expect("expected EffectType::Attr on granting 30042");
    assert_eq!(attr_effect.effect_num, Some(0));
    assert_eq!(attr_effect.config_effect, Some(0));
    assert_eq!(critical_rate_delta(&managers, 10), 140);
    assert_eq!(
        damage::handler::raw_crit_chance(10, 20, &pool, &managers, &managers.buff) - base_chance,
        140
    );

    let mut half_managers = BattleManagers::seeded(&fight);
    half_managers.execute_buff(grant(10, 30043)).unwrap();
    assert_eq!(critical_rate_delta(&half_managers, 10), 70);
    assert_eq!(
        damage::handler::raw_crit_chance(10, 20, &pool, &half_managers, &half_managers.buff)
            - base_chance,
        70
    );

    half_managers.execute_buff(grant(11, 30042)).unwrap();
    assert_eq!(critical_rate_delta(&half_managers, 11), 0);
}
