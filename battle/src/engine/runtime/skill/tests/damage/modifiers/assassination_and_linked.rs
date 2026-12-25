use super::*;
use crate::engine::skill::condition::extra::ExtraSkillKind;

fn assassination_damage_pair(
    inherent_assassination: bool,
    source_bonus: bool,
    target_trigger: bool,
    deployed_shell: bool,
) -> [(i32, bool); 2] {
    crate::test_support::init_config();
    let mut source_buffs = vec![BuffInfo {
        uid: Some(1),
        buff_id: Some(31260151),
        from_uid: Some(10),
        count: Some(1),
        ..Default::default()
    }];
    if source_bonus {
        source_buffs.push(BuffInfo {
            uid: Some(2),
            buff_id: Some(312451460),
            from_uid: Some(10),
            ..Default::default()
        });
    }
    let mut target_buffs = target_trigger
        .then_some(BuffInfo {
            uid: Some(3),
            buff_id: Some(31240121),
            from_uid: Some(10),
            layer: Some(1),
            ..Default::default()
        })
        .into_iter()
        .collect::<Vec<_>>();
    if deployed_shell {
        target_buffs.push(BuffInfo {
            uid: Some(4),
            buff_id: Some(31090112),
            from_uid: Some(11),
            layer: Some(2),
            ..Default::default()
        });
    }
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        technic: Some(450),
                        ..Default::default()
                    }),
                    buffs: source_buffs,
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    technic: Some(120),
                    ..Default::default()
                }),
                buffs: target_buffs,
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    const SKILL_ID: i32 = 999_999_006;
    catalog.insert_damage_rate(SKILL_ID, 1_000);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: SKILL_ID,
    }
    .into();
    if deployed_shell {
        invocation.mode = SkillExecutionMode::Active;
        invocation.card_index = 0;
    }
    let mut execution = SkillExecution::new(TargetContext {
        active_skill_assassinate: inherent_assassination,
        extra_skill_kind: if deployed_shell {
            ExtraSkillKind::Riposte.id()
        } else {
            0
        },
        ..Default::default()
    });
    execution.configured_targets = Some(vec![-1]);
    for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
        execution.activate_additional_damage(activation.additional);
    }

    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        SKILL_ID,
        &mut RoundDeterminism::default(),
        &mut execution,
    )
    .unwrap();
    let [HpCommand::Damage(main)] = damage.damage.as_slice() else {
        panic!("expected one main damage command")
    };
    assert_eq!(damage.additional_damage.len(), 1);
    let batch = damage.additional_damage.into_iter().next().unwrap();
    assert_eq!(batch.hits.len(), 1);
    let hit = batch
        .hits
        .into_iter()
        .next()
        .unwrap()
        .resolve(&pool, &managers)
        .unwrap();
    let [HpCommand::Damage(linked)] = hit.commands.as_slice() else {
        panic!("expected one linked damage command")
    };
    [
        (main.amount, main.assassinate),
        (linked.amount, linked.assassinate),
    ]
}

fn hedone_fix_attr_damage(skill_id: i32, target_buff: Option<i32>) -> (i32, i32) {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3145),
                    ex_skill_level: Some(2),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(31050144),
                        from_uid: Some(20),
                        count: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                buffs: target_buff
                    .map(|buff_id| BuffInfo {
                        uid: Some(2),
                        buff_id: Some(buff_id),
                        from_uid: Some(10),
                        ..Default::default()
                    })
                    .into_iter()
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    catalog.insert_damage_rate(skill_id, 5_000);
    let invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id,
    }
    .into();
    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1]);
    for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
        execution.activate_additional_damage(activation.additional);
    }
    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        skill_id,
        &mut RoundDeterminism::default(),
        &mut execution,
    )
    .unwrap();
    let [HpCommand::Damage(main)] = damage.damage.as_slice() else {
        panic!("expected one main damage command")
    };
    assert_eq!(damage.additional_damage.len(), 1);
    let batch = damage.additional_damage.into_iter().next().unwrap();
    assert_eq!(batch.hits.len(), 1);
    let hit = batch
        .hits
        .into_iter()
        .next()
        .unwrap()
        .resolve(&pool, &managers)
        .unwrap();
    let [HpCommand::Damage(linked)] = hit.commands.as_slice() else {
        panic!("expected one linked damage command")
    };
    (main.amount, linked.amount)
}

#[test]
fn target_triggered_assassination_converts_main_and_linked_damage() {
    let baseline = assassination_damage_pair(false, false, false, false);
    let converted = assassination_damage_pair(false, false, true, false);

    assert_eq!([converted[0].1, converted[1].1], [true, true]);
    assert!(converted[0].0 > baseline[0].0);
    assert!(converted[1].0 > baseline[1].0);
}

