use super::*;
use crate::engine::skill::rule::{DefinitionKey, RuleDomain};
use sonettobuf::{BuffInfo, FightTeam, HeroAttribute};

#[test]
fn combatant_summon_appends_its_configured_battle_rules() {
    let (fight, summon) = summon_fixture();
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let summoned = managers.execute_entity(summon).unwrap();

    let expected = &[2307, 523_005_001, 370_003_002, 370_003_012][..];
    assert_eq!(summoned.entity.passive_skill, expected);
    let uid = summoned.entity.uid.unwrap();
    assert_eq!(managers.entity.passive_skills(uid), Some(expected));
    assert_eq!(
        managers.entity.passive_source(uid, 370_003_002),
        PassiveSourceKind::BattleRule
    );
}

#[test]
fn summon_uses_active_opposing_array_skills() {
    use crate::engine::manager::field::{FieldCommand, FieldDefinition, FieldOperation};

    let (fight, summon) = summon_fixture();
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50019, "AddMagicCircle"),
    };
    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::DeployIfAbsent {
                definition: FieldDefinition {
                    field_id: 22_100_003,
                    duration: 2,
                },
                create_uid: 1,
                initial_level: 0,
                thresholds: Vec::new(),
            },
        })
        .unwrap();

    let active = managers.execute_entity(summon).unwrap();
    let uid = active.entity.uid.unwrap();
    let native = [2307, 523_005_001, 370_003_002, 370_003_012];
    assert_eq!(managers.entity.passive_skills(uid), Some(native.as_slice()));
    assert_eq!(
        active.entity.passive_skill,
        [2307, 523_005_001, 370_003_002, 370_003_012, 30_980_151]
    );

    managers
        .field
        .execute_command(FieldCommand {
            origin,
            team: 1,
            operation: FieldOperation::Remove,
        })
        .unwrap();
    let next = managers
        .execute_entity(EntityCommand {
            operation: EntityOperation::SummonCombatant {
                model_id: 900_026_102,
                position: 2,
            },
            ..summon
        })
        .unwrap();
    assert_eq!(next.entity.passive_skill, native);
}

#[test]
fn tower_passives_follow_the_defender_roster_into_summons_and_replacements() {
    let (fight, summon) = summon_fixture();
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    managers
        .entity
        .extend_battle_rule_passives(Side::Defender, vec![370_001_020]);
    let tower_summon = managers.execute_entity(summon).unwrap();
    assert_eq!(
        tower_summon.entity.passive_skill,
        [2307, 523_005_001, 370_003_002, 370_003_012, 370_001_020]
    );
    assert_eq!(
        managers
            .entity
            .passive_source(tower_summon.entity.uid.unwrap(), 370_001_020),
        PassiveSourceKind::BattleRule,
    );

    managers.entity.replace_team_roster(
        crate::catalog::BattleCatalog::new(config::configs::get()),
        Side::Defender.team_type(),
        &[FightEntityInfo {
            uid: Some(-100),
            team_type: Some(Side::Defender.team_type()),
            passive_skill: vec![2307, 523_005_001],
            ..Default::default()
        }],
        &[],
    );
    assert_eq!(
        managers.entity.passive_skills(-100),
        Some(&[370_003_002, 370_003_012, 370_001_020, 2307, 523_005_001][..]),
    );
    assert_eq!(
        managers.entity.passive_source(-100, 370_001_020),
        PassiveSourceKind::BattleRule
    );
}

#[test]
fn configured_ultimate_kind_applies_only_to_the_current_ultimate() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                ex_skill: Some(900),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);

    manager
        .execute_skill_command(EntitySkillCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(100012, "EzioBigSkillWeapon2"),
            },
            target_uid: 10,
            effect: EntitySkillEffect::UltimateKind(ExtraSkillKind::ExtraAction),
        })
        .unwrap();

    assert_eq!(
        manager.skill_kind(10, 900),
        Some(ExtraSkillKind::ExtraAction)
    );
    assert_eq!(manager.skill_kind(10, 901), None);
    assert_eq!(manager.skill_kind(11, 900), None);
}

#[test]
fn special_summon_uses_a_uid_after_the_configured_wave_roster() {
    crate::test_support::init_config();
    let mut fight = Fight {
        battle_id: Some(2514),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60056, "SummonSp2"),
    };

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin,
                source_uid: -2,
                target_uid: -2,
                operation: EntityOperation::SummonSpecial { model_id: 151416 },
            },
            &HpManager::default(),
        )
        .unwrap();
    manager.sync_to_fight(&mut fight);

    assert_eq!(changes.entity.uid, Some(-8));
    assert_eq!(changes.entity.position, Some(SPECIAL_POSITION));
    assert_eq!(changes.entity.model_id, Some(151416));
    assert_eq!(fight.defender.unwrap().sp_entitys, vec![changes.entity]);
}

