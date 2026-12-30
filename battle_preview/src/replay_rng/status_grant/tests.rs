use super::*;
use sonettobuf::{ActEffect, BuffInfo};

fn no_carriers(_: i64) -> Vec<(i64, i32, Vec<i32>)> {
    Vec::new()
}

fn opposing_sign(actor: i64, target: i64) -> bool {
    actor.signum() != target.signum()
}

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
    assert!(extract_choices(game, &round, no_carriers, opposing_sign).is_empty());

    cast.act_effect.push(ActEffect {
        fight_step: Some(reaction),
        ..Default::default()
    });
    round.fight_step = vec![cast.clone()];
    let grants = extract_choices(game, &round, no_carriers, opposing_sign);
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].applier, 11);
    assert_eq!(grants[0].recipients, [-2, -1]);

    round.fight_step.push(cast);
    let repeated = extract_choices(game, &round, no_carriers, opposing_sign);
    assert_eq!(repeated.len(), 2);
    assert_eq!(repeated[0].recipients, [-2, -1]);
    assert_eq!(repeated[1].recipients, [-2, -1]);

    // If any occurrence of the same (actor, skill) is ambiguous, fail closed for both.
    round.fight_step[1].act_effect.remove(0);
    assert!(extract_choices(game, &round, no_carriers, opposing_sign).is_empty());

    round.fight_step.pop();
    round.fight_step[0].act_effect.remove(0);
    assert!(extract_choices(game, &round, no_carriers, opposing_sign).is_empty());
}

#[test]
fn counts_nested_effect_applications_and_records_zero_hit_rolls() {
    crate::init_test_config();
    let game = config::configs::get();
    let buff_add = |from_uid, target_uid, buff_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_uid),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(from_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let nested_effect = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(10),
        to_id: Some(10),
        act_id: Some(30091120),
        act_effect: vec![buff_add(10, -1, 300901412), buff_add(10, -1, 300901412)],
        ..Default::default()
    };
    let reaction = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(11),
        to_id: Some(10),
        act_id: Some(30980142),
        act_effect: vec![buff_add(10, -1, 30980145), buff_add(10, -1, 30980145)],
        ..Default::default()
    };
    let nested_cast = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(30090114),
        act_effect: vec![
            buff_add(10, -1, 30091132),
            ActEffect {
                fight_step: Some(nested_effect),
                ..Default::default()
            },
            ActEffect {
                fight_step: Some(reaction),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let zero_hit_cast = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(11),
        act_id: Some(30980121),
        act_effect: vec![buff_add(11, -1, 30980121), buff_add(11, -1, 30980125)],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![nested_cast, zero_hit_cast],
        ..Default::default()
    };
    let grants = extract_choices(
        game,
        &round,
        |actor| {
            if actor == 11 {
                vec![(11, 30980142, vec![2, 4, 6])]
            } else {
                Vec::new()
            }
        },
        opposing_sign,
    );
    assert_eq!(grants.len(), 2);
    assert_eq!(grants[0].skill, 30090114);
    assert_eq!(grants[0].applications, BTreeMap::from([((-1, 6), 3)]));
    assert_eq!(grants[0].recipients, [-1, -1]);
    assert_eq!(grants[1].skill, 30980121);
    assert_eq!(
        grants[1].applications,
        BTreeMap::from([((-1, 2), 1), ((-1, 6), 1)])
    );
    assert!(grants[1].recipients.is_empty());
}

#[test]
fn extracts_nested_follow_up_skill_status_grants_independently() {
    crate::init_test_config();
    let game = config::configs::get();
    let buff_add = |from_uid, target_uid, buff_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_uid),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(from_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let follow_up_reaction = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(11),
        to_id: Some(10),
        act_id: Some(30980142),
        act_effect: vec![buff_add(10, -2, 30980145), buff_add(10, -1, 30980145)],
        ..Default::default()
    };
    let follow_up_skill = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31425141),
        act_effect: vec![
            buff_add(10, -1, 31423000),
            buff_add(10, -2, 31423000),
            ActEffect {
                fight_step: Some(follow_up_reaction),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let passive_trigger = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31425151),
        act_effect: vec![ActEffect {
            fight_step: Some(follow_up_skill),
            ..Default::default()
        }],
        ..Default::default()
    };
    let parent_reaction = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(11),
        to_id: Some(10),
        act_id: Some(30980142),
        act_effect: vec![buff_add(10, -1, 30980145)],
        ..Default::default()
    };
    let parent_skill = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31423112),
        act_effect: vec![
            buff_add(10, -1, 31423000),
            ActEffect {
                fight_step: Some(passive_trigger),
                ..Default::default()
            },
            ActEffect {
                fight_step: Some(parent_reaction),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![parent_skill],
        ..Default::default()
    };

    let grants = extract_choices(game, &round, no_carriers, opposing_sign);
    assert_eq!(grants.len(), 2);
    assert_eq!(grants[0].skill, 31425141);
    assert_eq!(
        grants[0].applications,
        BTreeMap::from([((-2, 6), 1), ((-1, 6), 1)])
    );
    assert_eq!(grants[0].recipients, [-2, -1]);
    assert_eq!(grants[1].skill, 31423112);
    assert_eq!(grants[1].applications, BTreeMap::from([((-1, 6), 1)]));
    assert_eq!(grants[1].recipients, [-1]);
}

