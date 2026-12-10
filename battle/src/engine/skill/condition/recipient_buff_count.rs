use crate::engine::skill::target::TargetRequest;

use super::{ParsedCondition, query, registry::AFTER_HIT_BUFF_ID_COUNT_KEY};

pub(crate) fn applies(target: &TargetRequest, conditions: &[ParsedCondition]) -> bool {
    target.code == 0
        && target.raw.is_empty()
        && query::find(conditions, &|condition| {
            AFTER_HIT_BUFF_ID_COUNT_KEY.matches(condition.opcode, &condition.type_name)
        })
        .is_some()
}
