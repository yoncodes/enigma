//! 847 follows the kind of healing received. A carrier can hold one term for
//! each source, including opposite signs on the same recipient.
use crate::engine::manager::buff::ActiveBuffFeature;

#[derive(Clone, Copy)]
#[repr(i32)]
pub(crate) enum CureSource {
    Skill = 1,
    Status = 2,
}

pub(super) fn supports(args: &[i32]) -> bool {
    matches!(args, [1 | 2, rate] if *rate != 0)
}

pub(crate) fn correction(feature: &ActiveBuffFeature, source: CureSource) -> i32 {
    match feature.values.as_slice() {
        [_, kind, rate] if *kind == source as i32 => rate.saturating_mul(feature.amount.max(0)),
        _ => 0,
    }
}
