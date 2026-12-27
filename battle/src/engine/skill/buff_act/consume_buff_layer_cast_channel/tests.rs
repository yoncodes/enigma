use super::*;
use crate::engine::skill::{rule::DefinitionKey, subscriber::BuffActSubscriber};

const FEATURE: &str = "31350131#202#0,31350141#10,31350142#20,31350143,31350141#30,31350143,31350142#40,31350143,31350143,31350141#50,31350143,31350143,31350142#60,31350143,31350143,31350143";

#[test]
fn structured_tiers_preserve_thresholds_and_skill_lists() {
    let parsed = parse(&FEATURE.split('#').map(str::to_owned).collect::<Vec<_>>()).unwrap();
    let spec = decode(&parsed).unwrap();

    assert_eq!(spec.resource_buff_id, 31350131);
    assert_eq!(spec.tiers.len(), 7);
    assert_eq!(spec.tiers[3].threshold, 30);
    assert_eq!(spec.tiers[3].skills, [31350143, 31350142]);
    assert_eq!(spec.tiers[6].skills, [31350143, 31350143, 31350143]);

    let mut unsupported = FEATURE.split('#').map(str::to_owned).collect::<Vec<_>>();
    unsupported[1] = "203".to_owned();
    assert!(parse(&unsupported).is_none());
}

#[test]
fn round_end_spends_the_selected_tier_and_ends_channel() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(1),
                    buff_id: Some(31350131),
                    layer: Some(35),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 2,
        buff_id: 31350121,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::SmallRoundEnd,
            DefinitionKey::new(1054, "ConsumeBuffLayerCastChannel"),
        ),
        act_type: "ConsumeBuffLayerCastChannel".to_owned(),
        effect_time: 301,
        effect_condition: 0,
        args: parse(&FEATURE.split('#').map(str::to_owned).collect::<Vec<_>>()).unwrap(),
        raw: format!("1054#{FEATURE}"),
    };

    let ops = rule_ops(
        &managers,
        &SkillEffectCatalog::from_game_db(config::configs::get()),
        &subscriber,
        &BattleEvent::Kind(EventKind::SmallRoundEnd),
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                amount: 30,
                ..
            }))),
            RuleOp::Skill(SkillInvocation {
                plan: SkillRequest {
                    skill_id: 31350143,
                    ..
                },
                ..
            }),
            RuleOp::Skill(SkillInvocation {
                plan: SkillRequest {
                    skill_id: 31350142,
                    ..
                },
                ..
            }),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
                BuffRemove {
                    selector: BuffRemoveSelector::Uid(2),
                    ..
                }
            )))
        ]
    ));
}

#[test]
fn scoped_rule_ops_frames_channel_removal_separately_without_config_effect() {
    crate::test_support::init_config();
    let fight = sonettobuf::Fight {
        version: Some(7),
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![
                    sonettobuf::BuffInfo {
                        uid: Some(1),
                        buff_id: Some(31350131),
                        layer: Some(15),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    sonettobuf::BuffInfo {
                        uid: Some(2),
                        buff_id: Some(31350122),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = crate::engine::skill::target::TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31350142], [31350122]);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 2,
        buff_id: 31350122,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: crate::engine::event::subscription::SubscriptionKey::new(
            EventKind::SmallRoundEnd,
            DefinitionKey::new(1054, "ConsumeBuffLayerCastChannel"),
        ),
        act_type: "ConsumeBuffLayerCastChannel".to_owned(),
        effect_time: 301,
        effect_condition: 0,
        args: parse(&FEATURE.split('#').map(str::to_owned).collect::<Vec<_>>()).unwrap(),
        raw: format!("1054#{FEATURE}"),
    };

    let scoped = scoped_rule_ops(
        &managers,
        &catalog,
        &subscriber,
        &BattleEvent::Kind(EventKind::SmallRoundEnd),
    )
    .unwrap();
    assert_eq!(scoped.len(), 3);
    assert!(scoped[0].group_with_siblings);
    assert!(scoped[1].group_with_siblings);
    assert!(!scoped[2].group_with_siblings);
    assert_eq!(
        scoped[2].source,
        crate::engine::skill::buff_act::BuffActFrameSource::Owner
    );

    let drained = crate::engine::runtime::drain::run_group_event(
        crate::engine::runtime::drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
            crate::engine::skill::target::TargetContext::default(),
        ),
        BattleEvent::Kind(EventKind::SmallRoundEnd),
        crate::engine::runtime::drain::ReactionLane::BuffActs,
        Some(&[10]),
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&drained.frames).unwrap();
    assert_eq!(steps.len(), 1, "SmallRoundEnd group wraps channel steps");
    let children: Vec<_> = steps[0]
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
        .collect();
    assert_eq!(
        children.len(),
        2,
        "expected separate sibling steps for consume+cast and channel removal"
    );
    assert_eq!(children[0].act_id, Some(31350122));
    assert_eq!(children[1].act_id, Some(31350122));
    let removal = children[1]
        .act_effect
        .iter()
        .find(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Buffdel as i32)
        })
        .expect("expected BUFFDEL inside separate channel-removal step");
    assert_eq!(removal.config_effect, Some(0));
    assert_eq!(
        removal.buff.as_ref().and_then(|buff| buff.buff_id),
        Some(31350122)
    );
}
