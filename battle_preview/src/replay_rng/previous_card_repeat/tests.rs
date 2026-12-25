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
