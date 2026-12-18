use super::*;
use crate::engine::{
    manager::BattleManagers,
    skill::{
        action::SkillModifiers,
        rule::output::BattleCommand,
        target::{TargetContext, TargetPool},
    },
};
use crate::test_support::init_config;
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn descriptor_reports_added_buff() {
    let behavior = ParsedBehavior::new(60205, "AddBuffAndAddSpecialCount", vec![101, 1, 1, 102]);

    assert_eq!(references(&behavior).buffs, vec![101]);
}

#[test]
fn special_count_rate_is_emitted_as_a_skill_modifier() {
    init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(31070131),
                    act_common_params: Some("1002#3".into()),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::default();
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let parsed = ParsedBehavior::from_spec(
        ParsedBehavior::new(60202, "AddSkillRateBySpecialCount", vec![1000, 31070131]).spec,
        vec![1000, 31070131],
        vec!["1000".into(), "31070131".into()],
    );

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 123,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &parsed,
    );

    assert_eq!(ops, Some(Vec::new()));
    assert_eq!(modifiers.rates.len(), 1);
    assert_eq!(modifiers.rates[0].fixed_value(), Some(3000));
    assert_eq!(modifiers.rates[0].target_uid, 0);
}

#[test]
fn combined_special_count_scales_configured_values_by_transfer_count() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::new(
        60205,
        "AddBuffAndAddSpecialCount",
        vec![90071, 5, 1, 31070111],
    );

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 123,
            transfer_count: 3,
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
        &ops[0],
        RuleOp::Command(BattleCommand::Buff(
            crate::engine::manager::buff::BuffCommand::Grant(grant)
        )) if grant.amount == Some(15) && grant.child_uid_reservations == 0
    ));
    assert!(matches!(
        &ops[1],
        RuleOp::Command(BattleCommand::Buff(
            crate::engine::manager::buff::BuffCommand::AddSpecialCount(change)
        )) if change.count == 3
    ));
}

#[test]
fn sentinel_marker_grants_only_the_buff_without_special_count_reservations() {
    init_config();
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::new(60205, "AddBuffAndAddSpecialCount", vec![435021, 1, 1, -1]);

    for transfer_count in [1, 3] {
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 123,
                transfer_count,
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

        assert_eq!(ops.len(), 1);
        assert!(matches!(
            &ops[0],
            RuleOp::Command(BattleCommand::Buff(
                crate::engine::manager::buff::BuffCommand::Grant(grant)
            )) if grant.amount == Some(transfer_count) && grant.child_uid_reservations == 0
        ));
    }
}

#[test]
fn field_transfer_count_is_resolved_through_the_registered_behavior() {
    let mut managers = BattleManagers::default();
    managers.field.record_transfer(1);
    managers.field.record_transfer(1);
    let behavior = ParsedBehavior::new(60205, "AddBuffAndAddSpecialCount", vec![435021, 1, 1, -1]);
    let definition = super::super::registry::find(&behavior).unwrap();
    assert_eq!(
        (definition.resolve_fire_count)(
            super::super::registry::BehaviorFireCountContext {
                managers: &managers,
                source_team: 1,
            },
            &behavior,
            1,
        ),
        2
    );
}

#[test]
fn configured_special_count_transfer_unit_is_not_collapsed_to_one() {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::new(60204, "AddBuffSpecialCount", vec![5, 31070111]);

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 123,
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
        &ops[0],
        RuleOp::Command(BattleCommand::Buff(
            crate::engine::manager::buff::BuffCommand::AddSpecialCount(change)
        )) if change.count == 5
    ));
}

