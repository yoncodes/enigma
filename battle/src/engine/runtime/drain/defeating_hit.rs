use crate::engine::{
    event::dispatcher,
    manager::BattleManagers,
    runtime::{record::FrameOwner, skill::SkillOpTrigger},
    skill::{buff_act::registry, rule::output::RuleOp},
};

pub(super) fn completes_receipt(
    managers: &BattleManagers,
    trigger: &SkillOpTrigger,
    op: &RuleOp,
    owner: Option<&FrameOwner>,
) -> bool {
    let (
        SkillOpTrigger::Event(event),
        RuleOp::BuffFeatureMarker {
            target_uid,
            buff_act_id,
            ..
        },
        Some(FrameOwner::BuffAct { owner_uid, key, .. }),
    ) = (trigger, op, owner)
    else {
        return false;
    };
    let Some(hit) = dispatcher::defeating_hit::eligible_hit(managers, event) else {
        return false;
    };
    target_uid == owner_uid
        && *buff_act_id == key.opcode
        && hit.target_uid == *owner_uid
        && registry::defeating_hit_receipt(*key, hit).is_some_and(|kind| {
            event
                .subscription_kinds()
                .any(|event_kind| event_kind == kind)
        })
}
