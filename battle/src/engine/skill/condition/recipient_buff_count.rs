use crate::engine::skill::target::TargetRequest;

use super::{
    ParsedCondition, query,
    registry::{AFTER_HIT_BUFF_ID_COUNT_KEY, ROUND_END_AFTER_SETTLEMENT_BUFF_ID_COUNT_KEY},
};

pub(crate) fn applies(target: &TargetRequest, conditions: &[ParsedCondition]) -> bool {
    target.code == 0
        && target.raw.is_empty()
        && query::find(conditions, &|condition| {
            AFTER_HIT_BUFF_ID_COUNT_KEY.matches(condition.opcode, &condition.type_name)
        })
        .is_some()
}

pub(crate) fn applies_to_condition_target(
    target_from_condition: bool,
    conditions: &[ParsedCondition],
) -> bool {
    target_from_condition
        && query::find(conditions, &|condition| {
            ROUND_END_AFTER_SETTLEMENT_BUFF_ID_COUNT_KEY
                .matches(condition.opcode, &condition.type_name)
        })
        .is_some()
}
