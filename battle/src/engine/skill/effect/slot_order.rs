use crate::engine::{
    entity::attr::AttrId,
    event::kind::EventKind,
    skill::{
        action::SkillPhase,
        behavior::{classify::BehaviorKind, registry},
        condition::{ParsedConditionKind, none::NoneMode},
        target::{TargetRequest, request::SOURCE_TARGET_CODE},
    },
};

use super::SkillEffectSlot;

pub(super) fn bind_origin_followups(slots: &mut [SkillEffectSlot]) {
    for slot in slots.iter_mut().filter(|slot| {
        slot.behavior.spec.kind == BehaviorKind::OriginDamage
            && matches!(
                slot.behavior.args.as_slice(),
                [0, attr, _]
                    if matches!(
                        AttrId::from_raw(*attr),
                        Some(AttrId::Attack | AttrId::RealityDef)
                    )
            )
            && matches!(slot.conditions.as_slice(), [condition]
                if condition.kind == ParsedConditionKind::None(NoneMode::SkillCast))
            && slot.condition_target.code == SOURCE_TARGET_CODE
            && slot.condition_target.raw.is_empty()
            && slot.target == TargetRequest::default()
    }) {
        slot.ordered_phase = Some(SkillPhase::AdditionalDamage);
    }
}

pub(super) fn bind_after_damage_grants(slots: &mut [SkillEffectSlot]) {
    let mut follows_after_damage = false;
    for slot in slots.iter_mut() {
        if follows_after_damage && is_predicate_grant(slot) {
            slot.ordered_phase = Some(SkillPhase::AfterHit);
            continue;
        }
        follows_after_damage = slot
            .active_phases()
            .is_ok_and(|phases| phases == [SkillPhase::AfterDamage]);
    }
}

fn is_predicate_grant(slot: &SkillEffectSlot) -> bool {
    !slot.conditions.is_empty()
        && registry::find(&slot.behavior)
            .is_some_and(|definition| definition.kind == BehaviorKind::AddBuff)
        && slot
            .compiled_route
            .as_ref()
            .is_ok_and(|route| route.branches.iter().all(|branch| branch.driver.is_none()))
        && slot.compiled_subscriptions().is_ok_and(|subscriptions| {
            subscriptions
                .iter()
                .all(|subscription| subscription.event == EventKind::SkillAction)
        })
        && slot.active_phases().is_ok_and(|phases| phases.is_empty())
}
