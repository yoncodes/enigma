use crate::engine::manager::buff::ActiveBuffFeature;

pub(crate) fn healing_taken(feature: &ActiveBuffFeature, missing_permille: i32) -> Option<i32> {
    let [_, base, per_bucket, max_buckets, bucket_size, ..] = feature.values.as_slice() else {
        return None;
    };
    Some(base + per_bucket * (missing_permille / (*bucket_size).max(1)).min((*max_buckets).max(0)))
}
