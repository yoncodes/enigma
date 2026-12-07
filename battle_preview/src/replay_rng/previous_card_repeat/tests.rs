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
