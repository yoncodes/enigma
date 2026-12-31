use super::*;

#[test]
fn buff_spread_copies_the_primary_targets_scaled_layers_to_other_enemies() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                team_type: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100),
                    team_type: Some(2),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31340022),
                        layer: Some(20),
                        duration: Some(0),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    team_type: Some(2),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-3),
                    current_hp: Some(100),
                    team_type: Some(2),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60248, "BuffSpread"),
        vec![31340022, 500],
        Vec::new(),
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31345111,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let grants = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => Some(grant),
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(
        grants
            .iter()
            .map(|grant| (grant.target_uid, grant.amount))
            .collect::<Vec<_>>(),
        vec![(-2, Some(10)), (-3, Some(10))]
    );
}

#[test]
fn buff_sort_by_hp_redistributes_layers_and_reassigns_the_inflicter() {
    crate::test_support::init_config();
    let enemy = |uid, position, hp, buff_uid, layer| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        team_type: Some(2),
        buffs: vec![BuffInfo {
            uid: Some(buff_uid),
            buff_id: Some(31340022),
            layer: Some(layer),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                team_type: Some(1),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                enemy(-1, 1, 300, 20, 5),
                enemy(-2, 2, 100, 21, 30),
                enemy(-3, 3, 200, 22, 25),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60241, "BuffSortByHp"),
        vec![31340022],
        Vec::new(),
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 31345131,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
                BuffRemove {
                    target_uid: -1,
                    selector: BuffRemoveSelector::Uid(20),
                    ..
                }
            ))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
                BuffRemove {
                    target_uid: -2,
                    selector: BuffRemoveSelector::Uid(21),
                    ..
                }
            ))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
                BuffRemove {
                    target_uid: -3,
                    selector: BuffRemoveSelector::Uid(22),
                    ..
                }
            ))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: -1,
                buff_id: 31340022,
                amount: Some(30),
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: -3,
                buff_id: 31340022,
                amount: Some(20),
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: -2,
                buff_id: 31340022,
                amount: Some(10),
                ..
            })))
        ]
    ));
}

#[test]
fn buff_sort_by_hp_assigns_at_least_one_stack_to_each_living_enemy() {
    crate::test_support::init_config();
    let enemy = |uid, position, hp, buff: Option<(i64, i32)>| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        buffs: buff
            .map(|(buff_uid, layer)| BuffInfo {
                uid: Some(buff_uid),
                buff_id: Some(31340001),
                layer: Some(layer),
                ..Default::default()
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                enemy(-1, 1, 289_033, None),
                enemy(-2, 2, 225_091, Some((21, 5))),
                enemy(-3, 3, 99_954_137, Some((22, 6))),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60241, "BuffSortByHp"),
        vec![31340001],
        Vec::new(),
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -3,
            active_skill_id: 313401314,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
                BuffRemove {
                    target_uid: -2,
                    selector: BuffRemoveSelector::Uid(21),
                    ..
                }
            ))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
                BuffRemove {
                    target_uid: -3,
                    selector: BuffRemoveSelector::Uid(22),
                    ..
                }
            ))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: -3,
                buff_id: 31340001,
                amount: Some(10),
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: -1,
                buff_id: 31340001,
                amount: Some(1),
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: -2,
                buff_id: 31340001,
                amount: Some(1),
                ..
            })))
        ]
    ));
}

#[test]
fn buff_sort_by_hp_redistributes_capped_excess_across_remaining_enemies() {
    crate::test_support::init_config();
    let enemy = |uid, position, hp, buff_uid, layer| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        buffs: vec![BuffInfo {
            uid: Some(buff_uid),
            buff_id: Some(31340001),
            layer: Some(layer),
            ..Default::default()
        }],
        ..Default::default()
    };
    let run = |defenders: Vec<FightEntityInfo>| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: defenders,
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let behavior = ParsedBehavior::from_spec(
            crate::engine::skill::behavior::classify::BehaviorSpec::new(60241, "BuffSortByHp"),
            vec![31340001],
            Vec::new(),
        );
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = crate::engine::skill::target::TargetContext::default();
        super::super::super::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -3,
                active_skill_id: 313401314,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap()
        .into_iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => {
                Some((grant.target_uid, grant.amount))
            }
            _ => None,
        })
        .collect::<Vec<_>>()
    };

    // FocusedFlashback/Battle2 R3: total=51 across Wild Scylla + Skylla#-2 + Skylla#-1 -> (30, 13, 8).
    assert_eq!(
        run(vec![
            enemy(-1, 1, 627_870, 20, 17),
            enemy(-2, 2, 1_113_519, 21, 17),
            enemy(-3, 3, 15_741_151, 22, 17),
        ]),
        vec![(-3, Some(30)), (-2, Some(13)), (-1, Some(8))]
    );

    // FocusedFlashback/Battle2 R5: total=41 -> (30, 7, 4).
    assert_eq!(
        run(vec![
            enemy(-5, 1, 564_807, 30, 15),
            enemy(-6, 2, 1_397_116, 31, 2),
            enemy(-3, 3, 14_081_526, 32, 24),
        ]),
        vec![(-3, Some(30)), (-6, Some(7)), (-5, Some(4))]
    );
}

