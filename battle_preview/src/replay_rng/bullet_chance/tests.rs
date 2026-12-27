use sonettobuf::{ActEffect, BuffInfo, FightExPointInfo};

use super::*;

fn attack(skill: i32, target: i64, granted: bool) -> FightStep {
    let carrier = FightStep {
        act_type: Some(ActType::Effect as i32),
        act_id: Some(31260151),
        from_id: Some(10),
        to_id: Some(10),
        act_effect: vec![ActEffect {
            target_id: Some(10),
            effect_type: Some(EffectType::Buffupdate as i32),
            buff: Some(BuffInfo {
                buff_id: Some(31260151),
                from_uid: Some(10),
                count: Some(4),
                ..Default::default()
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut act_effect = vec![ActEffect {
        fight_step: Some(carrier),
        ..Default::default()
    }];
    if granted {
        act_effect.push(ActEffect {
            fight_step: Some(FightStep {
                act_type: Some(ActType::Skill as i32),
                act_id: Some(31260161),
                from_id: Some(10),
                to_id: Some(target),
                act_effect: vec![ActEffect {
                    target_id: Some(10),
                    effect_type: Some(EffectType::Expointchange as i32),
                    config_effect: Some(20002),
                    effect_num: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });
    }
    FightStep {
        act_type: Some(ActType::Skill as i32),
        act_id: Some(skill),
        from_id: Some(10),
        to_id: Some(target),
        act_effect,
        ..Default::default()
    }
}

fn empty_owner_state<'a>(moxie_max: Option<i32>) -> OwnerMoxieState<'a> {
    OwnerMoxieState {
        moxie_max,
        passives: &[],
        initial_buffs: Vec::new(),
    }
}

#[test]
fn bullet_chance_imports_only_unique_witnessed_reactions() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31260161], [31260151]);
    let mut round = FightRound {
        fight_step: vec![
            attack(31260171, -1, true),
            attack(31260171, -2, true),
            attack(31260171, -3, false),
        ],
        ..Default::default()
    };
    let charge_keys = |round: &FightRound| {
        observed_choices(&catalog, round, true, |_| empty_owner_state(None))
            .into_iter()
            .map(|choice| {
                (
                    choice.charge.action_skill_id,
                    choice.charge.target_uid,
                    choice.reaction.opcode,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        charge_keys(&round),
        [(31260171, -2, 552210), (31260171, -1, 552210)]
    );

    round.fight_step.push(attack(31260171, -1, false));
    round.fight_step.push(attack(31260111, -1, true));
    assert_eq!(
        charge_keys(&round),
        [(31260111, -1, 552210), (31260171, -2, 552210)]
    );
}

#[test]
fn repeated_bullet_spends_distinguish_observable_misses_from_capped_rewards() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31260161], [31260151]);
    let wound = |layer| ActEffect {
        target_id: Some(10),
        effect_type: Some(EffectType::Buffupdate as i32),
        buff: Some(BuffInfo {
            buff_id: Some(31260121),
            from_uid: Some(10),
            uid: Some(55),
            layer: Some(layer),
            ..Default::default()
        }),
        ..Default::default()
    };
    let attack_at = |remaining, before_reward, instance, passed| {
        let mut step = attack(31260171, -1, false);
        let bullet = step.act_effect[0].fight_step.as_mut().unwrap().act_effect[0]
            .buff
            .as_mut()
            .unwrap();
        bullet.uid = Some(instance);
        bullet.count = Some(remaining);
        step.act_effect
            .extend([wound(before_reward - 1), wound(before_reward)]);
        if passed {
            step.act_effect.push(ActEffect {
                fight_step: Some(FightStep {
                    act_type: Some(ActType::Skill as i32),
                    act_id: Some(31260161),
                    from_id: Some(10),
                    to_id: Some(-1),
                    act_effect: vec![wound(before_reward), wound(before_reward + 1)],
                    ..Default::default()
                }),
                ..Default::default()
            });
        }
        step
    };
    let mut round = FightRound {
        fight_step: vec![attack_at(2, 8, 21, true), attack_at(1, 11, 21, false)],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(10),
            ex_point: Some(5),
            current_hp: Some(100),
            ..Default::default()
        }],
        ..Default::default()
    };
    let rolls = |round: &FightRound| {
        observed_choices(&catalog, round, true, |_| empty_owner_state(None))
            .iter()
            .map(|choice| (choice.remaining_count, choice.reaction.roll))
            .collect::<Vec<_>>()
    };

    assert_eq!(rolls(&round), [(Some(2), 0), (Some(1), 999)]);
    assert!(observed_choices(&catalog, &round, false, |_| empty_owner_state(None)).is_empty());
    round.fight_step[1] = attack_at(1, 20, 21, false);
    assert_eq!(rolls(&round), [(Some(2), 0)]);
    round.fight_step[1] = attack_at(1, 11, 21, false);
    round.fight_step[1].act_effect.insert(1, wound(20));
    assert_eq!(rolls(&round), [(Some(2), 0)]);
    round.fight_step[1] = attack_at(1, 11, 22, false);
    assert!(rolls(&round).is_empty());
    round.fight_step[1] = attack_at(1, 11, 21, false);
    round.ex_point_info.clear();
    assert_eq!(rolls(&round), [(Some(2), 0)]);
}

#[test]
fn imports_missed_bullet_moxie_only_with_a_witness_and_room() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31260161], [31260151]);
    let attack_at = |skill, count, grant| {
        let mut step = attack(skill, -1, grant);
        let bullet = step.act_effect[0].fight_step.as_mut().unwrap().act_effect[0]
            .buff
            .as_mut()
            .unwrap();
        bullet.uid = Some(54);
        bullet.count = Some(count);
        step
    };
    let mut round = FightRound {
        is_finish: Some(false),
        fight_step: vec![
            attack_at(31260111, 5, false),
            attack_at(31260171, 4, true),
            attack_at(31260171, 1, false),
        ],
        next_round_begin_step: vec![FightStep::default()],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(10),
            ex_point: Some(3),
            current_hp: Some(100),
            ..Default::default()
        }],
        ..Default::default()
    };
    let rolls = |round: &FightRound, max, version_7| {
        observed_choices(&catalog, round, version_7, |_| empty_owner_state(Some(max)))
            .iter()
            .map(|choice| (choice.remaining_count, choice.reaction.roll))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        rolls(&round, 5, true),
        [(Some(4), 0), (Some(5), 999), (Some(1), 999)]
    );
    assert_eq!(rolls(&round, 3, true), [(Some(4), 0)]);
    assert!(rolls(&round, 5, false).is_empty());

    let other_reaction = attack(31260171, -1, true).act_effect.pop().unwrap();
    round.fight_step[2].act_effect.push(ActEffect {
        fight_step: Some(FightStep {
            act_effect: vec![other_reaction],
            ..Default::default()
        }),
        ..Default::default()
    });
    assert_eq!(rolls(&round, 5, true), [(Some(4), 0), (Some(5), 999)]);
    round.fight_step[2].act_effect.pop();

    round.fight_step[2].act_effect.push(ActEffect {
        effect_type: Some(EffectType::Expointchange as i32),
        target_id: Some(10),
        effect_num: Some(-1),
        ..Default::default()
    });
    assert_eq!(rolls(&round, 5, true), [(Some(4), 0)]);
    round.fight_step[1] = attack_at(31260171, 4, false);
    assert!(rolls(&round, 5, true).is_empty());
}

