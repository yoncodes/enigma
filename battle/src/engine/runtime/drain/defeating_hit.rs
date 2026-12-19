use crate::engine::{
    event::dispatcher,
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffSelector},
        hp::PendingDeath,
    },
    runtime::{executor::RuleOutcome, record::FrameOwner, skill::SkillOpTrigger},
    skill::{
        buff_act::registry,
        rule::{
            RuleDomain,
            output::{BattleCommand, RuleOp},
        },
    },
};

use super::{DrainError, QueuedOp, reactions::queued_buff_act_feature_op};

#[derive(Clone, Copy)]
pub(super) struct ChargeReceipt {
    death: PendingDeath,
    buff_uid: i64,
}

impl ChargeReceipt {
    pub(super) fn for_op(
        managers: &BattleManagers,
        trigger: &SkillOpTrigger,
        op: &RuleOp,
    ) -> Option<Self> {
        let RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(consume))) = op
        else {
            return None;
        };
        let (SkillOpTrigger::Event(event), BuffSelector::Uid(buff_uid)) =
            (trigger, consume.selector)
        else {
            return None;
        };
        let key = consume.origin.key;
        if consume.origin.domain != RuleDomain::BuffAct
            || registry::defeating_hit_charge(key.opcode, key.type_name).is_none()
        {
            return None;
        }
        let hit = dispatcher::defeating_hit::eligible_hit(managers, event)?;
        (hit.target_uid == consume.target_uid).then_some(Self {
            death: hit.defeat?,
            buff_uid,
        })
    }
}

#[derive(Default)]
pub(super) struct ChargeReceipts(Vec<ChargeReceipt>);

impl ChargeReceipts {
    pub(super) fn record(&mut self, receipt: ChargeReceipt, outcome: &RuleOutcome) {
        let RuleOutcome::Buff(changes) = outcome else {
            return;
        };
        if changes.change.refreshed.iter().any(|refresh| {
            refresh.after.uid == Some(receipt.buff_uid) && refresh.before != refresh.after
        }) || changes
            .change
            .removed
            .iter()
            .any(|removed| removed.buff.uid == Some(receipt.buff_uid))
        {
            self.0.push(receipt);
        }
    }

    pub(super) fn settled_in(&self, events: &[BattleEvent]) -> Vec<i64> {
        self.0.iter().filter_map(|receipt| {
            events.iter().any(|event| matches!(event, BattleEvent::Hit(hit) if hit.defeat == Some(receipt.death)))
                .then_some(receipt.buff_uid)
        }).collect()
    }
}

pub(super) fn charges(
    managers: &BattleManagers,
    events: &[BattleEvent],
    parent_path: &[usize],
) -> Result<std::collections::VecDeque<QueuedOp>, DrainError> {
    let mut charges = std::collections::VecDeque::new();
    let mut targets = std::collections::HashSet::new();
    for event in events {
        let Some(hit) = dispatcher::defeating_hit::eligible_hit(managers, event) else {
            continue;
        };
        if !targets.insert(hit.target_uid) {
            continue;
        }
        for feature in managers
            .buff
            .active_features_where(&managers.hp, |act, name, _| {
                act.is_some_and(|opcode| registry::defeating_hit_charge(opcode, name).is_some())
            })
            .into_iter()
            .filter(|feature| feature.owner_uid == hit.target_uid)
        {
            let charge = feature
                .act_id()
                .and_then(|opcode| registry::defeating_hit_charge(opcode, &feature.act_type))
                .expect("filtered features declare a defeating-hit charge");
            if let Some(op) = charge(managers, &feature) {
                charges.push_back(queued_buff_act_feature_op(feature, op, event, parent_path)?);
            }
        }
    }
    Ok(charges)
}

pub(super) fn completes_receipt(
    managers: &BattleManagers,
    trigger: &SkillOpTrigger,
    op: &RuleOp,
    owner: Option<&FrameOwner>,
) -> bool {
    let (
        SkillOpTrigger::Event(event),
        Some(FrameOwner::BuffAct {
            owner_uid,
            buff_uid,
            key,
            ..
        }),
    ) = (trigger, owner)
    else {
        return false;
    };
    let Some(hit) = dispatcher::defeating_hit::eligible_hit(managers, event) else {
        return false;
    };
    if hit.target_uid != *owner_uid {
        return false;
    }
    let accepts_receipt = || {
        registry::defeating_hit_receipt(*key, hit).is_some_and(|kind| {
            event
                .subscription_kinds()
                .any(|event_kind| event_kind == kind)
        })
    };
    match op {
        RuleOp::BuffFeatureMarker(marker) => {
            (marker.target_uid == *owner_uid || marker.target_uid == hit.source_uid)
                && marker.buff_act_id == key.opcode
                && accepts_receipt()
        }
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => {
            grant.origin.domain == RuleDomain::BuffAct
                && grant.origin.key == *key
                && grant.target_uid == hit.source_uid
                && accepts_receipt()
        }
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(remove))) => {
            remove.origin.domain == RuleDomain::BuffAct
                && remove.origin.key == *key
                && remove.target_uid == hit.source_uid
                && accepts_receipt()
        }
        RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(consume))) => {
            consume.origin.key == *key
                && ChargeReceipt::for_op(managers, trigger, op)
                    .is_some_and(|receipt| receipt.buff_uid == *buff_uid)
        }
        _ => false,
    }
}