#[test]
fn extracts_parent_grant_when_recast_repeats_same_skill_and_kills_target() {
    crate::init_test_config();
    let game = config::configs::get();
    let buff_add = |from_uid, target_uid, buff_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_uid),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(from_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let parent_reaction = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(11),
        to_id: Some(10),
        act_id: Some(30980142),
        act_effect: vec![buff_add(10, -2, 30980145), buff_add(10, -2, 30980145)],
        ..Default::default()
    };
    let recast = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31424123),
        act_effect: vec![
            buff_add(10, -2, 31423000),
            buff_add(10, -2, 31423000),
            ActEffect {
                effect_type: Some(EffectType::Dead as i32),
                target_id: Some(-2),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let recast_trigger = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(370002100),
        act_effect: vec![ActEffect {
            fight_step: Some(recast),
            ..Default::default()
        }],
        ..Default::default()
    };
    let parent = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31424123),
        act_effect: vec![
            buff_add(10, -2, 31423000),
            buff_add(10, -2, 31423000),
            ActEffect {
                fight_step: Some(parent_reaction),
                ..Default::default()
            },
            ActEffect {
                fight_step: Some(recast_trigger),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![parent],
        ..Default::default()
    };

    let grants = extract_choices(
        game,
        &round,
        |actor| {
            if actor == 10 {
                vec![(11, 30980142, vec![2, 4, 6])]
            } else {
                Vec::new()
            }
        },
        opposing_sign,
    );
    assert_eq!(grants.len(), 1);
    assert_eq!(grants[0].skill, 31424123);
    assert_eq!(grants[0].applications, BTreeMap::from([((-2, 6), 2)]));
    assert_eq!(grants[0].recipients, [-2, -2]);
}

#[test]
fn unemitted_cast_before_emitted_same_skill_fails_closed() {
    crate::init_test_config();
    let game = config::configs::get();
    let buff_add = |from_uid, target_uid, buff_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_uid),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(from_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let killed_cast = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31424123),
        act_effect: vec![
            buff_add(10, -2, 31423000),
            ActEffect {
                effect_type: Some(EffectType::Dead as i32),
                target_id: Some(-2),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let reaction = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(11),
        to_id: Some(10),
        act_id: Some(30980142),
        act_effect: vec![buff_add(10, -3, 30980145)],
        ..Default::default()
    };
    let later_cast = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31424123),
        act_effect: vec![
            buff_add(10, -3, 31423000),
            ActEffect {
                fight_step: Some(reaction),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![killed_cast, later_cast],
        ..Default::default()
    };

    assert!(
        extract_choices(
            game,
            &round,
            |actor| {
                if actor == 10 {
                    vec![(11, 30980142, vec![2, 4, 6])]
                } else {
                    Vec::new()
                }
            },
            opposing_sign,
        )
        .is_empty()
    );
    // Also fails closed when no round-start carrier is active (e.g. mid-round carrier).
    assert!(extract_choices(game, &round, no_carriers, opposing_sign).is_empty());
}

#[test]
fn zero_hit_parent_with_nested_same_skill_fails_closed() {
    crate::init_test_config();
    let game = config::configs::get();
    let buff_add = |from_uid, target_uid, buff_id| ActEffect {
        effect_type: Some(EffectType::Buffadd as i32),
        target_id: Some(target_uid),
        buff: Some(BuffInfo {
            buff_id: Some(buff_id),
            from_uid: Some(from_uid),
            ..Default::default()
        }),
        ..Default::default()
    };
    let nested_reaction = FightStep {
        act_type: Some(ActType::Effect as i32),
        from_id: Some(11),
        to_id: Some(10),
        act_id: Some(30980142),
        act_effect: vec![buff_add(10, -2, 30980145)],
        ..Default::default()
    };
    let nested_recast = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31424123),
        act_effect: vec![
            buff_add(10, -2, 31423000),
            ActEffect {
                fight_step: Some(nested_reaction),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let parent_zero_hit = FightStep {
        act_type: Some(ActType::Skill as i32),
        from_id: Some(10),
        act_id: Some(31424123),
        act_effect: vec![
            buff_add(10, -2, 31423000),
            ActEffect {
                fight_step: Some(nested_recast),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![parent_zero_hit],
        ..Default::default()
    };

    assert!(
        extract_choices(
            game,
            &round,
            |actor| {
                if actor == 10 {
                    vec![(11, 30980142, vec![2, 4, 6])]
                } else {
                    Vec::new()
                }
            },
            opposing_sign,
        )
        .is_empty()
    );
    // Also fails closed when the no-reaction parent has no zero-hit observations (e.g. mid-round carrier).
    assert!(extract_choices(game, &round, no_carriers, opposing_sign).is_empty());
}
