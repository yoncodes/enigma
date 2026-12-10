use super::*;

#[test]
fn cosmic_energy_reads_the_completed_actions_judged_rank() {
    crate::test_support::init_config();
    let unit = |uid, model_id, team, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    const RANK_UP: i32 = 30950122;
    for (rank_up, grant_during_cast, expected) in
        [(None, false, 2), (Some(RANK_UP), false, 3), (None, true, 2)]
    {
        let actor = FightEntityInfo {
            skill_group1: vec![31090111],
            buffs: rank_up
                .map(|buff_id| BuffInfo {
                    uid: Some(30),
                    buff_id: Some(buff_id),
                    from_uid: Some(10),
                    duration: Some(3),
                    ..Default::default()
                })
                .into_iter()
                .collect(),
            ..unit(11, 3109, 1, 2)
        };
        let observer = FightEntityInfo {
            passive_skill: vec![30950143],
            ..unit(10, 3095, 1, 1)
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![observer, actor],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![unit(-1, 1000, 2, 1)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        if grant_during_cast {
            let mut effect = catalog.get(31090111).unwrap().clone();
            effect.slots.insert(
                0,
                SkillEffectSlot::new(
                    ParsedBehavior::new(1, "AddBuff", vec![RANK_UP]),
                    TargetRequest {
                        code: crate::engine::skill::target::request::SOURCE_TARGET_CODE,
                        raw: Vec::new(),
                    },
                ),
            );
            catalog.insert(effect);
        }
        let mut managers = BattleManagers::seeded(&fight);
        let mut action = SkillInvocation::from(SkillRequest {
            source_uid: 11,
            skill_id: 31090111,
        });
        action.mode = SkillExecutionMode::Direct;
        action.target = SkillTarget::Explicit(10);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(action)],
        )
        .unwrap();

        assert!(result.events.iter().any(|event| matches!(
            event,
            BattleEvent::AllyAction(action)
                if action.source_uid == 11 && action.skill_id == 31090111 && action.rank == 1
        )));
        if grant_during_cast {
            assert!(managers.buff.has_buff_act_kind(
                11,
                crate::engine::skill::buff_act::registry::BuffActKind::SkillLevelJudgeAdd
            ));
        }
        assert_eq!(managers.buff.buff_type_layer(10, 30950113), expected);
    }
}

#[test]
fn cosmic_energy_uses_the_ultimate_rank_marker_at_cast_completion() {
    crate::test_support::init_config();
    let unit = |uid, model, team, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model),
        team_type: Some(team),
        position: Some(position),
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
            entitys: vec![
                FightEntityInfo {
                    ex_skill: Some(30870331),
                    career: Some(3),
                    ..unit(10, 3087, 1, 1)
                },
                FightEntityInfo {
                    ex_skill: Some(30950135),
                    passive_skill: vec![30950143],
                    career: Some(5),
                    ..unit(11, 3095, 1, 2)
                },
                FightEntityInfo {
                    ex_skill: Some(30770131),
                    career: Some(1),
                    ..unit(12, 3077, 1, 3)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 1000, 2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    managers.card.add_to_hand(CardInfo {
        uid: Some(10),
        skill_id: Some(30870331),
        ..Default::default()
    });
    let played = managers.card.play_card(0, None, None, None, None).unwrap();
    assert_eq!(
        managers
            .card
            .ap_area_ranks(&managers.buff)
            .collect::<Vec<_>>(),
        [0]
    );

    for (source_uid, skill_id, expected) in
        [(10, 30870331, 4), (11, 30950135, 8), (12, 30770131, 8)]
    {
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid,
            skill_id,
        });
        cast.mode = SkillExecutionMode::Direct;
        cast.target = SkillTarget::Explicit(-1);
        if source_uid == played.caster_uid {
            cast.card_index = played.card_index;
        }
        run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Skill(cast)],
        )
        .unwrap();
        assert_eq!(managers.buff.buff_type_layer(11, 30950113), expected);
    }

    assert_eq!(
        managers
            .card
            .ap_area_ranks(&managers.buff)
            .collect::<Vec<_>>(),
        [3]
    );
    assert_eq!(managers.card.total_resolving_rank(), 0);

    managers.hp.lose(10, 100_000, 0, None).unwrap();
    assert_eq!(managers.hp.current(10), 0);
    run(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [RuleOp::SkillLifecycle(
            crate::engine::skill::action::SkillLifecycle::ActionCompleted(ActionEvent {
                source_uid: 10,
                skill_id: 30870331,
                target_uid: -1,
                mode: SkillExecutionMode::Direct,
                ..Default::default()
            }),
        )],
    )
    .unwrap();
    assert_eq!(managers.buff.buff_type_layer(11, 30950113), 12);
}
