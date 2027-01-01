use super::*;

#[test]
fn received_specific_skill_grants_moxie_to_the_right_recipient_only_once_per_hit() {
    let db = crate::test_support::game_data();
    let unit = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        entity_type: Some(team),
        position: Some(1),
        model_id: Some(if team == 1 { 3029 } else { 90212101 }),
        current_hp: Some(100_000),
        ex_point: Some(0),
        ex_point_max: Some(5),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (passive, skill, attacker, receiver) in [
        (390100120, 30290111, 0, 2),
        (390100120, 30290112, 1, 1),
        (390100120, 30290113, 2, 0),
        (9270102, 30290111, 0, 1),
        (9270102, 30290112, 0, 0),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    skill_group1: vec![30290111, 30290112, 30290113],
                    ..unit(10, 1)
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    passive_skill: vec![passive],
                    ..unit(-1, 2)
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut rng = RoundDeterminism::with_seed(421);
        for turn in 1..=2 {
            let mut invocation = SkillInvocation::from(SkillRequest {
                source_uid: 10,
                skill_id: skill,
            });
            invocation.mode = SkillExecutionMode::Active;
            invocation.target = SkillTarget::Explicit(-1);
            let result = run(
                &mut managers,
                &pool,
                &catalog,
                &mut rng,
                TargetContext {
                    current_round: 1,
                    ..Default::default()
                },
                [RuleOp::Skill(invocation)],
            )
            .unwrap();
            assert!(
                result
                    .events
                    .iter()
                    .any(|e| matches!(e,BattleEvent::Hit(hit) if hit.target_uid == -1))
            );
            let repeats = if passive == 9270102 { 1 } else { turn };
            assert_eq!(
                (managers.ex_point.get(10), managers.ex_point.get(-1)),
                (attacker * repeats, receiver * repeats),
                "passive {passive} skill {skill} hit {turn}"
            );
        }
    }
}

#[test]
fn reality_attack_reacts_for_a_secondary_target_before_damage() {
    crate::test_support::init_config();
    let entity = |uid, team, position, model_id| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        entity_type: Some(team),
        model_id: Some(model_id),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let passive = 1163855086;
    for (hero, skill, expected_grants) in [(3120, 31200111, 1), (3134, 31340131, 0)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![entity(10, 1, 1, hero)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    entity(-1, 2, 1, 1163852116),
                    FightEntityInfo {
                        passive_skill: vec![passive],
                        ..entity(-2, 2, 2, 1163852086)
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill, passive], []);
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: skill,
        });
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        let first_enemy_hit = result.events.iter().position(|event| {
            matches!(event, BattleEvent::Hit(hit) if hit.skill_id == skill && hit.target_uid < 0)
        }).unwrap();
        assert!(result.events.iter().any(|event| {
            matches!(event, BattleEvent::Hit(hit) if hit.skill_id == skill && hit.target_uid == -2)
        }));
        let grants = result.events.iter().enumerate().filter(|(_, event)| {
            matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 4101)
        }).collect::<Vec<_>>();
        assert_eq!(grants.len(), expected_grants);
        for (index, event) in grants {
            let BattleEvent::BuffAdded(change) = event else {
                unreachable!()
            };
            assert!(index < first_enemy_hit);
            assert_eq!(
                (change.source_uid, change.target_uid, change.after_amount),
                (-2, 10, 1)
            );
        }
    }
}

