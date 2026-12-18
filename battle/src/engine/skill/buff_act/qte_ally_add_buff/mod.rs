use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant, BuffSetState},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::registry::{BuffActKind, ParsedBuffAct},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
    },
};

pub fn references(feature: &ParsedBuffAct) -> RuleReferences {
    let [base, inc, buff_id] = feature.args.as_slice() else {
        return RuleReferences::default();
    };
    if *base < 0 || *inc < 0 || *buff_id <= 0 {
        return RuleReferences::default();
    }
    RuleReferences {
        buffs: vec![*buff_id],
        ..RuleReferences::default()
    }
}

pub fn rule_ops(
    managers: &BattleManagers,
    determinism: &mut RoundDeterminism,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::QteAllyAddBuff) {
        return None;
    }
    let BattleEvent::AllyAction(action) = event else {
        return None;
    };
    if !managers.catalog().is_qte_skill(action.skill_id)
        || action.source_uid == subscriber.owner_uid
        || managers.hp.current(subscriber.owner_uid) <= 0
    {
        return Some(Vec::new());
    }
    let [base, inc, buff_id] = subscriber.args.as_slice() else {
        return None;
    };
    if *base < 0 || *inc < 0 || *buff_id <= 0 {
        return None;
    }
    let origin = super::command_origin(subscriber)?;
    let ex_info = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)
        .and_then(|buff| buff.ex_info)
        .unwrap_or_default();
    let chance = base.saturating_add(ex_info);
    if determinism.roll_qte_ally_buff(subscriber.owner_uid, *buff_id, chance) {
        Some(vec![
            RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(BuffSetState {
                origin,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                ex_info: Some(0),
                params: None,
                act_info: None,
            }))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: subscriber.owner_uid,
                target_uid: subscriber.owner_uid,
                buff_id: *buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))),
        ])
    } else {
        Some(vec![RuleOp::Command(BattleCommand::Buff(
            BuffCommand::SetState(BuffSetState {
                origin,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                ex_info: Some(ex_info.saturating_add(*inc)),
                params: None,
                act_info: None,
            }),
        ))])
    }
}
