use crate::engine::{
    manager::{BattleManagers, ex_point::ExPointKind},
    skill::target::TargetEntity,
};

fn career_filter(args: &[i32]) -> Option<Option<i32>> {
    if args.is_empty() {
        return Some(None);
    }
    if let [career] = args
        && (1..=6).contains(career)
    {
        return Some(Some(*career));
    }
    None
}

pub(super) fn supports(args: &[i32]) -> bool {
    career_filter(args).is_some()
}

pub(super) fn select(
    args: &[i32],
    allies: &[TargetEntity],
    source_uid: i64,
    managers: Option<&BattleManagers>,
) -> Vec<i64> {
    let Some(career) = career_filter(args) else {
        return Vec::new();
    };
    allies
        .iter()
        .filter(|entity| {
            entity.current_hp > 0
                && career
                    .is_none_or(|required| entity.uid != source_uid && entity.has_career(required))
                && managers.is_none_or(|managers| {
                    managers.ex_point.kind(entity.uid) == ExPointKind::Common.as_wire()
                })
        })
        .min_by_key(|entity| {
            (
                managers.map_or(entity.ex_point, |managers| {
                    managers.ex_point.get(entity.uid)
                }),
                entity.position,
                entity.uid,
            )
        })
        .map(|entity| entity.uid)
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::skill::target::{
        request::TargetRequest, resolve::rule::is_supported_target,
    };

    fn ally(uid: i64, position: i32, career: i32, ex_point: i32) -> TargetEntity {
        let mut entity = TargetEntity::default();
        entity.uid = uid;
        entity.position = position;
        entity.career = career;
        entity.careers = vec![career];
        entity.current_hp = 100;
        entity.max_hp = 100;
        entity.ex_point = ex_point;
        entity
    }

    #[test]
    fn career_filtered_lowest_moxie_excludes_source_and_non_matching_afflatus() {
        let allies = vec![
            ally(10, 1, 5, 0), // Spirit ally with 0 Moxie
            ally(11, 2, 3, 0), // Source (Plant) with 0 Moxie after ultimate
            ally(12, 3, 3, 4), // Plant ally with 4 Moxie
            ally(13, 4, 3, 2), // Plant ally with 2 Moxie
        ];
        assert_eq!(select(&[3], &allies, 11, None), vec![13]);
        assert_eq!(select(&[], &allies, 11, None), vec![10]);
        assert!(is_supported_target(&TargetRequest {
            code: 111,
            raw: Vec::new(),
        }));
        assert!(is_supported_target(&TargetRequest {
            code: 111,
            raw: vec![3],
        }));
        assert!(!is_supported_target(&TargetRequest {
            code: 111,
            raw: vec![99],
        }));
    }
}
