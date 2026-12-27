use sonettobuf::ActEffect;

use super::*;

#[test]
fn ranked_previous_card_rule_reads_the_authored_roll_and_ranks() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370002100], []);
    assert_eq!(
        previous_card_repeat_rule(&catalog, 370002100),
        Some((552402, &[2, 3][..]))
    );
}

#[test]
fn previous_card_repeat_requires_one_child_casting_the_same_incantation() {
    let source_uid = 10;
    let skill_id = 30800112;
    let reaction_id = 370002100;
    let cast = |skill_id| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(skill_id),
        from_id: Some(source_uid),
        ..Default::default()
    };
    let child = |step| ActEffect {
        fight_step: Some(step),
        ..Default::default()
    };
    let mut action = cast(skill_id);
    action.card_index = Some(6);
    assert_eq!(observed_repeat(&action, reaction_id), Some(false));

    let mut reaction = cast(reaction_id);
    reaction.act_effect.push(child(cast(30800111)));
    action.act_effect.push(child(reaction.clone()));
    assert_eq!(observed_repeat(&action, reaction_id), None);

    reaction.act_effect = vec![child(cast(skill_id))];
    action.act_effect = vec![child(reaction.clone())];
    assert_eq!(observed_repeat(&action, reaction_id), Some(true));

    action.act_effect.push(child(reaction));
    assert_eq!(observed_repeat(&action, reaction_id), None);
}

#[test]
fn active_incantation_accepts_ranked_skill3_and_rejects_ultimate() {
    crate::init_test_config();
    let fight = sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                model_id: Some(3116),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![31160111, 31160112, 31160113],
                skill_group2: vec![31160121, 31160122, 31160123],
                ex_skill: Some(31160131),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(config::configs::get()),
        fight,
        Default::default(),
    )
    .unwrap();
    let step = |skill_id| FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(skill_id),
        from_id: Some(10),
        card_index: Some(3),
        ..Default::default()
    };

    assert_eq!(
        active_incantation(&runtime, &step(31160102)),
        Some((
            SkillRequest {
                source_uid: 10,
                skill_id: 31160102,
            },
            3
        ))
    );
    assert_eq!(active_incantation(&runtime, &step(31160131)), None);
    assert_eq!(active_incantation(&runtime, &step(31160141)), None);
}

#[test]
fn choices_seeds_non_repeating_card_when_another_card_by_same_hero_repeats() {
    crate::init_test_config();
    let fight = sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                model_id: Some(3116),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![31160111, 31160112, 31160113],
                skill_group2: vec![31160121, 31160122, 31160123],
                ex_skill: Some(31160131),
                passive_skill: vec![370002100],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(config::configs::get()),
        fight,
        Default::default(),
    )
    .unwrap();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [370002100], []);

    let non_repeating = FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(31160102),
        from_id: Some(10),
        card_index: Some(3),
        ..Default::default()
    };
    let mut repeating = FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(31160123),
        from_id: Some(10),
        card_index: Some(9),
        ..Default::default()
    };
    repeating.act_effect.push(ActEffect {
        fight_step: Some(FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(370002100),
            from_id: Some(10),
            act_effect: vec![ActEffect {
                fight_step: Some(FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(31160123),
                    from_id: Some(10),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let round = FightRound {
        fight_step: vec![non_repeating, repeating],
        ..Default::default()
    };

    let seeded = choices(&runtime, &catalog, &round);
    assert_eq!(
        seeded,
        vec![
            PreviousCardRepeatRoll {
                action: SkillRequest {
                    source_uid: 10,
                    skill_id: 31160102,
                },
                card_index: 3,
                reaction: ConditionRandomChoice {
                    skill_id: 370002100,
                    source_uid: 10,
                    opcode: 552402,
                    roll: 999,
                },
            },
            PreviousCardRepeatRoll {
                action: SkillRequest {
                    source_uid: 10,
                    skill_id: 31160123,
                },
                card_index: 9,
                reaction: ConditionRandomChoice {
                    skill_id: 370002100,
                    source_uid: 10,
                    opcode: 552402,
                    roll: 0,
                },
            },
        ]
    );
}
