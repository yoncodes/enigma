use super::*;

#[test]
fn glass_cannon_triggers_on_second_valid_action_skipping_invalidated_card_and_resets_next_round() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    passive_skill: vec![70022],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    passive_skill: vec![70022],
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(4031),
                        from_uid: Some(-1),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(12),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    passive_skill: vec![70022],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(50000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(12),
                    skill_id: Some(308801211),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31260121, 308801211, 70022],
        [4031, 70022, 700221],
    );

    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(11),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    assert!(!managers.buff.has_active_buff_id(10, 70022));
    assert!(!managers.buff.has_active_buff_id(10, 700221));
    assert!(!managers.buff.has_active_buff_id(11, 70022));
    assert!(!managers.buff.has_active_buff_id(11, 700221));
    assert!(managers.buff.has_active_buff_id(12, 70022));
    assert!(managers.buff.has_active_buff_id(12, 700221));

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let second_action = steps
        .iter()
        .find(|step| step.act_id == Some(308801211))
        .expect("second valid action must execute");
    let markers: Vec<(Option<i32>, Option<i32>)> = second_action
        .act_effect
        .iter()
        .filter_map(|effect| {
            if let Some(child) = effect.fight_step.as_ref() {
                let buff_id = child
                    .act_effect
                    .iter()
                    .find_map(|inner| inner.buff.as_ref().and_then(|buff| buff.buff_id));
                Some((child.act_id, buff_id))
            } else {
                effect
                    .buff
                    .as_ref()
                    .and_then(|buff| buff.buff_id)
                    .map(|buff_id| (None, Some(buff_id)))
            }
        })
        .collect();
    let source_opening_pos = markers
        .iter()
        .position(|&entry| entry == (Some(70022), Some(70022)))
        .expect("35201#2 must grant 70022 in SourceOpening");
    let fresh_blood_pos = markers
        .iter()
        .position(|&entry| entry == (None, Some(308801211)))
        .expect("308801211 must grant Fresh Blood in AfterDamage");
    let after_damage_pos = markers
        .iter()
        .position(|&entry| entry == (Some(70022), Some(700221)))
        .expect("35208#2 must grant 700221 in AfterDamage");
    let after_hit_pos = markers
        .iter()
        .position(|&entry| entry == (None, Some(30880150)))
        .expect("308801211 must grant DMG Bonus Up in AfterHit");
    assert!(source_opening_pos < fresh_blood_pos);
    assert!(fresh_blood_pos < after_damage_pos);
    assert!(after_damage_pos < after_hit_pos);

    managers.begin_action_round();
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(12),
                    skill_id: Some(308801211),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(10),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert!(managers.buff.has_active_buff_id(10, 70022));
    assert!(managers.buff.has_active_buff_id(10, 700221));
}

#[test]
fn device_cards_do_not_increment_action_order_for_glass_cannon() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3144),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    passive_skill: vec![70022],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3149),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    passive_skill: vec![70022],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(50000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31447001),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31446012),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31447001, 31446012, 70022],
        [70022, 700221],
    );

    run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    assert!(!managers.buff.has_active_buff_id(10, 70022));
    assert!(!managers.buff.has_active_buff_id(10, 700221));
    assert!(!managers.buff.has_active_buff_id(11, 70022));
    assert!(!managers.buff.has_active_buff_id(11, 700221));
}

#[test]
fn act_order_range_fires_on_fifth_and_sixth_actions_and_ignores_earlier_casts() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    passive_skill: vec![434511],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(50000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31260121, 434511], [434511]);

    run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        (0..4).map(|_| RoundCommand::PlayCard {
            card_index: 0,
            target_uid: Some(-1),
            chosen_skill_id: None,
            recorded_skill: None,
        }),
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(managers.buff.buff_id_amount(10, 434511), 0);
    assert_eq!(managers.buff.buff_id_amount(11, 434511), 0);

    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(managers.buff.buff_id_amount(10, 434511), 2);
    assert_eq!(managers.buff.buff_id_amount(11, 434511), 2);

    // 7th action hits the upper bound of 718212#5#3 (orders 5, 6, 7); 8th action must not stack further.
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(11),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(31260121),
                    ..Default::default()
                },
            ],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
            RoundCommand::PlayCard {
                card_index: 0,
                target_uid: Some(-1),
                chosen_skill_id: None,
                recorded_skill: None,
            },
        ],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    assert_eq!(managers.buff.buff_id_amount(10, 434511), 3);
    assert_eq!(managers.buff.buff_id_amount(11, 434511), 3);
}

#[test]
fn targetless_attack_bailout_does_not_increment_action_order() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10000),
                passive_skill: vec![70022],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [31260111, 308801211, 70022],
        [70022, 700221],
    );
    let mut determinism = RoundDeterminism::default();

    let mut targetless_attack = crate::engine::skill::action::SkillInvocation::from(
        crate::engine::skill::action::SkillRequest {
            source_uid: 10,
            skill_id: 31260111,
        },
    );
    targetless_attack.card_index = 1;
    targetless_attack.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    run_active_action(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        ActiveActionRequest {
            skill: targetless_attack,
            grants_ex_point: false,
            grant_after_action: false,
            composition_rewards: Vec::new(),
            assist_payment: None,
            prelude: Vec::new(),
        },
    )
    .unwrap();

    let mut first_valid = crate::engine::skill::action::SkillInvocation::from(
        crate::engine::skill::action::SkillRequest {
            source_uid: 10,
            skill_id: 308801211,
        },
    );
    first_valid.card_index = 2;
    first_valid.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    first_valid.target = crate::engine::skill::action::SkillTarget::Explicit(10);
    run_active_action(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        ActiveActionRequest {
            skill: first_valid,
            grants_ex_point: false,
            grant_after_action: false,
            composition_rewards: Vec::new(),
            assist_payment: None,
            prelude: Vec::new(),
        },
    )
    .unwrap();
    assert!(!managers.buff.has_active_buff_id(10, 70022));
    assert!(!managers.buff.has_active_buff_id(10, 700221));

    let mut second_valid = crate::engine::skill::action::SkillInvocation::from(
        crate::engine::skill::action::SkillRequest {
            source_uid: 10,
            skill_id: 308801211,
        },
    );
    second_valid.card_index = 3;
    second_valid.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    second_valid.target = crate::engine::skill::action::SkillTarget::Explicit(10);
    run_active_action(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        ActiveActionRequest {
            skill: second_valid,
            grants_ex_point: false,
            grant_after_action: false,
            composition_rewards: Vec::new(),
            assist_payment: None,
            prelude: Vec::new(),
        },
    )
    .unwrap();
    assert!(managers.buff.has_active_buff_id(10, 70022));
    assert!(managers.buff.has_active_buff_id(10, 700221));
}
