use super::*;
use sonettobuf::{ActEffect, BuffInfo};

#[test]
fn imports_only_a_unique_grant_with_admitted_recipients() {
    crate::init_test_config();
    let game = config::configs::get();
    let poison = |uid| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(uid),
        buff: Some(BuffInfo {
            buff_id: Some(30980145),
            from_uid: Some(10),
            ..Default::default()
        }),
        ..Default::default()
    };
    let reaction = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(11),
        to_id: Some(10),
        act_id: Some(30980142),
        act_effect: vec![poison(-2), poison(-1)],
        ..Default::default()
    };
    let mut cast = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(30980121),
        act_effect: vec![poison(-1), poison(-2)],
        ..Default::default()
    };
    let mut round = FightRound {
        fight_step: vec![cast.clone()],
        ..Default::default()
    };
    assert!(choices(game, &round).is_empty());

    cast.act_effect.push(ActEffect {
        fight_step: Some(reaction),
        ..Default::default()
    });
    round.fight_step = vec![cast.clone()];
    let grants = choices(game, &round);
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].applier, 11);
    assert_eq!(grants[0].recipients, [-2, -1]);

    round.fight_step.push(cast);
    assert!(choices(game, &round).is_empty());

    round.fight_step.pop();
    round.fight_step[0].act_effect.remove(0);
    assert!(choices(game, &round).is_empty());
}
