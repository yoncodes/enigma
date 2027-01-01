use super::*;

#[test]
fn approaching_rain_grants_after_the_wearers_ultimate() {
    use crate::engine::skill::action::SkillModifiers;

    crate::test_support::init_config();
    let entity = |uid, team_type, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            defense: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    ex_point: Some(5),
                    ex_skill: Some(30520134),
                    passive_skill: vec![432911],
                    ..entity(10, 1, 1)
                },
                FightEntityInfo {
                    ex_point: Some(5),
                    ex_skill: Some(307901353),
                    ..entity(11, 1, 2)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [432911, 30520134, 307901353], []);
    for (source_uid, skill_id, target_uid, expected) in [
        (
            10,
            30520134,
            10,
            &[(10, 10, 5042), (10, 10, 711004), (10, 10, 432911)][..],
        ),
        (11, 307901353, -1, &[][..]),
    ] {
        let mut managers = BattleManagers::seeded(&fight);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid,
            skill_id,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(target_uid);
        let grants = run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            SkillModifiers::default(),
        )
        .unwrap()
        .events
        .into_iter()
        .filter_map(|event| match event {
            BattleEvent::BuffAdded(change)
                if matches!(change.buff_id, 5042 | 711004 | 432911 | 432921) =>
            {
                Some((change.source_uid, change.target_uid, change.buff_id))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
        assert_eq!(grants, expected, "skill {skill_id}");
    }
}

#[test]
fn ultimate_attributes_reach_preselection_and_settlement() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (skill_id, damage) in [(30620111, 1_000), (30620137, 2_008)] {
        let mut source = entity(10);
        source.buffs.push(BuffInfo {
            uid: Some(20),
            buff_id: Some(30620121),
            layer: Some(2),
            from_uid: Some(10),
            ..Default::default()
        });
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![source],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_ex(
            10,
            &HeroExAttribute {
                cri: Some(900),
                cri_dmg: Some(1_500),
                ..Default::default()
            },
        );
        let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
        catalog.insert_alias(skill_id, skill_id);
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(skill_id, 1_000);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into();
        invocation.phase = Some(crate::engine::skill::action::SkillPhase::Damage);
        invocation.target = SkillTarget::Explicit(-1);
        let seed = (0..1000)
            .find(|seed| !RoundDeterminism::with_seed(*seed).roll_crit(skill_id, 10, -1, 900))
            .unwrap();
        run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::with_seed(seed),
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();
        assert_eq!(managers.hp.current(-1), 100_000 - damage);
        assert_eq!(managers.buff.buff_id_amount(10, 30620121), 2);
        assert_eq!(managers.origin_attribute(10, AttrId::CriticalRate), 900);
        assert_eq!(managers.origin_attribute(10, AttrId::CriticalDmg), 1_500);
    }
}

#[test]
fn primary_ultimate_uses_preparatory_credit_and_excludes_its_own_payment_credit() {
    crate::test_support::init_config();
    let ultimate = 31570114;
    let spend_passive = 434425;
    let unrelated_passive = 999001;
    let unrelated_buff = 434924;
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                ex_point: Some(5),
                ex_skill: Some(ultimate),
                passive_skill: vec![spend_passive, unrelated_passive],
                ..entity(10, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let db = config::configs::get();
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(1_000),
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    let mut catalog = SkillEffectCatalog::from_roots(db, [ultimate, spend_passive], []);
    catalog.insert(ParsedSkillEffect {
        skill_id: ultimate,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(ultimate, 1_000);
    let mut observer = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![unrelated_buff]),
        TargetRequest::self_only(),
    );
    observer.conditions = crate::engine::skill::condition::parse::parse_conditions(db, "52008");
    observer.compiled_route = ConditionRoute::compile(&observer.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: unrelated_passive,
        slots: vec![observer],
    });
    let request = SkillRequest {
        source_uid: 10,
        skill_id: ultimate,
    };
    let invocation = SkillInvocation {
        mode: SkillExecutionMode::Active,
        target: SkillTarget::Explicit(-1),
        ..request.into()
    };
    let spend = |delta| {
        ExPointCommand::Spend(ExPointChange {
            origin: CARD_PLAY_ORIGIN,
            source_uid: 10,
            target_uid: 10,
            delta,
            config_effect: 0,
            effect_type: 0,
        })
    };
    let mut determinism = RoundDeterminism::default();
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        [RuleOp::DebitUltimate {
            action: request,
            cost: spend(-2),
        }],
        Some(spend(-3)),
        invocation.clone(),
    )
    .unwrap();
    let before_hit = result
        .events
        .iter()
        .take_while(|event| !matches!(event, BattleEvent::Hit(hit) if hit.skill_id == ultimate));
    let mut credits = Vec::new();
    let mut unrelated = Vec::new();
    for event in before_hit {
        if let BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change) = event {
            if change.buff_id == spend_passive {
                credits.push(change.after_amount);
            } else if change.buff_id == unrelated_buff {
                unrelated.push(change.after_amount);
            }
        }
    }
    assert_eq!(credits, [2, 5]);
    assert_eq!(unrelated, [1, 2]);
    assert_eq!(managers.ex_point.get(10), 0);
    assert_eq!(managers.hp.current(-1), 100_000 - 1_554);

    run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 100_000 - 1_554 - 1_614);
}