#[test]
fn veil_changes_to_the_actual_attackers_afflatus_only_after_the_hit() {
    let db = crate::test_support::game_data();
    for (career, has_veil, expected) in [(1, true, 1), (6, true, 6), (4, false, 2)] {
        let actor = |uid, team, attr| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            entity_type: Some(team),
            position: Some(1),
            career: Some(attr),
            current_hp: Some(5000),
            attr: Some(HeroAttribute {
                hp: Some(5000),
                attack: Some(50),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut target = actor(-1, 2, 2);
        target.passive_skill = vec![1195001];
        if has_veil {
            target.buffs.push(BuffInfo {
                uid: Some(100),
                from_uid: Some(-1),
                buff_id: Some(11950011),
                duration: Some(1),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    model_id: Some(3023),
                    skill_group1: vec![30230111],
                    ..actor(10, 1, career)
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![target],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 30230111,
        });
        cast.target = SkillTarget::Explicit(-1);
        cast.mode = SkillExecutionMode::Active;
        cast.card_index = 1;
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
            [RuleOp::Skill(cast)],
        )
        .unwrap();
        assert!(result.events.iter().any(
            |event| matches!(event, BattleEvent::Hit(hit) if hit.source_uid == 10 && hit.target_uid == -1)
        ));
        assert_eq!(managers.entity.identity(-1).unwrap().career, Some(expected));
        assert_eq!(managers.entity.identity(10).unwrap().career, Some(career));
    }
}

fn attack_passive_holder(
    passives: &[i32],
    buff: Option<i32>,
    skill: i32,
    critical: bool,
) -> (i32, BattleManagers) {
    let db = crate::test_support::game_data();
    let unit = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        entity_type: Some(team),
        position: Some(1),
        current_hp: Some(100_000),
        ex_point: Some(0),
        ex_point_max: Some(5),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                model_id: Some(3023),
                skill_group1: vec![30230111, 30230112, 30230113],
                ex_skill: Some(30230131),
                ..unit(10, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: passives.to_vec(),
                buffs: buff
                    .into_iter()
                    .map(|id| BuffInfo {
                        uid: Some(101),
                        from_uid: Some(10),
                        buff_id: Some(id),
                        layer: Some(1),
                        duration: Some(2),
                        ..Default::default()
                    })
                    .collect(),
                ..unit(-1, 2)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(if critical { 2000 } else { -1000 }),
            cri_dmg: Some(1500),
            ..Default::default()
        },
    );
    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: skill,
    });
    cast.mode = SkillExecutionMode::Active;
    cast.target = SkillTarget::Explicit(-1);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::with_seed(421),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(cast)],
    )
    .unwrap();
    let hit = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::Hit(hit) if hit.skill_id == skill && hit.target_uid == -1 => Some(hit),
            _ => None,
        })
        .unwrap();
    assert_eq!(hit.is_crit, critical);
    (hit.resolved_damage, managers)
}

fn attack_collection_target(
    passive: Option<i32>,
    buff: Option<i32>,
    skill: i32,
    critical: bool,
) -> i32 {
    attack_passive_holder(passive.as_slice(), buff, skill, critical).0
}

#[test]
fn collection_target_critical_defense_changes_only_a_matching_critical_spell() {
    for (passive, status, bonus_on_crit) in [
        (91120063, 4150001, 900),
        (91120064, 30980111, 900),
        // One layer of fear also lowers damage reduction by 1%.
        (91120066, 90101, 909),
    ] {
        for (skill, critical, buff, bonus) in [
            (30230111, true, Some(status), bonus_on_crit),
            (30230111, false, Some(status), 0),
            (30230111, true, None, 0),
            (30230131, true, Some(status), 0),
        ] {
            let baseline = attack_collection_target(None, buff, skill, critical);
            let actual = attack_collection_target(Some(passive), buff, skill, critical);
            assert_eq!(
                actual - baseline,
                bonus,
                "passive {passive} skill {skill} status {buff:?}"
            );
        }
    }
}

#[test]
fn collection_target_poison_group_checks_the_recipient_and_other_poison_sources() {
    for (buff, bonus) in [
        (Some(30560101), 600),
        (Some(30980111), 600),
        (Some(4150001), 0),
        (None, 0),
    ] {
        let baseline = attack_collection_target(None, buff, 30230111, false);
        let actual = attack_collection_target(Some(91110104), buff, 30230111, false);
        assert_eq!(actual - baseline, bonus, "status {buff:?}");
    }
}
