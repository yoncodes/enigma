use crate::engine::manager::buff::ActiveBuffFeature;

pub(crate) fn healing_taken(feature: &ActiveBuffFeature, _missing_permille: i32) -> Option<i32> {
    feature.values.get(1).map(|value| value.saturating_neg())
}