#[test]
fn add_buff_by_hero_id_grants_listed_heroes_the_first_buff_and_others_the_second() {
    crate::test_support::init_config();
    let ally = |uid, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![ally(11, 3124), ally(12, 3109)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(100006, "AddBuffByHeroId"),
        vec![3122, 3124, 2295033, 2295043],
        vec![
            "3122,3124".to_owned(),
            "2295033".to_owned(),
            "2295043".to_owned(),
        ],
    );
    let granted = |target_uid| {
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = crate::engine::skill::target::TargetContext::default();
        let ops = super::super::super::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid,
                active_skill_id: 312301533,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();
        match ops.as_slice() {
            [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))]
                if grant.target_uid == target_uid =>
            {
                grant.buff_id
            }
            _ => panic!("expected one grant: {ops:?}"),
        }
    };

    // Master Assassin: "70% of effect for [Assassination] characters and 50% for others".
    assert_eq!(granted(11), 2295033);
    assert_eq!(granted(12), 2295043);
}

#[test]
fn add_target_buff_by_poison_ranks_the_authored_number_by_poison_group_amount() {
    crate::test_support::init_config();
    let enemy = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-1, 1)],
            sp_entitys: vec![enemy(-8, 5)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
    };
    for (target_uid, buff_id, amount) in [
        (-1, 31040005, None),
        (-1, 31040005, None),
        (-8, 31040001, Some(4)),
    ] {
        managers
            .execute_buff(BuffCommand::GrantChild(BuffGrantChild {
                origin,
                source_uid: 10,
                target_uid,
                buff_id,
                amount,
                params: None,
                act_info: None,
            }))
            .unwrap();
    }
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60112, "AddTargetBuffByPoison"),
        vec![2, 2, 31040005, 2],
        Vec::new(),
    );
    assert!(supports_add_target_buff_by_poison(&behavior));
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    let granted = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(grant))) => {
                Some((grant.target_uid, grant.buff_id))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        granted,
        [
            (-8, 31040005),
            (-8, 31040005),
            (-1, 31040005),
            (-1, 31040005)
        ]
    );
    assert_eq!(ops.len(), 6);
}

#[test]
fn consume_layer_and_team_grant_uses_the_consumed_amount() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 31270101,
            amount: Some(5),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(
            60260,
            "ConsumeBuffLayerAndOtherAddBuff",
        ),
        vec![103, 31270101, 3, 31270308],
        Vec::new(),
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31270135,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                target_uid: 10,
                amount: 3,
                depleted: DepletedBuff::RemoveWithZeroLayer,
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                target_uid: 10,
                buff_id: 31270308,
                amount: Some(3),
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                target_uid: 11,
                buff_id: 31270308,
                amount: Some(3),
                ..
            })))
        ]
    ));
}

#[test]
fn consume_buff_add_buff_limit_caps_chunks_and_scales_grant() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    managers
        .buff
        .execute(
            &managers.hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31340002,
                amount: Some(19),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(
            60336,
            "ConsumeBuffAddBuffLimit",
        ),
        vec![31340002, 3, 313401692, 1, 2],
        Vec::new(),
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 313401684,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                target_uid: 10,
                amount: 6,
                depleted: DepletedBuff::RemoveWithZeroLayer,
                ..
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                source_uid: 10,
                target_uid: 10,
                buff_id: 313401692,
                amount: Some(2),
                ..
            })))
        ]
    ));
}

#[test]
fn add_buff_by_buff_layer_chance_grants_when_layer_probability_triggers() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(
            60335,
            "AddBuffByBuffLayerChance",
        ),
        vec![311101614, 100, 31110201, 1],
        Vec::new(),
    );
    assert!(super::super::supports_add_buff_by_buff_layer_chance(
        &behavior
    ));
    let refs = <super::super::Handler as crate::engine::skill::behavior::registry::BehaviorHandler>::references(&behavior);
    assert_eq!(refs.buffs, vec![311101614, 31110201]);
    let invalid = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(
            60335,
            "AddBuffByBuffLayerChance",
        ),
        vec![311101614, 0, 31110201, 1],
        Vec::new(),
    );
    assert!(!super::super::supports_add_buff_by_buff_layer_chance(
        &invalid
    ));

    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let run = |managers: &BattleManagers, determinism: &mut RoundDeterminism| {
        let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
        let mut target = crate::engine::skill::target::TargetContext::default();
        super::super::super::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 31110201,
                transfer_count: 1,
                event: None,
                managers,
                pool: &pool,
                determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap()
    };

    let mut determinism = RoundDeterminism::default();

    // 0 stacks: never grants.
    assert!(run(&managers, &mut determinism).is_empty());

    // 5 stacks * 100 permille = 500: probabilistic branch exercises both hit and miss.
    managers
        .buff
        .execute(
            &managers.hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 311101614,
                amount: Some(5),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();
    let mut saw_hit = false;
    let mut saw_miss = false;
    for _ in 0..64 {
        let ops = run(&managers, &mut determinism);
        if ops.is_empty() {
            saw_miss = true;
        } else {
            assert!(matches!(
                ops.as_slice(),
                [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
                    BuffGrant {
                        source_uid: 10,
                        target_uid: 10,
                        buff_id: 31110201,
                        amount: Some(1),
                        ..
                    }
                )))]
            ));
            saw_hit = true;
        }
        if saw_hit && saw_miss {
            break;
        }
    }
    assert!(saw_hit, "50% roll should hit within 64 draws");
    assert!(saw_miss, "50% roll should miss within 64 draws");

    // Add 7 more stacks (total 12 * 100 = 1200 >= 1000): guaranteed grant without consuming source stacks.
    managers
        .buff
        .execute(
            &managers.hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 311101614,
                amount: Some(7),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();
    assert_eq!(managers.buff.buff_id_or_type_amount(10, 311101614), 12);
    for _ in 0..8 {
        let ops = run(&managers, &mut determinism);
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
                BuffGrant {
                    source_uid: 10,
                    target_uid: 10,
                    buff_id: 31110201,
                    amount: Some(1),
                    ..
                }
            )))]
        ));
    }
}
