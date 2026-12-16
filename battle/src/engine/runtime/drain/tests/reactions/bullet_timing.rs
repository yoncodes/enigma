use super::*;

#[test]
fn bullet_reactions_wait_for_the_attacking_skills_stat_grants() {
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
    let mut source = entity(10);
    source.passive_skill = vec![31020151, 433711];
    source.buffs = vec![BuffInfo {
        uid: Some(40),
        buff_id: Some(31020111),
        from_uid: Some(10),
        count: Some(2),
        ..Default::default()
    }];
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source, entity(11)],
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
            cri_dmg: Some(2_000),
            ..Default::default()
        },
    );
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31020141,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation.clone())],
    )
    .unwrap();
    assert!(managers.buff.has_buff_id(10, 433711));
    assert_eq!(managers.ex_point.get(10), 1);
    assert_eq!(
        managers.buff.fixed_attribute_delta(10, AttrId::CriticalDmg),
        200
    );
    assert_eq!(
        managers.buff.fixed_attribute_delta(11, AttrId::CriticalDmg),
        200
    );

    run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();
    for uid in [10, 11] {
        assert_eq!(
            managers
                .buff
                .fixed_attribute_delta(uid, AttrId::CriticalDmg),
            216
        );
    }
}

#[test]
fn bullet_charge_spends_before_after_hit_and_triggers_before_passives() {
    use crate::engine::fight::versions::FightVersion;

    crate::test_support::init_config();
    let entity = |uid, passive_skill, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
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
                entity(
                    10,
                    vec![31020151, 433715, 30920243],
                    vec![BuffInfo {
                        uid: Some(40),
                        buff_id: Some(31020111),
                        from_uid: Some(10),
                        count: Some(5),
                        ..Default::default()
                    }],
                ),
                entity(11, Vec::new(), Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 310201421,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    invocation.mode = SkillExecutionMode::Active;

    let result = run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&result.frames, FightVersion::V7)
            .unwrap();
    let attack = steps
        .iter()
        .find_map(|step| crate::test_support::find_step(step, 310201421))
        .unwrap();
    let pos_add_to_target = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_effect
                    .iter()
                    .any(|inner| inner.buff_act_id == Some(503))
            })
        })
        .unwrap();
    let pos_charge_spend = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_effect.iter().any(|inner| {
                    inner
                        .buff
                        .as_ref()
                        .is_some_and(|buff| buff.buff_id == Some(31020111) && buff.count == Some(4))
                })
            })
        })
        .unwrap();
    let pos_right_on_target = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .buff
                .as_ref()
                .is_some_and(|buff| buff.buff_id == Some(31020120))
        })
        .unwrap();
    let pos_diverse_expertise = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(31020151))
        })
        .unwrap();
    let pos_bullet_crit_dmg = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(433715))
        })
        .unwrap();
    let pos_shrapnel = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(30920243))
        })
        .unwrap();

    assert!(pos_add_to_target < pos_charge_spend);
    assert!(pos_charge_spend < pos_right_on_target);
    assert!(pos_right_on_target < pos_diverse_expertise);
    assert!(pos_diverse_expertise < pos_bullet_crit_dmg);
    assert!(pos_bullet_crit_dmg < pos_shrapnel);
}

#[test]
fn consume_buff_continue_channel_removes_channel_in_sibling_frame_when_bullet_depletes() {
    crate::test_support::init_config();
    let entity = |uid, team, model_id, buffs| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(
                10,
                1,
                3102,
                vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31020114),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(31020111),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    },
                ],
            )],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31020141], [31020114, 31020111]);
    let result = crate::engine::runtime::drain::run_group_event(
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        crate::engine::event::payload::BattleEvent::Kind(
            crate::engine::event::kind::EventKind::RoundEnd,
        ),
        crate::engine::runtime::drain::ReactionLane::BuffActs,
        Some(&[10]),
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 31020111));
    assert!(!managers.buff.has_buff_id(10, 31020114));

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 1);
    let children = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect::<Vec<_>>();
    assert_eq!(children.len(), 2);
    assert_eq!(children[0].act_id, Some(31020114));
    assert!(crate::test_support::find_step(children[0], 31020141).is_some());
    assert_eq!(children[1].act_id, Some(31020114));
    assert_eq!(
        children[1]
            .act_effect
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![sonettobuf::effect_type_enum::EffectType::Buffdel as i32]
    );
    assert_eq!(
        children[1].act_effect[0]
            .buff
            .as_ref()
            .and_then(|buff| buff.buff_id),
        Some(31020114)
    );
}