#[test]
fn ultimate_attack_attribute_scales_ultimate_and_consumes_effect_count() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut source = entity(10, 1);
    source.ex_skill = Some(30730331);
    source.buffs.push(BuffInfo {
        uid: Some(20),
        buff_id: Some(30730211),
        layer: Some(4),
        count: Some(1),
        from_uid: Some(10),
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(800),
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    for skill_id in [30730111, 30730331] {
        catalog.insert_alias(skill_id, skill_id);
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(skill_id, 1_000);
    }
    let seed = (0..1_000)
        .find(|seed| !RoundDeterminism::with_seed(*seed).roll_hidden_crit(30730111, 10, -1, 800))
        .unwrap();

    let mut incantation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30730111,
    }
    .into();
    incantation.mode = SkillExecutionMode::Active;
    incantation.target = SkillTarget::Explicit(-1);
    run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::with_seed(seed),
        TargetContext::default(),
        [RuleOp::Skill(incantation)],
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 100_000 - 1_000);
    assert_eq!(managers.buff.buff_id_amount(10, 30730211), 4);
    assert_eq!(managers.origin_attribute(10, AttrId::Attack), 1_000);

    let mut ultimate: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30730331,
    }
    .into();
    ultimate.mode = SkillExecutionMode::Active;
    ultimate.target = SkillTarget::Explicit(-1);
    run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::with_seed(seed),
        TargetContext::default(),
        [RuleOp::Skill(ultimate)],
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 100_000 - 1_000 - 1_680);
    assert_eq!(managers.buff.buff_id_amount(10, 30730211), 0);
    assert_eq!(managers.origin_attribute(10, AttrId::Attack), 1_000);
}

#[test]
fn ultimate_attributes_support_configured_attack_damage_and_penetration_only_during_rituals() {
    use crate::engine::skill::buff_act::ultimate_attribute;
    crate::test_support::init_config();
    for (buff_id, attr, value) in [
        (723301, AttrId::Penetration, 300),
        (6255578, AttrId::DmgBonus, 300),
        (12841051, AttrId::FinalDmgBonus, 100),
        (30730211, AttrId::Attack, 30),
        (31180131, AttrId::DmgBonus, 500),
        (31180133, AttrId::DmgBonus, 650),
    ] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10000),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(buff_id),
                        from_uid: Some(10),
                        duration: Some(1),
                        layer: Some(1),
                        count: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        assert!(
            ultimate_attribute::supports(&[attr.id(), value]),
            "buff {buff_id}"
        );
        assert!(
            ultimate_attribute::attributes(&managers, 10, true).contains(&(attr, value)),
            "buff {buff_id}"
        );
        assert!(ultimate_attribute::attributes(&managers, 10, false).is_empty());
        assert!(ultimate_attribute::attributes(&managers, 11, true).is_empty());
    }
}