#[test]
fn attacker_summon_keeps_its_registered_team_despite_negative_uid() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60056, "SummonSp2"),
                },
                source_uid: 10,
                target_uid: 10,
                operation: EntityOperation::SummonSpecial { model_id: 151416 },
            },
            &HpManager::default(),
        )
        .unwrap();
    let summoned_uid = changes.entity.uid.unwrap();

    assert!(summoned_uid < 0);
    assert_eq!(manager.team_type(summoned_uid), Some(1));
}

#[test]
fn transform_replaces_identity_without_changing_uid_or_position() {
    crate::test_support::init_config();
    let mut original = Defender::test_monster(251417, -7, 1, 2).unwrap();
    original.passive_skill.push(71004);
    original.buffs.push(BuffInfo {
        buff_id: Some(229103),
        uid: Some(100_007),
        from_uid: Some(-7),
        ..Default::default()
    });
    let mut fight = Fight {
        battle_id: Some(2514),
        defender: Some(FightTeam {
            entitys: vec![original],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -7,
                target_uid: -7,
                operation: EntityOperation::Transform {
                    model_id: 251407,
                    parameters: [1000, 1],
                },
            },
            &hp,
        )
        .unwrap();
    manager.sync_to_fight(&mut fight);

    assert_eq!(changes.entity.uid, Some(-7));
    assert_eq!(changes.entity.position, Some(1));
    assert_eq!(changes.entity.model_id, Some(251407));
    assert!(changes.entity.passive_skill.contains(&1144005));
    assert!(!changes.entity.passive_skill.contains(&1144006));
    assert!(changes.entity.passive_skill.contains(&71004));
    assert!(changes.entity.buffs.is_empty());
    assert_eq!(
        manager.passive_override(-7),
        Some(changes.entity.passive_skill.as_slice())
    );
    assert_eq!(fight.defender.unwrap().entitys[0].model_id, Some(251407));
}

#[test]
fn transform_carries_encounter_attribute_scaling_into_the_new_form() {
    crate::test_support::init_config();
    let mut original = Defender::test_monster(30111001, -1, 1, 2).unwrap();
    original.passive_skill.splice(0..0, [530000151, 71004]);
    let captured = HeroAttribute {
        hp: Some(67_680),
        attack: Some(1_696),
        defense: Some(1_000),
        mdefense: Some(736),
        technic: Some(210),
        multi_hp_idx: Some(0),
        multi_hp_num: Some(0),
    };
    original.current_hp = Some(0);
    original.attr = Some(captured);
    original.base_attr = Some(captured);
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![original],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::Transform {
                    model_id: 30111005,
                    parameters: [1000, 0],
                },
            },
            &hp,
        )
        .unwrap();

    let restored = HeroAttribute {
        multi_hp_idx: Some(-1),
        ..captured
    };
    assert_eq!(changes.entity.attr, Some(restored));
    assert_eq!(changes.entity.base_attr, Some(restored));
    assert_eq!(changes.entity.current_hp, captured.hp);
    assert_eq!(
        changes.entity.passive_skill,
        [
            530000151, 71004, 530000741, 530000742, 530002746, 530000747, 530000153,
        ]
    );
}

#[test]
fn transform_without_hp_restoration_preserves_current_hp_and_phase_marker() {
    crate::test_support::init_config();
    let mut original = Defender::test_monster(900110103, -2, 1, 2).unwrap();
    original.current_hp = Some(658_185);
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![original],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let mut hp = HpManager::default();
    hp.seed(&fight);

    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(40006, "MonsterChange"),
                },
                source_uid: -2,
                target_uid: -2,
                operation: EntityOperation::Transform {
                    model_id: 900110104,
                    parameters: [0, 0],
                },
            },
            &hp,
        )
        .unwrap();

    assert_eq!(changes.entity.current_hp, Some(658_185));
    assert_eq!(changes.entity.attr.unwrap().multi_hp_idx, Some(0));
    assert_eq!(changes.entity.base_attr.unwrap().multi_hp_idx, Some(0));
}

#[test]
fn combatant_summon_joins_the_active_team_at_the_allocated_position() {
    crate::test_support::init_config();
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut manager = EntityManager::seed(&fight);
    let changes = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60008, "Summon"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::SummonCombatant {
                    model_id: 30111003,
                    position: 2,
                },
            },
            &HpManager::default(),
        )
        .unwrap();
    manager.sync_to_fight(&mut fight);

    assert_eq!(changes.entity.uid, Some(-2));
    assert_eq!(changes.entity.position, Some(2));
    assert_eq!(changes.entity.model_id, Some(30111003));
    assert_eq!(fight.defender.unwrap().entitys[1], changes.entity);

    let error = manager
        .execute_command_with_capacity(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60008, "Summon"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::SummonCombatant {
                    model_id: 30111003,
                    position: 4,
                },
            },
            &HpManager::default(),
            3,
        )
        .unwrap_err();
    assert_eq!(error, EntityCommandError::InvalidCommand);
}