#[test]
fn imports_cross_target_terminal_and_zero_pass_bullet_moxie_misses() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31260161], [31260151]);
    let attack_target = |target, count, grant| {
        let mut step = attack(31260171, target, grant);
        let bullet = step.act_effect[0].fight_step.as_mut().unwrap().act_effect[0]
            .buff
            .as_mut()
            .unwrap();
        bullet.uid = Some(54);
        bullet.count = Some(count);
        step
    };
    let terminal_cross_target = FightRound {
        is_finish: Some(true),
        fight_step: vec![attack_target(-1, 5, false), attack_target(-2, 4, true)],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(10),
            ex_point: Some(2),
            current_hp: Some(100),
            ..Default::default()
        }],
        ..Default::default()
    };
    let cross_target_rolls = observed_choices(&catalog, &terminal_cross_target, true, |_| {
        empty_owner_state(Some(5))
    })
    .into_iter()
    .map(|choice| {
        (
            choice.charge.target_uid,
            choice.remaining_count,
            choice.reaction.roll,
        )
    })
    .collect::<Vec<_>>();
    assert_eq!(cross_target_rolls, [(-2, None, 0), (-1, Some(5), 999)]);

    let zero_pass = FightRound {
        is_finish: Some(true),
        fight_step: vec![attack_target(-1, 5, false), attack_target(-2, 4, false)],
        ex_point_info: vec![FightExPointInfo {
            uid: Some(10),
            ex_point: Some(1),
            current_hp: Some(100),
            ..Default::default()
        }],
        ..Default::default()
    };
    let zero_pass_rolls = |passives: &[i32], initial_buffs: &[i32]| {
        observed_choices(&catalog, &zero_pass, true, |_| OwnerMoxieState {
            moxie_max: Some(5),
            passives,
            initial_buffs: initial_buffs.to_vec(),
        })
        .into_iter()
        .map(|choice| {
            (
                choice.charge.target_uid,
                choice.remaining_count,
                choice.reaction.skill_id,
                choice.reaction.opcode,
                choice.reaction.roll,
            )
        })
        .collect::<Vec<_>>()
    };
    assert!(zero_pass_rolls(&[], &[]).is_empty());
    assert_eq!(
        zero_pass_rolls(&[31260161], &[31260151, 31260201]),
        [
            (-2, Some(4), 31260161, 552210, 999),
            (-1, Some(5), 31260161, 552210, 999),
        ]
    );
    assert!(zero_pass_rolls(&[31260161], &[31260201, 999_999]).is_empty());
}
