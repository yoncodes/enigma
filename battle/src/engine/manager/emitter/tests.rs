use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::hp::{HpCommand, MaxHpAdjust},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    skill::target::TargetPool,
};

fn definition() -> ImpromptuDefinition {
    ImpromptuDefinition::new(11, 22, 150)
}

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::BuffAct,
    key: DefinitionKey::new(875, "EmitterTag"),
};

#[test]
fn activation_registers_hp_presence_without_replacing_virtual_stats() {
    crate::test_support::init_config();
    let entity = |uid, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100), entity(11, 300)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);

    managers.execute_emitter(EmitterCommand {
        origin: ORIGIN,
        operation: EmitterOperation::Enable(definition()),
    });

    assert_eq!(managers.hp.current(UID), 1);
    assert_eq!(managers.hp.max(UID), 0);
    assert!(managers.entity.snapshot(UID).is_none());
    assert_eq!(
        pool.runtime_view(&managers).entity(UID).unwrap().attack,
        200
    );

    managers
        .hp
        .execute_command(HpCommand::AdjustMax(MaxHpAdjust {
            origin: ORIGIN,
            source_uid: 10,
            target_uid: UID,
            delta: 1,
        }))
        .unwrap();
    managers.execute_emitter(EmitterCommand {
        origin: ORIGIN,
        operation: EmitterOperation::Enable(definition()),
    });

    assert_eq!(managers.hp.current(UID), 1);
    assert_eq!(managers.hp.max(UID), 1);
}

#[test]
fn activation_identity_matches_the_captured_emitter_shell() {
    let entity = activation_entity();

    assert_eq!(entity.uid, Some(UID));
    assert_eq!(entity.entity_type, Some(6));
    assert_eq!(entity.team_type, Some(1));
    assert_eq!(entity.current_hp, Some(1));
    assert_eq!(entity.ex_point_max, Some(0));
    assert_eq!(entity.attr.unwrap().hp, Some(0));
    assert_eq!(entity.base_attr.unwrap().hp, Some(0));
    assert_eq!(entity.guard, Some(-1));
    assert_eq!(entity.enhance_info_box.unwrap().uid, Some(UID));
}

#[test]
fn queues_only_when_played_cards_produce_inspiration() {
    let mut emitter = EmitterManager::default();
    emitter.enable(definition());
    let played = [PlayedCard {
        card: CardInfo {
            energy: Some(2),
            ..Default::default()
        },
        caster_uid: 0,
        card_index: 1,
        history_index: 0,
        hand_index: None,
        play_hand_position: None,
        hand_anchor: None,
        skill_id: 1,
        judged_rank: None,
        ultimate_rank: None,
        uses_action_point: false,
        rank_change_pending: false,
        rewritten: false,
        target_uid: None,
        recorded_skill: None,
    }];

    assert!(emitter.queue_card(played.len()).is_none());
    assert_eq!(emitter.collect_energy(&played).unwrap().applied_delta, 2);
    assert!(emitter.queue_card(played.len()).is_some());
    assert_eq!(emitter.finish_skill().applied_delta, -2);
    assert!(emitter.queue_card(played.len()).is_none());
}

#[test]
fn inspiration_uses_the_applied_eureka_spend() {
    let mut emitter = EmitterManager::default();
    assert_eq!(emitter.inspiration_from_eureka(-2), 0);

    emitter.enable(definition());
    assert_eq!(emitter.inspiration_from_eureka(-1), 1);
    assert_eq!(emitter.inspiration_from_eureka(2), 0);
}

#[test]
fn impromptu_damage_rate_uses_all_collected_inspiration() {
    let mut emitter = EmitterManager::default();
    emitter.enable(definition());
    emitter.add_energy(6);

    assert_eq!(
        emitter.skill_rate(UID, definition().skill_id()),
        Some(EmitterSkillRate {
            act_id: definition().damage_up_act_id(),
            rate: 900,
        })
    );
    assert_eq!(emitter.skill_rate(1, definition().skill_id()), None);
}

#[test]
fn emitter_definition_is_resolved_from_config_types() {
    crate::test_support::init_config();
    let db = config::get();
    let definition = crate::catalog::impromptu_definition(db).unwrap();

    assert_eq!(
        definition.skill_id(),
        db.fight_asfd_const
            .get(5)
            .unwrap()
            .value
            .parse::<i32>()
            .unwrap()
    );
    assert_eq!(
        db.buff_act
            .get(definition.damage_up_act_id())
            .unwrap()
            .r#type,
        "EmitterDamageUp"
    );
}