#[test]
fn inherent_assassination_keeps_its_bonus_out_of_linked_damage() {
    let baseline = assassination_damage_pair(true, false, false, false);
    let source_bonus = assassination_damage_pair(true, true, false, false);

    assert_eq!([source_bonus[0].1, source_bonus[1].1], [true, false]);
    assert!(source_bonus[0].0 > baseline[0].0);
    assert_eq!(source_bonus[1].0, baseline[1].0);
}

#[test]
fn target_owned_riposte_damage_bonus_applies_to_main_and_linked_damage() {
    let baseline = assassination_damage_pair(true, false, false, false);
    let boosted = assassination_damage_pair(true, false, false, true);

    assert!(boosted[0].0 > baseline[0].0);
    assert!(boosted[1].0 > baseline[1].0);
    assert!(boosted[0].0 - baseline[0].0 > boosted[1].0 - baseline[1].0);
}

#[test]
fn linked_attack_inputs_keep_the_caster_bonus_source_owned() {
    let local = vec![
        (AttrId::DmgBonus, 200),
        (AttrId::CriticalRate, 1_000),
        (AttrId::CriticalDmg, 500),
        (AttrId::IncantationMight, 300),
        (AttrId::UltimateIncantationMightMultiplier, 1_000),
    ];
    let shared = vec![
        (AttrId::CriticalResistRate, 300),
        (AttrId::CriticalDmg, -700),
        (AttrId::Penetration, 100),
    ];

    assert_eq!(
        plan::LinkedDamagePlan::attack_inputs(&local, &shared, 80, 300, 10, 10, 10),
        (
            vec![
                (AttrId::DmgBonus, 200),
                (AttrId::CriticalRate, 1_000),
                (AttrId::CriticalDmg, 500),
                (AttrId::CriticalResistRate, 300),
                (AttrId::CriticalDmg, -700),
                (AttrId::Penetration, 100),
                (AttrId::Penetration, 300),
            ],
            80
        )
    );
    assert_eq!(
        plan::LinkedDamagePlan::attack_inputs(&local, &shared, 80, 300, 10, 10, 11),
        (
            vec![
                (AttrId::DmgBonus, 200),
                (AttrId::CriticalResistRate, 300),
                (AttrId::CriticalDmg, -700),
                (AttrId::Penetration, 100),
            ],
            0
        )
    );
}

#[test]
fn hedone_fix_attr_reaches_main_and_linked_conduit_damage() {
    const CONDUIT_SKILL: i32 = 31450113;
    const ORDINARY_SKILL: i32 = 999_999_013;
    let conduit = hedone_fix_attr_damage(CONDUIT_SKILL, None);
    let conduit_scar = hedone_fix_attr_damage(CONDUIT_SKILL, Some(31560122));
    let ordinary = hedone_fix_attr_damage(ORDINARY_SKILL, None);
    let ordinary_scar = hedone_fix_attr_damage(ORDINARY_SKILL, Some(31560122));

    assert_eq!(conduit, (5_000, 300));
    assert_eq!(conduit_scar, (5_400, 324));
    assert_eq!(ordinary, (5_000, 300));
    assert_eq!(ordinary_scar, ordinary);
}

#[test]
fn linked_damage_plan_resolves_committed_credited_source_state() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(31050144),
                        from_uid: Some(11),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(2),
                        buff_id: Some(434121),
                        from_uid: Some(11),
                        layer: Some(9),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        11,
        &HeroExAttribute {
            cri: Some(0),
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    let pool = TargetPool::from_fight(&fight);
    const SKILL_ID: i32 = 999_999_007;
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_damage_rate(SKILL_ID, 1_000);
    let invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: SKILL_ID,
    }
    .into();
    let mut execution = SkillExecution::new(TargetContext::default());
    execution.configured_targets = Some(vec![-1]);
    execution
        .modifiers
        .attack_attributes
        .push((AttrId::CriticalDmg, 500));
    execution
        .modifiers
        .attack_attributes
        .push((AttrId::CriticalRate, 1_000));
    for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
        execution.activate_additional_damage(activation.additional);
    }

    managers.buff.add_replacing_excluded_with_layer_specified(
        &managers.hp,
        11,
        11,
        434121,
        3,
        true,
    );
    assert_eq!(managers.buff.buff_id_amount(11, 434121), 12);

    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(SKILL_ID, 10, [false]);
    let damage = plan::damage_ops(
        &invocation,
        &managers,
        &pool,
        &catalog,
        SKILL_ID,
        &mut determinism,
        &mut execution,
    )
    .unwrap();
    assert_eq!(damage.additional_damage.len(), 1);
    let batch = damage.additional_damage.into_iter().next().unwrap();
    assert_eq!(batch.hits.len(), 1);
    let hit = batch
        .hits
        .into_iter()
        .next()
        .unwrap()
        .resolve(&pool, &managers)
        .unwrap();
    let [HpCommand::Damage(linked)] = hit.commands.as_slice() else {
        panic!("expected one linked damage command")
    };

    assert_eq!(linked.source_uid, 11);
    assert!(!linked.hurt.is_crit);
    assert_eq!(linked.amount, 300);
}
