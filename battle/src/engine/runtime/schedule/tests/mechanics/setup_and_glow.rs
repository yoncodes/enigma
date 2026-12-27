use super::*;

#[test]
fn card_energy_allocation_commits_cards_then_spends_only_allocated_gauge() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(2240000),
                    from_uid: Some(10),
                    ..Default::default()
                }],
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
            hand: (0..3)
                .map(|index| CardInfo {
                    uid: Some(10),
                    skill_id: Some(200 + index),
                    card_effect: Some(1),
                    energy: Some(0),
                    ..Default::default()
                })
                .collect(),
            draw_pile: Vec::new(),
            deck_num: 30,
        }))
        .unwrap();
    let features = managers.buff.active_features(&managers.hp);
    let enabled = enable_rule_ops(
        crate::catalog::impromptu_definition(crate::test_support::game_data()),
        &managers.gauge,
        &features,
        99998,
    )
    .pop()
    .unwrap();
    let RuleOp::Command(BattleCommand::Emitter(command)) = enabled.emitter else {
        unreachable!()
    };
    managers.execute_emitter(command);
    for op in [enabled.team_energy, enabled.inspiration] {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            unreachable!()
        };
        managers.execute_gauge(command).unwrap();
    }
    let tag = features
        .iter()
        .find(|feature| buff_act::is_kind(feature, buff_act::registry::BuffActKind::EmitterTag))
        .unwrap();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            buff_act::feature_command_origin(tag).unwrap(),
            team_energy_key(1),
            crate::engine::manager::gauge::GaugeOperation::ChangeValue { delta: 3 },
        ))
        .unwrap();

    let result = run_card_energy_allocation(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        1,
    )
    .unwrap();

    assert!(matches!(
        result.outcomes.as_slice(),
        [RuleOutcome::Gauge(gauge), RuleOutcome::Card(cards)]
            if cards.kind
                == crate::engine::manager::card::CardChangeKind::EnergyAllocated
                && gauge.applied_delta == -3
    ));
    assert_eq!(managers.card.hand()[2].energy, Some(3));
    assert_eq!(managers.gauge.get(team_energy_key(1)).unwrap().current, 0);
}

#[test]
fn compiled_team_tag_setup_enables_impromptu_and_single_owner_bloodtithe_reactions() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3120),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(20_000),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(2_240_000),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(6_270_501),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    crate::engine::runtime::drain::run_setup_stage(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        crate::engine::skill::rule::SetupStage::BattleStart,
        0,
    )
    .unwrap();

    assert!(managers.gauge.get(team_energy_key(1)).is_some());
    assert!(managers.gauge.get(inspiration_key(99_998)).is_some());
    let blood_key = crate::engine::mechanic::bloodtithe::rule::key(1);
    assert!(managers.gauge.get(blood_key).is_some());

    crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Hp(
            crate::engine::manager::hp::HpCommand::Lose(crate::engine::manager::hp::HpLoss {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(30006, "LostLife"),
                },
                source_uid: 10,
                target_uid: 10,
                amount: 9_070,
                config_effect: 30006,
                hurt: None,
            }),
        ))],
    )
    .unwrap();

    assert!(managers.gauge.get(blood_key).unwrap().current > 0);
}

#[test]
fn enter_fight_add_buff_materializes_configured_shields() {
    init_config();
    let entity = |uid, model_id, passive_skill| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        current_hp: Some(10_000),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3127, vec![31270148]),
                entity(11, 3139, Vec::new()),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    crate::engine::runtime::drain::run_setup_stage(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::EnterFight,
        0,
    )
    .unwrap();

    assert_eq!(managers.hp.shield(10), 1_800);
    assert_eq!(managers.hp.shield(11), 1_800);
    assert!(managers.buff.has_buff_id(10, 31270502));
    assert!(managers.buff.has_buff_id(11, 31270502));
}

