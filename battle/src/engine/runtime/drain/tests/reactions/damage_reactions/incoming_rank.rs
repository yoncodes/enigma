use super::*;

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

#[test]
fn incoming_rank_set_excludes_both_higher_ranks_and_reads_the_hit_source() {
    for (skill, expected_damage, gain) in [
        (30230111, 1400, 1),
        (30230112, 2000, 0),
        (30230113, 3000, 0),
    ] {
        let (damage, managers) =
            attack_passive_holder(&[342440230, 342440260, 342440261], None, skill, false);
        assert_eq!(damage, expected_damage, "skill {skill}");
        assert_eq!(managers.ex_point.get(-1), gain, "skill {skill}");
        assert_eq!(managers.buff.has_buff_id(10, 7160021), gain == 1);
        assert_eq!(managers.buff.buff_id_amount(-1, 342440230), gain);
    }
}

#[test]
fn incoming_rank_set_distinguishes_group_hits_and_full_moxie_before_the_follow_up() {
    let db = crate::test_support::game_data();
    for (skill, moxie, receives_mark, retaliates) in [
        (30300111, 5, true, true),
        (30300111, 4, true, false),
        (30300112, 5, false, false),
        (30300113, 5, false, false),
        (30230111, 5, false, true),
    ] {
        let unit = |uid, team| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            entity_type: Some(team),
            position: Some(1),
            current_hp: Some(100_000),
            attr: Some(HeroAttribute {
                hp: Some(100_000),
                attack: Some(100),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut caster = unit(10, 1);
        if skill == 30230111 {
            caster.model_id = Some(3023);
            caster.skill_group1 = vec![30230111];
        } else {
            caster.model_id = Some(3030);
            caster.skill_group1 = vec![30300111, 30300112, 30300113];
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![caster],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        model_id: Some(3023),
                        ex_skill: Some(30230131),
                        passive_skill: vec![106340243, 342440262],
                        ex_point: Some(moxie),
                        ex_point_max: Some(5),
                        ..unit(-1, 2)
                    },
                    FightEntityInfo {
                        position: Some(2),
                        ..unit(-2, 2)
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: skill,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.card_index = 1;
        cast.target = SkillTarget::Explicit(-1);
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
        assert_eq!(
            managers.buff.has_buff_id(-1, 101711201),
            receives_mark,
            "skill {skill}"
        );
        let counters = result.events.iter().filter(|event| matches!(event,BattleEvent::Hit(hit) if hit.source_uid == -1 && hit.target_uid == 10 && hit.skill_id == 30230131)).count();
        assert_eq!(
            counters,
            usize::from(retaliates),
            "skill {skill} moxie {moxie}"
        );
    }
}
