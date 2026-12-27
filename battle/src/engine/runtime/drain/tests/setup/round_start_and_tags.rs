use super::*;

#[test]
fn battle_start_tag_threshold_applies_the_configured_team_buff() {
    crate::test_support::init_config();
    let entity = |uid, model_id, passive_skill| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        entity_type: Some(1),
        current_hp: Some(100),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3086, Vec::new()),
                entity(11, 3107, Vec::new()),
                entity(12, 3128, Vec::new()),
                entity(13, 3143, vec![31_430_151]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::BattleStart,
        0,
    )
    .unwrap();

    for uid in 10..=13 {
        assert!(
            managers
                .buff
                .active_for(uid)
                .any(|buff| buff.buff_id == Some(31_430_154)),
            "team member {uid} should receive the configured battle-tag buff"
        );
    }
}

#[test]
fn enter_fight_tag_check_applies_the_support_role_buff() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                entity_type: Some(1),
                current_hp: Some(100),
                passive_skill: vec![103_335_200],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::EnterFight,
        0,
    )
    .unwrap();

    assert!(
        managers
            .buff
            .active_for(10)
            .any(|buff| buff.buff_id == Some(103_335_120))
    );
}

#[test]
fn grant_time_buff_acts_stay_in_the_granting_skill_frame() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                passive_skill: vec![31140141],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = run_setup_stage(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::EnterFight,
        0,
    )
    .unwrap();

    let [crate::engine::runtime::record::FrameItem::Child(entity)] =
        result.frames[0].items.as_slice()
    else {
        panic!("expected setup entity frame")
    };
    let [crate::engine::runtime::record::FrameItem::Child(skill)] = entity.items.as_slice() else {
        panic!("expected one granting skill frame")
    };
    assert!(matches!(
        skill.owner,
        FrameOwner::Skill {
            source_uid: 10,
            skill_id: 31140141,
            ..
        }
    ));
    assert!(skill.items.iter().any(|item| matches!(
        item,
        crate::engine::runtime::record::FrameItem::Change(change)
            if matches!(change.as_ref(), BattleChange::Buff(_))
    )));
    assert!(skill.items.iter().any(|item| matches!(
        item,
        crate::engine::runtime::record::FrameItem::Change(change)
            if matches!(
                change.as_ref(),
                BattleChange::ExPoint(
                    crate::engine::manager::ex_point::ExPointChanges::Max { .. }
                )
            )
    )));
    assert!(matches!(
        skill.items.last(),
        Some(crate::engine::runtime::record::FrameItem::Change(change))
            if matches!(change.as_ref(), BattleChange::BuffFeatureMarker(marker)
                if marker.target_uid == 10
                    && marker.effect_type == sonettobuf::effect_type_enum::EffectType::None as i32)
    ));
}

#[test]
fn repeated_power_skill_interleaves_each_spend_with_its_cast() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3117),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    attack: Some(100),
                    ..Default::default()
                }),
                passive_skill: vec![311701433],
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(4),
                    max: Some(5),
                }],
                ..Default::default()
            }],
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

    let result = run_setup_stage(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::RoundStart,
        3,
    )
    .unwrap();

    fn collect(effects: &[sonettobuf::ActEffect], sequence: &mut Vec<&'static str>) {
        for effect in effects {
            if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Powerchange as i32)
                && effect.effect_num == Some(-2)
            {
                sequence.push("spend");
            }
            if let Some(step) = &effect.fight_step {
                if step.act_id == Some(311701210) {
                    sequence.push("cast");
                }
                collect(&step.act_effect, sequence);
            }
        }
    }

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut sequence = Vec::new();
    for step in &steps {
        collect(&step.act_effect, &mut sequence);
    }
    assert_eq!(sequence, ["spend", "cast", "spend", "cast"]);
}