#[test]
fn emitter_averages_stored_ally_buff_attributes_including_critical_stats() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31080121, 0);
    managers.buff.add(&managers.hp, 11, 11, 31080122, 0);
    managers.buff.add(&managers.hp, 10, 10, 31080145, 0);
    managers.buff.add(&managers.hp, 11, 11, 31080146, 0);

    assert_eq!(
        average_ally_attribute_delta(
            &managers.emitter,
            &managers.attribute,
            &managers.buff,
            &managers.hp,
            AttrId::DmgBonus,
        ),
        275
    );
    assert_eq!(
        average_ally_attribute_delta(
            &managers.emitter,
            &managers.attribute,
            &managers.buff,
            &managers.hp,
            AttrId::CriticalRate,
        ),
        37
    );
    assert_eq!(
        average_ally_attribute_delta(
            &managers.emitter,
            &managers.attribute,
            &managers.buff,
            &managers.hp,
            AttrId::CriticalDmg,
        ),
        37
    );
}

#[test]
fn emitter_snapshot_excludes_after_round_start_team_energy_attributes() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let added = managers
        .buff
        .add(&managers.hp, 10, 10, 31080143, 0)
        .unwrap();
    managers
        .execute_buff(crate::engine::manager::buff::BuffCommand::SetState(
            crate::engine::manager::buff::BuffSetState {
                ex_info: None,
                origin: crate::engine::skill::buff_act::configured_command_origin(
                    882,
                    crate::engine::skill::buff_act::registry::BuffActKind::FixAttrTeamEnergy,
                )
                .unwrap(),
                target_uid: 10,
                buff_uid: added.buff.uid.unwrap(),
                params: Some("882#10".into()),
                act_info: None,
            },
        ))
        .unwrap();

    assert_eq!(
        average_ally_attribute_delta(
            &managers.emitter,
            &managers.attribute,
            &managers.buff,
            &managers.hp,
            AttrId::DmgBonus,
        ),
        0
    );
}

#[test]
fn emitter_snapshot_includes_existing_conditional_shield_attributes() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31170002, 0);
    managers.buff.add(&managers.hp, 11, 11, 31170002, 0);
    managers.hp.set_shield(10, 6000);
    managers.hp.set_shield(11, 3000);

    managers
        .emitter
        .snapshot_ally_attributes(&managers.buff, &managers.hp);

    assert_eq!(managers.emitter.ally_attribute(AttrId::DmgBonus), 90);
}

#[test]
fn emitter_averages_ally_heat_scale_attribute_buffs() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        buffs,
        ..Default::default()
    };
    let heat_buff = |uid, buff_id, param| sonettobuf::BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        duration: Some(1),
        act_info: vec![sonettobuf::BuffActInfo {
            act_id: Some(1053),
            param: vec![param],
            str_param: None,
        }],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(
                    10,
                    vec![
                        heat_buff(1001, 30810253, 900),
                        heat_buff(1002, 31340007, 178),
                    ],
                ),
                entity(
                    11,
                    vec![
                        heat_buff(1003, 30810253, 900),
                        heat_buff(1004, 31340007, 178),
                    ],
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);

    assert_eq!(
        average_ally_attribute_delta(
            &managers.emitter,
            &managers.attribute,
            &managers.buff,
            &managers.hp,
            AttrId::DmgBonus,
        ),
        900
    );
    assert_eq!(
        average_ally_attribute_delta(
            &managers.emitter,
            &managers.attribute,
            &managers.buff,
            &managers.hp,
            AttrId::CriticalRate,
        ),
        178
    );
}

#[test]
fn emitter_attack_rate_remainder_preserves_fractional_ally_average() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11), entity(12), entity(13)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    for uid in [10, 11, 12, 13] {
        managers.buff.add(&managers.hp, uid, uid, 304121213, 0);
    }
    managers.buff.add(&managers.hp, 13, 13, 101, 0);

    let avg = average_ally_attribute_delta(
        &managers.emitter,
        &managers.attribute,
        &managers.buff,
        &managers.hp,
        AttrId::Attack,
    );
    let (remainder, count) =
        average_ally_attack_rate_remainder(&managers.emitter, &managers.buff, &managers.hp)
            .unwrap();
    let base_attack = 1_791_i64;
    let truncated = base_attack * i64::from(1000 + avg) / 1000;
    let exact = base_attack * (i64::from(1000 + avg) * count + remainder) / (1000 * count);
    assert_eq!(count, 4);
    assert_eq!((avg, remainder), (262, 2));
    assert_eq!(truncated, 2260);
    assert_eq!(exact, 2261);
}

#[test]
fn emitter_critical_rate_averages_ally_equip_attr_bonus() {
    crate::test_support::init_config();
    let entity = |uid, equips, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        equips,
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, Vec::new(), Vec::new()),
                entity(
                    11,
                    vec![sonettobuf::EquipRecord {
                        equip_id: Some(1507),
                        equip_lv: Some(50),
                        break_lv: Some(2),
                        ..Default::default()
                    }],
                    vec![sonettobuf::BuffInfo {
                        uid: Some(1001),
                        buff_id: Some(30042),
                        from_uid: Some(11),
                        ..Default::default()
                    }],
                ),
                entity(12, Vec::new(), Vec::new()),
                entity(13, Vec::new(), Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = crate::engine::manager::BattleManagers::seeded(&fight);

    assert_eq!(average_ally_critical_rate_delta(&managers), 35);
}
