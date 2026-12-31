use super::*;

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