#[test]
fn channel_round_start_casts_once_per_converted_incantation() {
    crate::test_support::init_config();
    // Returns the cards left in hand, the casts, and whether the enemy was hit.
    let run = |channel_duration: i32| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3105),
                    current_hp: Some(100),
                    attr: Some(HeroAttribute {
                        hp: Some(100),
                        attack: Some(100),
                        ..Default::default()
                    }),
                    skill_group1: vec![31050111, 31050112],
                    skill_group2: vec![31050121, 31050122],
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31050131),
                        from_uid: Some(10),
                        duration: Some(channel_duration),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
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
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let card = |skill_id| CardInfo {
            uid: Some(10),
            skill_id: Some(skill_id),
            ..Default::default()
        };
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![card(31050111), card(31050121)],
                draw_pile: Vec::new(),
                deck_num: 0,
            }))
            .unwrap();
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

        let result = run_buff_act_setup_stage_for_owners(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            SetupStage::RoundStart,
            2,
            &[10],
        )
        .unwrap();

        fn casts(effects: &[sonettobuf::ActEffect]) -> usize {
            effects
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
                .map(|step| usize::from(step.act_id == Some(31050151)) + casts(&step.act_effect))
                .sum()
        }
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        (
            managers.card.hand().len(),
            steps
                .iter()
                .map(|step| casts(&step.act_effect))
                .sum::<usize>(),
            managers.hp.current(-1) < 100_000,
        )
    };

    assert_eq!(run(2), (0, 2, true));
}

#[test]
fn round_start_settlement_setup_skill_publishes_reactions_as_siblings() {
    crate::test_support::init_config();
    const PASSIVE_OWNER_SKILL: i32 = 31430172;
    const BASTION: i32 = 31430121;
    const TEAM_MITIGATION: i32 = 31430171;
    const REACTION_PASSIVE: i32 = 30864156;
    const ADVANCEMENT: i32 = 30860131;

    let hero = |uid, passive_skill: Vec<i32>, buffs: Vec<BuffInfo>| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        entity_type: Some(1),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        passive_skill,
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                hero(
                    10,
                    vec![REACTION_PASSIVE],
                    vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(ADVANCEMENT),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
                ),
                hero(
                    20,
                    vec![PASSIVE_OWNER_SKILL],
                    vec![BuffInfo {
                        uid: Some(200),
                        buff_id: Some(BASTION),
                        from_uid: Some(20),
                        duration: Some(2),
                        ..Default::default()
                    }],
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };

    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = crate::engine::runtime::drain::run_round_start_event_setup(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        &[20],
        &[],
        crate::engine::runtime::FightVersion::V7,
    )
    .unwrap();

    let side = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::SetupSide(crate::engine::runtime::record::SetupSide::Attacker)
            )
        })
        .expect("attacker SetupSide frame for round-start settlement");
    let child_skills = side
        .items
        .iter()
        .filter_map(|item| match item {
            crate::engine::runtime::record::FrameItem::Child(child) => match child.owner {
                FrameOwner::Skill { skill_id, .. } => Some((skill_id, child)),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        child_skills
            .iter()
            .map(|(skill_id, _)| *skill_id)
            .collect::<Vec<_>>(),
        vec![PASSIVE_OWNER_SKILL, REACTION_PASSIVE, REACTION_PASSIVE]
    );
    let setup_skill = child_skills[0].1;
    assert!(
        setup_skill
            .items
            .iter()
            .all(|item| !matches!(item, crate::engine::runtime::record::FrameItem::Child(child) if matches!(child.owner, FrameOwner::Skill { .. }))),
        "setup skill must not nest triggered sibling skills: {:?}",
        setup_skill.items
    );
    let added_targets = setup_skill
        .items
        .iter()
        .filter_map(|item| match item {
            crate::engine::runtime::record::FrameItem::Change(change) => match change.as_ref() {
                crate::engine::runtime::change::BattleChange::Buff(result) => result
                    .change
                    .added
                    .as_ref()
                    .filter(|added| added.buff.buff_id == Some(TEAM_MITIGATION))
                    .map(|added| added.target_uid),
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(added_targets, vec![10, 20]);
}

#[test]
fn round_start_life_less_1102_heals_below_threshold_only() {
    crate::test_support::init_config();
    let entity = |uid, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        passive_skill: vec![2201],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 199), entity(-2, 200)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    assert!(catalog.issues(2201).is_empty());

    run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        SetupStage::RoundStartCondition,
        102,
    )
    .unwrap();
    assert_eq!(managers.hp.current(-1), 359);
    assert_eq!(managers.hp.current(-2), 200);
}