#[test]
fn field_level_decryption_key_receipt_is_ordinary() {
    use crate::engine::{
        event::payload::{BattleEvent, FieldChangeEvent},
        manager::field::FieldChangeKind,
        packet::timeline::project_test,
        runtime::{
            change::BattleChange,
            record::{FrameItem, FrameOwner, FrameTrigger, RoundCue, SemanticFrame},
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    use sonettobuf::effect_type_enum::EffectType;

    init_config();
    let spec = ParsedBehavior::new(60204, "AddBuffSpecialCount", vec![5]).spec;
    let behavior = ParsedBehavior::from_spec(
        spec,
        vec![5],
        vec!["5".into(), "31070111,31070121,31070131".into()],
    );
    let upgrade = BattleEvent::FieldChanged(FieldChangeEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(50019, "AddMagicCircle"),
        },
        team: 1,
        kind: FieldChangeKind::Level,
        field_id: 30003,
        before_level: 2,
        after_level: 3,
        before_progress: 0,
        after_progress: 0,
        overflow: 0,
    });
    for (count, event, expect_receipt) in [
        (1, Some(&upgrade), true),
        (2, Some(&upgrade), true),
        (0, Some(&upgrade), false),
        (2, None, false),
    ] {
        let markers = &[31070111, 31070121][..count];
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    buffs: markers
                        .iter()
                        .enumerate()
                        .map(|(index, &buff_id)| BuffInfo {
                            uid: Some(index as i64 + 1),
                            from_uid: Some(10),
                            buff_id: Some(buff_id),
                            act_common_params: Some("1003#3".into()),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let operations = Handler::emit_ops_with_publication(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 31070141,
                transfer_count: 1,
                event,
                managers: &managers,
                pool: &TargetPool::default(),
                determinism: &mut Default::default(),
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &behavior,
            if event.is_some() {
                SpecialCountPublication::FieldLevelDecryptionKey
            } else {
                SpecialCountPublication::CountOnly
            },
        )
        .unwrap();
        let [RuleOp::Command(BattleCommand::Buff(command))]: [RuleOp; 1] =
            operations.try_into().ok().unwrap()
        else {
            panic!("expected a single special-count command");
        };
        let committed = managers.execute_buff(command).unwrap();
        assert_eq!(committed.change.refreshed.len(), markers.len());
        assert_eq!(managers.buff.special_count(10, markers), 8 * count as i32);
        let frames = [SemanticFrame {
            owner: FrameOwner::Skill {
                source_uid: 10,
                skill_id: 31070141,
                card_index: 0,
                target_uid: Some(10),
            },
            trigger: FrameTrigger::Event(upgrade.clone()),
            items: vec![
                FrameItem::Cue(RoundCue::CastStep),
                FrameItem::Change(Box::new(BattleChange::Buff(Box::new(committed)))),
            ],
        }];
        let projected = project_test(&frames).unwrap();
        let [step] = projected.as_slice() else {
            panic!("expected one skill frame")
        };
        assert_eq!(step.fake_timeline, Some(false));
        let effects = &step.act_effect;
        assert_eq!(effects.len(), markers.len() + usize::from(expect_receipt));
        for (&marker_id, effect) in markers.iter().zip(effects) {
            assert_eq!(effect.effect_type, Some(EffectType::Buffupdate as i32));
            let buff = effect.buff.as_ref().unwrap();
            assert_eq!(buff.buff_id, Some(marker_id));
            assert_eq!(buff.act_common_params.as_deref(), Some("1003#8"));
        }
        if expect_receipt {
            let receipt = effects.last().unwrap();
            assert_eq!(receipt.effect_type, Some(EffectType::Getsecretkey as i32));
            assert_eq!(receipt.target_id, Some(10));
        }
    }
}

#[test]
fn round_end_decryption_key_receipt_requires_committed_analysis() {
    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent},
        packet::timeline::project_test,
        runtime::{
            change::BattleChange,
            record::{FrameItem, FrameOwner, FrameTrigger, RoundCue, SemanticFrame},
        },
    };
    use sonettobuf::effect_type_enum::EffectType;

    init_config();
    let spec = ParsedBehavior::new(60205, "AddBuffAndAddSpecialCount", vec![90071, 5, 1]).spec;
    let behavior = ParsedBehavior::from_spec(
        spec,
        vec![90071, 5, 1],
        vec![
            "90071".into(),
            "5".into(),
            "1".into(),
            "31070111,31070121".into(),
        ],
    );
    let event = BattleEvent::Kind(EventKind::RoundEnd);
    for marker_ids in [&[][..], &[31070111, 31070121][..]] {
        let mut buffs = vec![BuffInfo {
            uid: Some(1),
            from_uid: Some(10),
            buff_id: Some(90071),
            layer: Some(5),
            ..Default::default()
        }];
        buffs.extend(
            marker_ids
                .iter()
                .enumerate()
                .map(|(index, &buff_id)| BuffInfo {
                    uid: Some(index as i64 + 2),
                    from_uid: Some(10),
                    buff_id: Some(buff_id),
                    layer: Some(1),
                    act_common_params: Some("1003#1".into()),
                    ..Default::default()
                }),
        );
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::default();
        let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();
        let ops = Handler::emit_ops_with_publication(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 31070143,
                transfer_count: 2,
                event: Some(&event),
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
            SpecialCountPublication::DecryptionKey,
        )
        .unwrap();
        let mut items = Vec::new();
        for op in ops {
            let RuleOp::Command(BattleCommand::Buff(command)) = op else {
                panic!("expected a buff command");
            };
            let changes = managers.execute_buff(command).unwrap();
            let fake_timeline = changes.is_wire_visible()
                && matches!(
                    changes.decryption_key,
                    Some(crate::engine::manager::buff::DecryptionKeyReceipt::RoundEnd(_))
                );
            items.push(FrameItem::Change(Box::new(BattleChange::Buff(Box::new(
                changes,
            )))));
            if fake_timeline {
                items.push(FrameItem::Cue(RoundCue::FakeTimeline));
            }
        }
        let steps = project_test(&[SemanticFrame {
            owner: FrameOwner::Skill {
                source_uid: 10,
                skill_id: 31070143,
                card_index: 0,
                target_uid: Some(10),
            },
            trigger: FrameTrigger::Event(event.clone()),
            items,
        }])
        .unwrap();
        let [step] = steps.as_slice() else {
            panic!("expected one skill frame");
        };
        let effects = &step.act_effect;
        let gains_key = !marker_ids.is_empty();
        assert_eq!(step.fake_timeline, Some(gains_key));
        assert_eq!(effects.len(), 1 + marker_ids.len() + usize::from(gains_key));
        assert_eq!(effects[0].effect_type, Some(EffectType::Buffupdate as i32));
        let dynamo = effects[0].buff.as_ref().unwrap();
        assert_eq!(dynamo.buff_id, Some(90071));
        assert_eq!(dynamo.layer, Some(15));
        for (&marker_id, effect) in marker_ids.iter().zip(&effects[1..]) {
            assert_eq!(effect.effect_type, Some(EffectType::Buffupdate as i32));
            let buff = effect.buff.as_ref().unwrap();
            assert_eq!(buff.buff_id, Some(marker_id));
            assert_eq!(buff.act_common_params.as_deref(), Some("1003#3"));
        }
        if gains_key {
            let receipt = effects.last().unwrap();
            assert_eq!(receipt.effect_type, Some(EffectType::Getsecretkey as i32));
            assert_eq!(receipt.target_id, Some(10));
        }
    }
}
