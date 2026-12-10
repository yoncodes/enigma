use crate::engine::{
    event::subscription::ReactionTiming,
    skill::{behavior::classify::BehaviorKind, effect::SkillEffectSlot},
};

pub(super) fn resolve(slot: Option<&SkillEffectSlot>) -> ReactionTiming {
    match slot.map(|slot| slot.behavior.spec.kind) {
        Some(BehaviorKind::ChangePower) => ReactionTiming::AttackedSkills,
        _ => ReactionTiming::AfterSharedHit,
    }
}

#[cfg(test)]
mod tests;