#[test]
fn combatant_summon_takes_the_defeated_occupants_encounter_order() {
    crate::test_support::init_config();
    let entity = |uid, position, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 100), entity(-2, 2, 100), entity(-3, 3, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut manager = EntityManager::seed(&fight);

    let summoned = manager
        .execute_command(
            catalog(),
            EntityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60008, "Summon"),
                },
                source_uid: -1,
                target_uid: -1,
                operation: EntityOperation::SummonCombatant {
                    model_id: 30111003,
                    position: 3,
                },
            },
            &hp,
        )
        .unwrap()
        .entity
        .uid
        .unwrap();

    assert_eq!(
        manager.ordered_uids().collect::<Vec<_>>(),
        [-1, -2, summoned, -3]
    );
    assert_eq!(manager.roster_lane(-3), Some(RosterLane::Replaced));

    manager.sync_to_fight(&mut fight);
    assert_eq!(
        fight
            .defender
            .unwrap()
            .entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        [-1, -2, summoned]
    );
}

#[test]
fn summon_combatant_clears_buffs_on_replaced_defeated_owner_only() {
    crate::test_support::init_config();
    let halo = |uid| sonettobuf::BuffInfo {
        uid: Some(uid),
        buff_id: Some(31340001),
        from_uid: Some(10),
        layer: Some(4),
        count: Some(1),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1_000),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(0),
                    buffs: vec![halo(101)],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    team_type: Some(2),
                    position: Some(3),
                    current_hp: Some(0),
                    buffs: vec![halo(102)],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    assert!(managers.buff.has_buff_id(-2, 31340001));
    assert!(managers.buff.has_buff_id(-3, 31340001));

    let changes = managers
        .execute_entity(EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: EntityOperation::SummonCombatant {
                model_id: 900043102,
                position: 2,
            },
        })
        .unwrap();

    assert_eq!(changes.replaced_uid, Some(-2));
    assert!(!managers.buff.has_buff_id(-2, 31340001));
    assert!(managers.buff.has_buff_id(-3, 31340001));
}

#[test]
fn summon_replacement_preserves_array_owned_buffs_and_orders_array_exit_by_entity_order() {
    use crate::engine::{
        manager::{
            buff::{BuffCommand, BuffGrantChild, array::ArrayBuffOwner},
            field::{FieldDefinition, FieldState},
        },
        mechanic::array_lifetime,
        skill::rule::output::{BattleCommand, RuleOp},
    };

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    model_id: Some(900043101),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1000),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    model_id: Some(900043102),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(0),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    model_id: Some(900043102),
                    team_type: Some(2),
                    position: Some(3),
                    current_hp: Some(1000),
                    ..Default::default()
                },
            ],
            sp_entitys: vec![FightEntityInfo {
                uid: Some(-7),
                model_id: Some(900026101),
                team_type: Some(2),
                position: Some(5),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = crate::engine::manager::BattleManagers::seeded(&fight);
    let array_origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50019, "AddMagicCircle"),
    };
    let owner = ArrayBuffOwner {
        team: 1,
        field_id: 22_100_003,
        caster_uid: 10,
    };
    // Grant a non-array buff on -2 (should be cleared) and array-owned 30980131 on -1, -2, -3, and spEntity -7.
    managers.buff.add(&managers.hp, 10, -2, 31340001, 0);
    for target_uid in [-1, -2, -3, -7] {
        managers
            .execute_buff(BuffCommand::GrantArray {
                grant: BuffGrantChild {
                    origin: array_origin,
                    source_uid: 10,
                    target_uid,
                    buff_id: 30_980_131,
                    amount: None,
                    params: None,
                    act_info: None,
                },
                owner,
            })
            .unwrap();
    }

    let changes = managers
        .execute_entity(EntityCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60008, "Summon"),
            },
            source_uid: -1,
            target_uid: -1,
            operation: EntityOperation::SummonCombatant {
                model_id: 900043102,
                position: 2,
            },
        })
        .unwrap();
    let summoned_uid = changes.entity.uid.unwrap();
    assert_eq!(changes.replaced_uid, Some(-2));
    // Non-array buff on replaced -2 is cleared; array-owned buff on replaced -2 is preserved.
    assert!(!managers.buff.has_buff_id(-2, 31340001));
    assert!(managers.buff.has_buff_id(-2, 30_980_131));

    managers
        .execute_buff(BuffCommand::GrantArray {
            grant: BuffGrantChild {
                origin: array_origin,
                source_uid: 10,
                target_uid: summoned_uid,
                buff_id: 30_980_131,
                amount: None,
                params: None,
                act_info: None,
            },
            owner,
        })
        .unwrap();

    let field = FieldState {
        origin: array_origin,
        definition: FieldDefinition {
            field_id: 22_100_003,
            duration: 3,
        },
        team: 1,
        owner_uid: 10,
        create_uid: 10,
        level: 0,
        progress: 0,
        next_upgrade_progress: 0,
        terminal_progress: 0,
    };
    let exit_owners: Vec<i64> = array_lifetime::replace(&managers, field, array_origin)
        .into_iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(remove))) => {
                Some(remove.target_uid)
            }
            _ => None,
        })
        .collect();
    assert_eq!(exit_owners, vec![-1, summoned_uid, -3, -7, -2]);
}
