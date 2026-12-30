use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    event::bus::EventBus,
    runtime::executor::execute_test_rule_op,
    skill::{buff_act, subscriber},
};

#[test]
fn channel_keeps_elapsed_rounds_in_buff_ex_info_and_ends_when_moxie_is_short() {
    crate::test_support::init_config();
    let entity = |uid, team_type, ex_point| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(1_000),
        ex_point: Some(ex_point),
        ex_point_max: Some(7),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 7)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31040014, 0);
    let subscriber = subscriber::for_active_buffs(&managers, EventKind::SmallRoundEnd)
        .into_iter()
        .find(|subscriber| {
            buff_act::subscriber_is_kind(subscriber, BuffActKind::DuduBoneContinueChannel)
        })
        .unwrap();
    let event = BattleEvent::Kind(EventKind::SmallRoundEnd);
    let mut bus = EventBus::default();

    // Cast round: 0 rounds elapsed -> compound offset = 1 + 0 = 1.
    assert_eq!(compound_offset(&managers, 10), 1);
    let first = rule_ops(&managers, &pool, &subscriber, &event).unwrap();
    assert_eq!(first.len(), 1);
    for op in first {
        execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
    }
    assert_eq!(managers.ex_point.get(10), 7);
    assert_eq!(
        managers
            .buff
            .snapshot(10, subscriber.buff_uid)
            .unwrap()
            .ex_info,
        Some(0)
    );
    assert_eq!(managers.buff.buff_id_amount(-1, 31040013), 1);

    // Round transition advances elapsed rounds (0 -> 1) -> compound offset = 1 + 1 = 2.
    let advance_round = |managers: &mut BattleManagers, bus: &mut EventBus| {
        let feature = managers
            .buff
            .active_features(&managers.hp)
            .into_iter()
            .find(|feature| buff_act::is_kind(feature, BuffActKind::DuduBoneContinueChannel))
            .unwrap();
        for op in setup_rule_ops(managers, &feature).unwrap() {
            execute_test_rule_op(managers, bus, op).unwrap();
        }
    };
    advance_round(&mut managers, &mut bus);
    assert_eq!(
        managers
            .buff
            .snapshot(10, subscriber.buff_uid)
            .unwrap()
            .ex_info,
        Some(1)
    );
    assert_eq!(compound_offset(&managers, 10), 2);

    let second = rule_ops(&managers, &pool, &subscriber, &event).unwrap();
    assert_eq!(second.len(), 2);
    for op in second {
        execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
    }
    assert_eq!(managers.ex_point.get(10), 3);
    assert_eq!(
        managers
            .buff
            .snapshot(10, subscriber.buff_uid)
            .unwrap()
            .ex_info,
        Some(1)
    );
    assert_eq!(managers.buff.buff_id_amount(-1, 31040013), 3);

    // Next round transition advances elapsed rounds (1 -> 2) -> compound offset = 1 + 2 = 3 (cap).
    advance_round(&mut managers, &mut bus);
    assert_eq!(
        managers
            .buff
            .snapshot(10, subscriber.buff_uid)
            .unwrap()
            .ex_info,
        Some(2)
    );
    assert_eq!(compound_offset(&managers, 10), 3);

    let ending = rule_ops(&managers, &pool, &subscriber, &event).unwrap();
    assert!(matches!(
        ending.as_slice(),
        [
            RuleOp::Command(BattleCommand::ExPoint(_)),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(_))),
            RuleOp::Skill(SkillInvocation {
                plan: SkillRequest {
                    skill_id: 310401311,
                    ..
                },
                ..
            }),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(_)))
        ]
    ));
    for op in ending.into_iter().take(2) {
        execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
    }
    assert_eq!(managers.ex_point.get(10), 0);
    assert_eq!(managers.buff.buff_id_amount(-1, 31040013), 5);

    let empty = rule_ops(&managers, &pool, &subscriber, &event).unwrap();
    assert!(matches!(
        empty.as_slice(),
        [
            RuleOp::Skill(_),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(_)))
        ]
    ));
}

#[test]
fn channel_registry_advances_elapsed_rounds_in_root_mechanic_frame_without_runtime_marker() {
    use crate::engine::skill::{
        buff_act::registry::{self, SetupFrameScope},
        rule::{SetupStage, setup_priority},
    };

    let definition = registry::find(846, "DuduBoneContinueChannel").unwrap();
    assert!(definition.runtime.frame.marker.is_none());
    assert_eq!(
        definition.setup_frame(
            SetupStage::RoundStart,
            setup_priority::ROUND_START_CHANNEL_CLOCK,
        ),
        (SetupFrameScope::RootMechanicFrame, 0)
    );
}

