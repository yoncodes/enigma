use super::*;
use crate::engine::{
    fight::versions::FightVersion, packet::timeline::project_wire_fixture,
    runtime::record::FrameItem,
};
use sonettobuf::effect_type_enum::EffectType;

#[test]
fn mapping_turns_only_excess_eureka_into_measure() {
    crate::test_support::init_config();
    for (initial, expected) in [(5, vec![(1, 2), (2, 3)]), (0, Vec::new())] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    power_infos: vec![PowerInfo {
                        power_id: Some(EUREKA_RESOURCE_ID),
                        num: Some(initial),
                        max: Some(5),
                    }],
                    buffs: vec![BuffInfo {
                        uid: Some(21),
                        buff_id: Some(30770141),
                        from_uid: Some(10),
                        duration: Some(2),
                        layer: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(20),
                    team_type: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30770131], []);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 30770131,
        }
        .into();
        invocation.target = SkillTarget::Explicit(20);
        let result = run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            crate::engine::skill::action::SkillModifiers::default(),
        )
        .unwrap();
        let updates: Vec<_> = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::BuffChanged(change)
                    if change.target_uid == 10 && change.buff_id == 30770141 =>
                {
                    Some((change.before_amount, change.after_amount))
                }
                _ => None,
            })
            .collect();

        assert_eq!(updates, expected);
        let steps = project_wire_fixture(&result.frames, FightVersion::V7).unwrap();
        let effects = &steps[0].act_effect;
        let marker = effects
            .iter()
            .position(|effect| effect.effect_type == Some(EffectType::Overflowpoweraddbuff as i32))
            .unwrap();
        assert_eq!(
            effects[marker + 1].effect_type,
            Some(EffectType::Powercantdecr as i32)
        );
        let rewards: Vec<_> = effects
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .filter(|step| step.act_id == Some(30770141))
            .collect();
        if initial == 5 {
            let [reward] = rewards.as_slice() else {
                panic!("expected one Measure reward frame");
            };
            assert_eq!((reward.from_id, reward.to_id), (Some(10), Some(10)));
            assert_eq!(effects[marker + 2].fight_step.as_ref(), Some(*reward));
            assert_eq!(
                reward
                    .act_effect
                    .iter()
                    .filter(|effect| effect.effect_type == Some(EffectType::Buffupdate as i32))
                    .count(),
                2,
            );
        } else {
            assert!(rewards.is_empty());
            assert_eq!(
                effects[marker + 2].effect_type,
                Some(EffectType::Powerchange as i32)
            );
            assert_eq!(effects[marker + 2].effect_num, Some(2));
        }
    }
}

#[test]
fn mapping_owns_a_fully_overflowed_critical_gain_in_the_attack_frame() {
    crate::test_support::init_config();
    const REHABILITATION: i32 = 30770114;
    const CRITICAL_EUREKA: i32 = 1181002;
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (initial, expected_gain, direct_rewards) in [(3, 1, 0), (5, 0, 2)] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    passive_skill: vec![CRITICAL_EUREKA],
                    skill_group1: vec![REHABILITATION],
                    power_infos: vec![PowerInfo {
                        power_id: Some(EUREKA_RESOURCE_ID),
                        num: Some(initial),
                        max: Some(5),
                    }],
                    buffs: vec![BuffInfo {
                        uid: Some(1002),
                        buff_id: Some(30770131),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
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
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(REHABILITATION, 10, [true]);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: REHABILITATION,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.target = SkillTarget::Explicit(-1);
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Skill(cast)],
        )
        .unwrap();

        let mut children = result.frames[0].items.iter().filter_map(|item| match item {
            FrameItem::Child(child) => Some(child.as_ref()),
            _ => None,
        });
        assert_eq!(
            children
                .clone()
                .filter(|child| matches!(
                    child.owner,
                    FrameOwner::BuffReward {
                        owner_uid: 10,
                        buff_id: 30770141
                    }
                ))
                .count(),
            direct_rewards
        );
        let passive = children
            .find(|child| {
                matches!(
                    child.owner,
                    FrameOwner::Skill {
                        skill_id: CRITICAL_EUREKA,
                        ..
                    }
                )
            })
            .expect("the critical resource rule commits a receipt");
        assert!(passive.items.iter().any(|item| matches!(
            item,
            FrameItem::Change(change) if matches!(
                change.as_ref(),
                BattleChange::Eureka(crate::engine::manager::eureka::EurekaChanges::Changed {
                    change,
                    ..
                }) if change.applied_delta == expected_gain
            )
        )));
        assert!(
            passive
                .items
                .iter()
                .all(|item| !matches!(item, FrameItem::Child(_)))
        );
        assert_eq!(
            managers.buff.buff_id_amount(10, 30770141),
            direct_rewards as i32
        );
    }
}

#[test]
fn windsong_converts_only_her_own_overflow_at_the_configured_rate_and_cap() {
    use crate::engine::entity::{builder::EntityBuilder, input::HeroBuildInput};

    let db = crate::test_support::game_data();
    for tier in 0..=4 {
        let mut hero = EntityBuilder::new(
            HeroBuildInput {
                uid: 10,
                hero_id: 3077,
                rank: 4,
                level: 180,
                destiny_stone: if tier == 0 { 0 } else { 307701 },
                destiny_rank: tier,
                ..Default::default()
            },
            1,
            1,
        )
        .build()
        .unwrap();
        let power = hero
            .power_infos
            .iter_mut()
            .find(|p| p.power_id == Some(EUREKA_RESOURCE_ID))
            .unwrap();
        assert_eq!(power.max, Some(5));
        power.num = Some(2);
        let ally = FightEntityInfo {
            uid: Some(11),
            position: Some(2),
            team_type: Some(1),
            current_hp: Some(100),
            power_infos: hero.power_infos.clone(),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![hero, ally],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut rng = RoundDeterminism::with_seed(421);
        run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            TargetContext::default(),
            SetupStage::EnterFight,
            0,
        )
        .unwrap();
        let (measure, cap) = if tier == 4 {
            (307701411, 55)
        } else {
            (30770141, 15)
        };
        let gain = |target_uid, delta| {
            RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(EurekaChange {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50017, "ChangePower"),
                },
                source_uid: 11,
                target_uid,
                power_id: EUREKA_RESOURCE_ID,
                delta,
                effect_type: EffectType::Powerchange as i32,
            })))
        };
        // Without Euphoria, conversion requires the temporary Mapping buff.
        for (target, delta, expected) in [
            (11, 5, 0),
            (10, 2, 0),
            (10, 2, 2),
            (10, 2, 6),
            (10, 25, cap),
            (10, 1, cap),
        ] {
            let result = run(
                &mut managers,
                &pool,
                &catalog,
                &mut rng,
                TargetContext::default(),
                [gain(target, delta)],
            )
            .unwrap();
            project_wire_fixture(&result.frames, FightVersion::V7).unwrap();
            let expected = if tier == 0 { 0 } else { expected };
            assert_eq!(
                managers.buff.buff_id_amount(10, measure),
                expected,
                "tier {tier}, gain {delta}"
            );
            assert_eq!(managers.buff.buff_id_amount(11, measure), 0);
        }
    }
}
