use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::fight;
use crate::dungeon::BuiltFight;

fn tables() -> &'static config::GameDB {
    crate::test_support::init_config();
    config::configs::get()
}

#[test]
fn boss_five_setup_is_derived_from_the_captured_config_chain() {
    let tables = tables();
    let plan = tables
        .tower_talent_plan
        .iter()
        .find(|plan| plan.boss_id == 5 && plan.plan_id == 502)
        .unwrap();
    let talents = fight::system_plan_talents(tables, 5, 10, &plan.talent_ids);
    let mut built = BuiltFight {
        player_level: 0,
        fight: Fight {
            attacker: Some(FightTeam {
                entitys: (1..=4)
                    .map(|career| FightEntityInfo {
                        uid: Some(career as i64),
                        level: Some(180),
                        career: Some(career),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }),
            ..Default::default()
        },
        ex_attributes: vec![],
        sp_attributes: vec![],
        tower_rules: Default::default(),
    };

    fight::apply_assist_boss(tables, 401_299_742, 5, 10, &talents, &mut built).unwrap();

    let team = built.fight.attacker.unwrap();
    let boss = team.assist_boss.unwrap();
    assert_eq!(talents.len(), 15);
    assert_eq!(boss.uid, Some(-1));
    assert_eq!(boss.attr.unwrap().attack, Some(2380));
    assert_eq!(boss.power_infos[0].power_id, Some(4));
    assert_eq!(boss.passive_skill.len(), 14);
    assert_eq!(
        team.assist_boss_info.unwrap().skills[0].skill_id,
        Some(1251001)
    );
    assert!(team.entitys.iter().all(|hero| {
        [1252007, 1252008, 1252009, 123900605, 1259001, 1252001]
            .iter()
            .all(|skill| hero.passive_skill.contains(skill))
    }));
}

#[test]
fn tower_extra_rules_keep_virtual_and_entity_ownership_separate() {
    let tables = tables();
    let mut built = BuiltFight {
        player_level: 0,
        fight: Fight {
            battle_id: Some(9_000_261),
            episode_id: Some(90_002_601),
            attacker: Some(FightTeam {
                entitys: (1..=4)
                    .map(|uid| FightEntityInfo {
                        uid: Some(uid),
                        level: Some(1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    passive_skill: vec![370_003_002, 370_003_012, 2307, 523_005_001],
                    ..Default::default()
                }],
                sp_entitys: vec![FightEntityInfo {
                    uid: Some(-7),
                    passive_skill: vec![523_004_901, 523_004_902, 370_003_002, 370_003_012],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        },
        ex_attributes: vec![],
        sp_attributes: vec![],
        tower_rules: Default::default(),
    };

    fight::apply_assist_boss(tables, 1, 1, 5, &[101], &mut built).unwrap();

    assert_eq!(
        built.tower_rules.side_skills,
        vec![crate::engine::fight::rules::OwnedBattleSkill {
            owner_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
            skill_id: 370002010,
        }]
    );
    assert_eq!(built.tower_rules.defender_passives, [370001020]);
    let replay = fight::system_plan_rules(tables, &built.fight, 101).unwrap();
    assert_eq!(replay.side_skills, built.tower_rules.side_skills);
    assert_eq!(
        replay.defender_passives,
        built.tower_rules.defender_passives
    );
    assert!(
        !built
            .fight
            .attacker
            .unwrap()
            .assist_boss
            .unwrap()
            .passive_skill
            .contains(&370002010)
    );
    let defender = built.fight.defender.unwrap();
    assert_eq!(
        defender.entitys[0].passive_skill,
        [370_003_002, 370_003_012, 370_001_020, 2307, 523_005_001],
    );
    assert_eq!(
        defender.sp_entitys[0].passive_skill,
        [
            523_004_901,
            523_004_902,
            370_003_002,
            370_003_012,
            370_001_020
        ],
    );
}

#[test]
fn extra_rules_preserve_config_order_and_reject_malformed_values() {
    use super::{ExtraRules, TowerRuleError};

    let rules = ExtraRules::parse(["", "2#9|1#7|2#10|2#9|1#7"].into_iter()).unwrap();
    assert_eq!(rules.defender_passives, [9, 10]);
    assert_eq!(rules.side_skills.len(), 1);
    assert_eq!(rules.side_skills[0].skill_id, 7);
    for raw in ["2", "2#bad", "bad#9"] {
        assert!(matches!(
            ExtraRules::parse([raw].into_iter()),
            Err(TowerRuleError::Malformed(value)) if value == raw
        ));
    }
    assert!(matches!(
        ExtraRules::parse(["3#9"].into_iter()),
        Err(TowerRuleError::UnsupportedKind(3))
    ));
}

#[test]
fn tower_teach_stage_allocates_assist_boss_and_defenders_after_trial_heroes() {
    crate::test_support::init_config();
    let tables = crate::test_support::game_data();
    let fight_group = sonettobuf::FightGroup {
        assist_boss_id: Some(3),
        trial_hero_list: vec![
            sonettobuf::TrialHero {
                trial_id: Some(1273041),
                pos: Some(1),
                ..Default::default()
            },
            sonettobuf::TrialHero {
                trial_id: Some(1273042),
                pos: Some(2),
                ..Default::default()
            },
            sonettobuf::TrialHero {
                trial_id: Some(1273043),
                pos: Some(3),
                ..Default::default()
            },
            sonettobuf::TrialHero {
                trial_id: Some(1273044),
                pos: Some(4),
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let mut built = crate::dungeon::build_fight(
        crate::catalog::BattleCatalog::new(tables),
        &crate::dungeon::BattleRoster {
            user_id: 1,
            player_level: 80,
            ..Default::default()
        },
        90300301,
        9030211,
        &fight_group,
        crate::dungeon::FightOptions::default(),
        None,
    )
    .unwrap();
    fight::apply_assist_boss(tables, 1, 3, 10, &[], &mut built).unwrap();

    let attacker = built.fight.attacker.as_ref().unwrap();
    let trial_uids: Vec<_> = attacker
        .entitys
        .iter()
        .map(|entity| entity.uid.unwrap())
        .collect();
    assert_eq!(trial_uids, vec![-1, -2, -3, -4]);
    let boss = attacker.assist_boss.as_ref().unwrap();
    assert_eq!(boss.uid, Some(-5));
    assert_eq!(boss.enhance_info_box.as_ref().unwrap().uid, Some(-5));
    assert!(built.ex_attributes.iter().any(|(uid, _)| *uid == -5));

    let defender_uids: Vec<_> = built
        .fight
        .defender
        .as_ref()
        .unwrap()
        .entitys
        .iter()
        .map(|entity| entity.uid.unwrap())
        .collect();
    assert!(defender_uids.iter().all(|uid| *uid <= -6));
}
