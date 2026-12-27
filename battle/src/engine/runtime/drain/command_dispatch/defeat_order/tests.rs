use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use crate::engine::{
    manager::{
        BattleManagers,
        hp::{DamageEffectKind, HpDamage, HurtInfoData},
    },
    runtime::drain::split_active_hit_event_groups,
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

use super::*;

#[test]
fn direct_defeats_follow_formation_after_shield_breaks() {
    crate::test_support::init_config();
    let golem = |uid, position, shield_uid| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(2),
        current_hp: Some(200),
        attr: Some(HeroAttribute {
            hp: Some(200),
            ..Default::default()
        }),
        shield_value: Some(100),
        buffs: vec![BuffInfo {
            uid: Some(shield_uid),
            buff_id: Some(11710021),
            from_uid: Some(uid),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(200),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![golem(-5, 1, 100), golem(-3, 2, 101)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let hits = [-3, -5]
        .into_iter()
        .map(|target_uid| {
            HpCommand::Damage(HpDamage {
                origin: CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(0, "SkillDamage"),
                },
                source_uid: 1,
                target_uid,
                amount: 500,
                config_effect: -1,
                effect_kind: DamageEffectKind::Normal,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    from_uid: 1,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 30950135,
                    damage_from: HurtDamageFromType::Skill,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Damage as i32,
                    display_amount: None,
                },
                leech: None,
            })
        })
        .collect();
    let executed = managers.execute_rule_hp_batch(hits).unwrap();
    let (mut immediate, _) =
        split_active_hit_event_groups(executed.iter().map(|hit| hit.events()).collect(), &[]);
    let deaths = direct_batch(
        &RuleOutcome::HpBatch(executed),
        &mut immediate,
        &managers.entity,
    )
    .expect("shielded direct defeats share the formation cohort");
    assert_eq!(
        deaths
            .iter()
            .map(|death| death.transition().target_uid)
            .collect::<Vec<_>>(),
        [-5, -3]
    );
    let [first, second, early_death, late_death] = immediate.as_slice() else {
        panic!("expected separate hit and defeat event groups");
    };
    assert!(
        matches!(first.as_slice(), [BattleEvent::BuffRemoved(change)] if change.target_uid == -3)
    );
    assert!(
        matches!(second.as_slice(), [BattleEvent::BuffRemoved(change)] if change.target_uid == -5)
    );
    assert!(
        matches!(early_death.as_slice(), [BattleEvent::EntityDied(event)] if event.target_uid == -5)
    );
    assert!(
        matches!(late_death.as_slice(), [BattleEvent::EntityDied(event)] if event.target_uid == -3)
    );
}

#[test]
fn direct_defeats_follow_formation_before_toughness_breaks() {
    crate::test_support::init_config();
    let entity = |uid, position, shield_uid: Option<i64>, toughness_point| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(2),
        current_hp: Some(if toughness_point > 0 && uid == -1 {
            2_000
        } else {
            200
        }),
        attr: Some(HeroAttribute {
            hp: Some(2_000),
            ..Default::default()
        }),
        shield_value: shield_uid.map(|_| 100),
        buffs: shield_uid
            .map(|uid_val| BuffInfo {
                uid: Some(uid_val),
                buff_id: Some(11710021),
                from_uid: Some(uid),
                ..Default::default()
            })
            .into_iter()
            .collect(),
        toughness_value: Some(toughness_point),
        toughness_point: Some(i32::from(toughness_point > 0)),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(200),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 1, None, 50),
                entity(-5, 2, Some(100), 50),
                entity(-3, 3, None, 50),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let hits = [-1, -3, -5]
        .into_iter()
        .map(|target_uid| {
            HpCommand::Damage(HpDamage {
                origin: CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(0, "SkillDamage"),
                },
                source_uid: 1,
                target_uid,
                amount: 1_000,
                config_effect: -1,
                effect_kind: DamageEffectKind::Normal,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    from_uid: 1,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 311401351,
                    damage_from: HurtDamageFromType::Skill,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Damage as i32,
                    display_amount: None,
                },
                leech: None,
            })
        })
        .collect();
    let executed = managers.execute_rule_hp_batch(hits).unwrap();
    let (mut immediate, _) =
        split_active_hit_event_groups(executed.iter().map(|hit| hit.events()).collect(), &[]);
    let deaths = direct_batch(
        &RuleOutcome::HpBatch(executed),
        &mut immediate,
        &managers.entity,
    )
    .expect("dying targets form a formation-ordered direct batch");
    assert_eq!(
        deaths
            .iter()
            .map(|death| death.transition().target_uid)
            .collect::<Vec<_>>(),
        [-5, -3]
    );

    let first_toughness = immediate
        .iter()
        .position(|group| {
            group
                .iter()
                .any(|event| matches!(event, BattleEvent::ToughnessBroken { .. }))
        })
        .expect("toughness breaks present");
    let death_positions: Vec<_> = immediate
        .iter()
        .enumerate()
        .filter_map(|(idx, group)| match group.as_slice() {
            [BattleEvent::EntityDied(event)] => Some((idx, event.target_uid)),
            _ => None,
        })
        .collect();
    assert_eq!(death_positions.len(), 2);
    assert_eq!(death_positions[0].1, -5);
    assert_eq!(death_positions[1].1, -3);
    assert!(
        death_positions
            .iter()
            .all(|(idx, _)| *idx < first_toughness)
    );
}

#[test]
fn leeching_direct_defeats_follow_formation_order() {
    crate::test_support::init_config();
    let enemy = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(2),
        current_hp: Some(200),
        attr: Some(HeroAttribute {
            hp: Some(200),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(500),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-12, 2), enemy(-13, 3), enemy(-14, 4)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let hits: Vec<HpCommand> = [-14, -12, -13]
        .into_iter()
        .map(|target_uid| {
            HpCommand::Damage(HpDamage {
                origin: CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(0, "SkillDamage"),
                },
                source_uid: 1,
                target_uid,
                amount: 500,
                config_effect: -1,
                effect_kind: DamageEffectKind::Normal,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: HurtInfoData {
                    from_uid: 1,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 30941171,
                    damage_from: HurtDamageFromType::Skill,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Damage as i32,
                    display_amount: None,
                },
                leech: Some(crate::engine::manager::hp::HpLeech {
                    rate: 100,
                    efficacy: 1_000,
                    hit_amount: 500,
                }),
            })
        })
        .collect();
    assert!(is_direct_attack_batch(&RuleOp::Command(
        BattleCommand::HpBatch(hits.clone())
    )));
    let executed = managers.execute_rule_hp_batch(hits).unwrap();
    let (mut immediate, _) =
        split_active_hit_event_groups(executed.iter().map(|hit| hit.events()).collect(), &[]);
    let deaths = direct_batch(
        &RuleOutcome::HpBatch(executed),
        &mut immediate,
        &managers.entity,
    )
    .expect("leeching direct defeats share the formation cohort");
    assert_eq!(
        deaths
            .iter()
            .map(|death| death.transition().target_uid)
            .collect::<Vec<_>>(),
        [-12, -13, -14]
    );
    let death_events: Vec<i64> = immediate
        .iter()
        .filter_map(|group| match group.as_slice() {
            [BattleEvent::EntityDied(event)] => Some(event.target_uid),
            _ => None,
        })
        .collect();
    assert_eq!(death_events, [-12, -13, -14]);
}