#[test]
fn lorentz_passive_uses_team_tags_for_moxie_and_snapshots_lingering_glow_bonuses() {
    init_config();
    let entity = |uid, model_id, passive_skill| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        current_hp: Some(10_000),
        ex_point: Some(0),
        ex_skill: Some(if model_id == 3139 { 31390131 } else { 31340131 }),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3139, vec![31390173]),
                entity(11, 3134, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(1000),
                team_type: Some(2),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext::default();

    for stage in [SetupStage::BattleStart, SetupStage::EnterFight] {
        crate::engine::runtime::drain::run_setup_stage(
            &mut managers,
            &pool,
            catalog,
            &mut determinism,
            context,
            stage,
            0,
        )
        .unwrap();
    }
    assert_eq!(managers.ex_point.get(10), 2);
    managers.buff.add(&managers.hp, 10, -1, 4150001, 200);
    assert_eq!(managers.buff.buff_id_amount(-1, 4150001), 35);

    let gauge_origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestLingeringGlow"),
    };
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            gauge_origin,
            crate::engine::mechanic::lingering_glow::key(1),
            crate::engine::manager::gauge::GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            gauge_origin,
            crate::engine::mechanic::lingering_glow::key(1),
            crate::engine::manager::gauge::GaugeOperation::AccumulateRawValue {
                amount: 38_600,
                stream: 1,
            },
        ))
        .unwrap();

    for &(stage, priority) in &[
        (SetupStage::RoundStartCondition, 100),
        (SetupStage::RoundStartCondition, 101),
        (SetupStage::RoundStartCondition, 102),
        (SetupStage::RoundStart, 1),
    ] {
        crate::engine::runtime::drain::run_setup_stage(
            &mut managers,
            &pool,
            catalog,
            &mut determinism,
            context,
            stage,
            priority,
        )
        .unwrap();
    }

    let assert_snapshots = |managers: &BattleManagers, damage_bonus, incantation_might| {
        for uid in [10, 11] {
            for (buff_id, expected) in [(313901734, damage_bonus), (313901744, incantation_might)] {
                let buff = managers
                    .buff
                    .active_for(uid)
                    .find(|buff| buff.buff_id == Some(buff_id))
                    .unwrap();
                assert_eq!(buff.act_info[0].act_id, Some(1053));
                assert_eq!(buff.act_info[0].param, vec![expected]);
            }
        }
    };
    assert_snapshots(&managers, 42, 23);
    for uid in [10, 11] {
        assert!(managers.buff.has_buff_id(uid, 31390190));
        assert!(managers.buff.has_buff_id(uid, 31390152));
    }

    run_attacker_round_end(&mut managers, &pool, catalog, &mut determinism, context).unwrap();

    assert_eq!(managers.ex_point.get(10), 5);
    assert_eq!(managers.ex_point.get(11), 1);

    managers
        .execute_gauge(crate::engine::manager::gauge::GaugeCommand::new(
            gauge_origin,
            crate::engine::mechanic::lingering_glow::key(1),
            crate::engine::manager::gauge::GaugeOperation::AccumulateRawValue {
                amount: 650_000,
                stream: 1,
            },
        ))
        .unwrap();
    crate::engine::runtime::drain::run_setup_stage(
        &mut managers,
        &pool,
        catalog,
        &mut determinism,
        context,
        SetupStage::RoundStart,
        1,
    )
    .unwrap();
    assert_snapshots(&managers, 660, 360);
}

#[test]
fn three_lingering_glow_allies_replace_the_five_burn_cap_bonus_with_twenty() {
    init_config();
    let entity = |uid, model_id, passive_skill| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        current_hp: Some(100),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3139, vec![31390173]),
                entity(11, 3134, Vec::new()),
                FightEntityInfo {
                    destiny_stone: Some(308101),
                    destiny_rank: Some(4),
                    ..entity(12, 3081, Vec::new())
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    for stage in [SetupStage::BattleStart, SetupStage::EnterFight] {
        crate::engine::runtime::drain::run_setup_stage(
            &mut managers,
            &pool,
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            stage,
            0,
        )
        .unwrap();
    }

    assert!(!managers.buff.has_buff_id(10, 31390161));
    assert!(managers.buff.has_buff_id(10, 31390163));
    managers.buff.add(&managers.hp, 10, -1, 4150001, 100);
    assert_eq!(managers.buff.buff_id_amount(-1, 4150001), 50);
}
