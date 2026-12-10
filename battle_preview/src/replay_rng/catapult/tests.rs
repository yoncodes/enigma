use super::*;
use sonettobuf::ActEffect;

#[test]
fn imports_only_an_unambiguous_complete_catapult_route() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30980111], []);
    let record = |target, ordinal, count| ActEffect {
        target_id: Some(target),
        effect_type: Some(EffectType::Catapultbuff as i32),
        effect_num: Some(ordinal),
        reserve_id: Some(count),
        ..Default::default()
    };
    let observed = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(-1),
        to_id: Some(-7),
        act_id: Some(30980111),
        act_effect: vec![record(-7, 1, 2), record(-3, 2, 1), record(-5, 3, 1)],
        ..Default::default()
    };
    let mut round = FightRound {
        fight_step: vec![observed.clone()],
        ..Default::default()
    };
    let choices = choices(&catalog, &round);
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].hops, [-3, -5]);
    let mut other = observed;
    other.act_effect.pop();
    round.fight_step.push(other);
    assert!(super::choices(&catalog, &round).is_empty());
    round.fight_step.remove(0);
    assert!(super::choices(&catalog, &round).is_empty());
}