#[test]
fn channel_grant_transaction_initializes_ex_info_before_publish() {
    use crate::engine::{
        event::{
            payload::{BuffChangeEvent, BuffExpiry},
            subscription::PublicationPhase,
        },
        skill::buff_act::{
            BuffActFrameScope,
            registry::{self, RuntimeFrameScope},
        },
    };

    crate::test_support::init_config();
    let definition = registry::find(846, "DuduBoneContinueChannel").unwrap();
    assert_eq!(definition.transaction.events, &[EventKind::BuffAdded]);
    assert_eq!(
        registry::runtime_publication(846, "DuduBoneContinueChannel", EventKind::BuffAdded),
        PublicationPhase::BeforePublish
    );
    assert_eq!(
        registry::runtime_publication(846, "DuduBoneContinueChannel", EventKind::SmallRoundEnd),
        PublicationPhase::AfterPublish
    );
    assert_eq!(
        definition.runtime.frame.frame_scope,
        RuntimeFrameScope::CausingFrame
    );

    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(1_000),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    managers.buff.add(&managers.hp, 10, 10, 31040004, 0);
    let buff_uid = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, BuffActKind::DuduBoneContinueChannel))
        .unwrap()
        .buff_uid;
    let event = BattleEvent::BuffAdded(BuffChangeEvent {
        source_uid: 10,
        target_uid: 10,
        buff_uid,
        buff_id: 31040004,
        before_amount: 0,
        after_amount: 1,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: BuffExpiry::None,
    });

    let ops = grant_transaction_rule_ops(&managers, &event);
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        &ops[0].1,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(BuffSetState {
            target_uid: 10,
            buff_uid: uid,
            ex_info: Some(0),
            params: None,
            act_info: None,
            ..
        }))) if *uid == buff_uid
    ));

    let subscriber = subscriber::for_active_buffs(&managers, EventKind::SmallRoundEnd)
        .into_iter()
        .find(|subscriber| {
            buff_act::subscriber_is_kind(subscriber, BuffActKind::DuduBoneContinueChannel)
        })
        .unwrap();
    let scoped = scoped_rule_ops(
        &managers,
        &pool,
        &subscriber,
        &BattleEvent::Kind(EventKind::SmallRoundEnd),
    )
    .unwrap();
    assert!(!scoped.is_empty());
    assert!(
        scoped
            .iter()
            .all(|op| op.scope == BuffActFrameScope::SubscriberFrame)
    );
}

#[test]
fn ancient_ritual_grant_transactions_emit_ex_point_max_add_before_cant_get_exskill() {
    use crate::engine::{
        event::payload::{BuffChangeEvent, BuffExpiry},
        manager::{buff::BuffMarkerResult, ex_point::ExPointCommand},
        skill::buff_act::transaction::transaction_rule_ops,
    };

    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(1_000),
        ex_point_max: Some(5),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let applied = managers
        .buff
        .add(&managers.hp, 10, 10, 31040004, 0)
        .unwrap();
    assert!(
        !applied
            .markers
            .iter()
            .any(|marker| marker.effect_type == EffectType::Cantgetexskill as i32),
        "CantGetExskill marker on BuffAdded should be owned by the AfterPublish grant transaction"
    );
    let buff_uid = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| buff_act::is_kind(feature, BuffActKind::DuduBoneContinueChannel))
        .unwrap()
        .buff_uid;
    let event = BattleEvent::BuffAdded(BuffChangeEvent {
        source_uid: 10,
        target_uid: 10,
        buff_uid,
        buff_id: 31040004,
        before_amount: 0,
        after_amount: 1,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: BuffExpiry::None,
    });

    let ops = transaction_rule_ops(&managers, &event);
    let max_add_pos = ops.iter().position(|(_, op)| {
        matches!(
            op,
            RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::ChangeMax(_)))
        )
    });
    let cant_get_pos = ops.iter().position(|(_, op)| {
        matches!(
            op,
            RuleOp::BuffFeatureMarker(BuffMarkerResult { effect_type, .. })
                if *effect_type == EffectType::Cantgetexskill as i32
        )
    });
    assert!(
        matches!((max_add_pos, cant_get_pos), (Some(a), Some(b)) if a < b),
        "expected ExPointMaxAdd before CantGetExskill in BuffAdded transactions, got {:?}",
        ops
    );

    // Contrasting control: 31000191 has no preceding AfterPublish BuffAdded transaction,
    // so BuffManager::add emits CantGetExskill in feature order and AfterPublish does not duplicate it.
    let bound_applied = managers
        .buff
        .add(&managers.hp, 10, 10, 31000191, 0)
        .unwrap();
    let bound_markers = bound_applied
        .markers
        .iter()
        .map(|marker| marker.effect_type)
        .collect::<Vec<_>>();
    assert_eq!(
        bound_markers,
        vec![
            EffectType::None as i32,
            EffectType::None as i32,
            EffectType::Transferaddexpoint as i32,
            EffectType::Cantgetexskill as i32,
            EffectType::Becontrancted as i32,
            EffectType::Monsterlabelbuff as i32,
        ]
    );
    let bound_event = BattleEvent::BuffAdded(BuffChangeEvent {
        source_uid: 10,
        target_uid: 10,
        buff_uid: bound_applied.buff.uid.unwrap_or_default(),
        buff_id: 31000191,
        before_amount: 0,
        after_amount: 1,
        added_totals: None,
        act_id: 0,
        act_value: 0,
        replaced_fixed_max_hp: None,
        replaced_buff_id: None,
        depleted_by: None,
        expiry: BuffExpiry::None,
    });
    assert!(
        !transaction_rule_ops(&managers, &bound_event)
            .iter()
            .any(|(_, op)| matches!(
                op,
                RuleOp::BuffFeatureMarker(BuffMarkerResult { effect_type, .. })
                    if *effect_type == EffectType::Cantgetexskill as i32
            )),
        "31000191 must not double-emit CantGetExskill via AfterPublish transaction"
    );
}
