use super::*;

pub(super) fn copy_status_ops(
    context: &mut BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let [count, status_id] = behavior.args.as_slice() else {
        return None;
    };
    let status = BuffStatus::from_id(*status_id);
    if *count <= 0 || status == BuffStatus::Unknown {
        return None;
    }

    let mut candidates = context
        .managers
        .buff
        .buffs_with_status(context.source_uid, status);
    let take = if *count == 99 {
        candidates.len()
    } else {
        usize::try_from(*count).ok()?.min(candidates.len())
    };
    let origin = super::command_origin(behavior)?;
    let rule_key = crate::engine::skill::rule::ConfiguredRuleKey::new(
        behavior.effect_id,
        behavior.slot,
        origin.key,
    );
    let mut observed_copies = (*count != 99)
        .then(|| {
            let pairs = candidates
                .iter()
                .map(|candidate| (candidate.buff_id, candidate.duration))
                .collect::<Vec<_>>();
            context.determinism.take_random_buff_copy(
                rule_key,
                context.source_uid,
                context.target_uid,
                take,
                &pairs,
            )
        })
        .flatten()
        .into_iter()
        .flatten();
    let mut observed = (*count != 99)
        .then(|| {
            let ids = candidates
                .iter()
                .map(|candidate| candidate.buff_id)
                .collect::<Vec<_>>();
            context.determinism.take_random_buff_pool(
                rule_key,
                context.source_uid,
                context.target_uid,
                take,
                &ids,
            )
        })
        .flatten()
        .into_iter()
        .flatten();
    let mut ops = Vec::with_capacity(take);
    for _ in 0..take {
        let index = if *count == 99 {
            0
        } else if let Some(picked) = observed_copies.next() {
            candidates.iter().position(|candidate| {
                candidate.buff_id == picked.buff_id
                    && picked
                        .duration
                        .is_none_or(|duration| candidate.duration == Some(duration))
            })?
        } else {
            let ids = candidates
                .iter()
                .map(|candidate| candidate.buff_id)
                .collect::<Vec<_>>();
            observed
                .next()
                .or_else(|| context.determinism.take_random_buff(&ids))
                .and_then(|buff_id| ids.iter().position(|candidate| *candidate == buff_id))
                .or_else(|| context.determinism.lua_random_index(candidates.len()))?
        };
        let copied = candidates.remove(index);
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::CopyUsingChildUid(crate::engine::manager::buff::BuffCopyGrant {
                grant: BuffGrant {
                    origin,
                    source_uid: context.source_uid,
                    target_uid: context.target_uid,
                    buff_id: copied.buff_id,
                    amount: copied.amount,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
                duration: copied.duration,
            }),
        )));
    }
    Some(ops)
}

pub(in crate::engine::skill::behavior) fn supports_status_copy(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [count, status] if *count > 0
        && BuffStatus::from_id(*status) != BuffStatus::Unknown)
}
