use super::*;

#[test]
fn buff_incantation_settles_before_its_psychube_and_ally_cast_reactions() {
    crate::test_support::init_config();
    let ally = |uid, model_id, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    equips: vec![sonettobuf::EquipRecord {
                        equip_id: Some(1515),
                        refine_lv: Some(1),
                        ..Default::default()
                    }],
                    passive_skill: vec![431511],
                    skill_group2: vec![30730241],
                    ..ally(10, 3073, 1)
                },
                FightEntityInfo {
                    passive_skill: vec![30950143],
                    ..ally(11, 3095, 2)
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: 30730241,
    });
    cast.mode = SkillExecutionMode::Active;
    cast.target = SkillTarget::Explicit(11);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(cast)],
    )
    .unwrap();

    let grants = result.events.iter().filter_map(|event| match event {
        BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)
            if matches!(
                change.buff_id,
                4150002 | 30730211 | 30730241 | 431811 | 30950113
            ) =>
        {
            Some((change.target_uid, change.buff_id))
        }
        _ => None,
    });
    assert_eq!(
        grants.collect::<Vec<_>>(),
        [
            (10, 4150002),
            (10, 30730211),
            (10, 30730241),
            (10, 431811),
            (11, 30950113),
            (10, 30950113),
        ]
    );
    assert_eq!(managers.buff.buff_id_amount(10, 431811), 1);
}

#[test]
fn single_target_attack_psychube_commits_between_damage_and_cast_completion() {
    crate::test_support::init_config();
    const REHABILITATION: i32 = 30770114;
    const FOR_REHABILITATION: i32 = 432611;
    const ULTIMATE_MARKER: i32 = 432621;
    const DAMAGE_BONUS: i32 = 432631;
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for has_marker in [false, true] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    model_id: Some(3077),
                    equips: vec![sonettobuf::EquipRecord {
                        equip_id: Some(1526),
                        refine_lv: Some(1),
                        ..Default::default()
                    }],
                    passive_skill: vec![FOR_REHABILITATION],
                    skill_group1: vec![REHABILITATION],
                    buffs: has_marker
                        .then_some(BuffInfo {
                            uid: Some(1002),
                            buff_id: Some(ULTIMATE_MARKER),
                            from_uid: Some(10),
                            duration: Some(1),
                            ..Default::default()
                        })
                        .into_iter()
                        .collect(),
                    ..entity(10, 1)
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: REHABILITATION,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.target = SkillTarget::Explicit(-1);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(cast)],
        )
        .unwrap();

        let events = result.events.iter().filter_map(|event| match event {
            BattleEvent::HpLost {
                skill_id: REHABILITATION,
                target_uid: -1,
                ..
            } => Some("hit"),
            BattleEvent::BuffAdded(change)
                if change.buff_id == DAMAGE_BONUS && change.target_uid == 10 =>
            {
                Some("psychube")
            }
            BattleEvent::SkillAction(action)
                if action.skill_id == REHABILITATION
                    && action.phase == crate::engine::skill::action::SkillPhase::AfterHit =>
            {
                Some("after-hit")
            }
            BattleEvent::AllyAction(action) if action.skill_id == REHABILITATION => {
                Some("complete")
            }
            _ => None,
        });
        if has_marker {
            assert!(events.eq(["hit", "psychube", "after-hit", "complete"]));
        } else {
            assert!(events.eq(["hit", "after-hit", "complete"]));
        }
    }
}

#[test]
fn defeated_active_caster_still_triggers_after_hit_psychube_reaction() {
    crate::test_support::init_config();
    const WORK_OF_GENIUS: i32 = 304101142;
    const ADDIO_CODA: i32 = 434015;
    const ADDIO_CODA_EXTRA_ATTACK: i32 = 434025;
    const ON_DEATH_GENESIS: i32 = 5230173;

    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3041),
                    career: Some(2),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        attack: Some(10_000),
                        ..Default::default()
                    }),
                    equips: vec![sonettobuf::EquipRecord {
                        equip_id: Some(1540),
                        refine_lv: Some(5),
                        ..Default::default()
                    }],
                    passive_skill: vec![ADDIO_CODA],
                    skill_group1: vec![WORK_OF_GENIUS],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    position: Some(2),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            emitter: Some(crate::engine::manager::emitter::activation_entity()),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    attack: Some(10_000),
                    ..Default::default()
                }),
                passive_skill: vec![ON_DEATH_GENESIS],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.emitter.enable(
        crate::catalog::impromptu_definition(crate::test_support::game_data())
            .expect("impromptu definition"),
    );
    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: WORK_OF_GENIUS,
    });
    cast.mode = SkillExecutionMode::Active;
    cast.target = SkillTarget::Explicit(-1);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(cast)],
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 0);
    assert_eq!(managers.hp.current(-1), 0);
    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::BuffAdded(change)
            if change.target_uid == crate::engine::manager::emitter::UID
                && change.buff_id == ADDIO_CODA_EXTRA_ATTACK
    )));
}
