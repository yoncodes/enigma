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

#[test]
fn bullet_chance_imports_only_unique_witnessed_reactions() {
    crate::init_test_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31260161], []);
    let mut round = FightRound {
        fight_step: vec![
            attack(31260171, -1, true),
            attack(31260171, -2, true),
            attack(31260171, -3, false),
        ],
        ..Default::default()
    };
    let charge_keys = |round: &FightRound| {
        choices(&catalog, round, true)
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
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31260161], []);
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
        choices(&catalog, round, true)
            .iter()
            .map(|choice| (choice.remaining_count, choice.reaction.roll))
            .collect::<Vec<_>>()
    };

    assert_eq!(rolls(&round), [(Some(2), 0), (Some(1), 999)]);
    assert!(choices(&catalog, &round, false).is_empty());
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
