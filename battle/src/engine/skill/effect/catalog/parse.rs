use super::*;
use crate::engine::skill::{behavior::registry::BehaviorConfigError, rule::route::RouteError};

pub(super) fn numeric_ids(raw: &str) -> impl Iterator<Item = i32> + '_ {
    raw.split(|character: char| !character.is_ascii_digit() && character != '-')
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse().ok())
        .filter(|id| *id > 0)
}

pub fn configured_extra_kind(skill_id: i32) -> i32 {
    crate::catalog::BattleCatalog::global()
        .skill_extra_kind(skill_id)
        .unwrap_or_else(|| {
            panic!("missing skill_effect metadata for skill {skill_id} (extra kind)")
        })
}

pub fn configured_is_big_skill(skill_id: i32) -> bool {
    crate::catalog::BattleCatalog::global().skill_is_big(skill_id)
}

pub fn configured_is_attack(skill_id: i32) -> bool {
    crate::catalog::BattleCatalog::global().skill_is_attack(skill_id)
}

pub(super) fn rule_issue(db: &GameDB, effect_id: i32, slot: u8, raw: &str) -> RuleIssue {
    let opcode = parse_parts(raw)
        .first()
        .and_then(|value| value.parse::<i32>().ok());
    let behavior = opcode.and_then(|opcode| db.skill_behavior.get(opcode));
    let type_name = behavior.map(|row| row.r#type.clone());
    let reason = match (opcode, behavior) {
        (None, _) => RuleIssueReason::MalformedBehavior,
        (Some(_), None) => RuleIssueReason::MissingBehavior,
        (Some(opcode), Some(row))
            if BehaviorSpec::new(opcode, row.r#type.clone()).kind == BehaviorKind::Unknown =>
        {
            RuleIssueReason::UnsupportedBehavior
        }
        _ => RuleIssueReason::MalformedBehavior,
    };

    RuleIssue {
        effect_id,
        slot,
        opcode,
        type_name,
        raw: raw.to_owned(),
        reason,
    }
}

pub(super) fn target_issue(
    effect_id: i32,
    slot: u8,
    raw: String,
    opcode: Option<i32>,
    type_name: Option<String>,
) -> RuleIssue {
    RuleIssue {
        effect_id,
        slot,
        opcode,
        type_name,
        raw,
        reason: RuleIssueReason::MalformedTarget,
    }
}

/// Returns the process-wide catalog used by config-backed tests and tools.
pub fn global() -> &'static SkillEffectCatalog {
    use std::sync::OnceLock;
    static CATALOG: OnceLock<SkillEffectCatalog> = OnceLock::new();
    CATALOG.get_or_init(|| {
        SkillEffectCatalog::from_game_db(crate::catalog::BattleCatalog::global().game_data())
    })
}

pub(super) struct RawSlot<'a> {
    pub(super) behavior: &'a str,
    pub(super) target: &'a str,
    pub(super) condition: &'a str,
    pub(super) condition_target: &'a str,
    pub(super) logic_target: &'a str,
    pub(super) limit: i32,
    pub(super) round_limit: i32,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum SlotParseError {
    Behavior,
    BehaviorConfig(BehaviorConfigError),
    StandaloneCondition {
        condition: DefinitionKey,
        required: DefinitionKey,
    },
    UnsupportedCondition {
        condition: DefinitionKey,
        reason: RuleIssueReason,
    },
    Target {
        raw: String,
        opcode: i32,
        type_name: String,
    },
}

#[cfg(test)]
pub(super) fn parse_slot(db: &GameDB, raw: RawSlot<'_>) -> Result<SkillEffectSlot, SlotParseError> {
    parse_slot_with_passive(db, raw, false)
}

pub(super) fn parse_slot_with_passive(
    db: &GameDB,
    raw: RawSlot<'_>,
    is_passive: bool,
) -> Result<SkillEffectSlot, SlotParseError> {
    let RawSlot {
        behavior,
        target,
        condition,
        condition_target,
        logic_target,
        limit,
        round_limit,
    } = raw;
    let mut behavior_values = parse_parts(behavior);
    let opcode = behavior_values
        .first()
        .ok_or(SlotParseError::Behavior)?
        .parse()
        .map_err(|_| SlotParseError::Behavior)?;
    behavior_values.remove(0);
    let behavior_row = db
        .skill_behavior
        .get(opcode)
        .ok_or(SlotParseError::Behavior)?;
    let spec = BehaviorSpec::new(opcode, behavior_row.r#type.clone());

    if spec.kind == BehaviorKind::Unknown {
        return Err(SlotParseError::Behavior);
    }

    let mut behavior_args = Vec::new();
    let mut has_registered_syntax = false;
    for value in &behavior_values {
        if let Ok(value) = value.parse() {
            behavior_args.push(value);
        } else if !value.contains(',')
            || value
                .split(',')
                .any(|part| part.trim().parse::<i32>().is_err())
        {
            has_registered_syntax = true;
        }
    }

    let behavior = ParsedBehavior::from_spec(spec, behavior_args, behavior_values);
    let target_error = |raw: &str| SlotParseError::Target {
        raw: raw.to_owned(),
        opcode: behavior.spec.key.opcode,
        type_name: behavior.spec.key.type_name.to_owned(),
    };
    let definition = crate::engine::skill::behavior::registry::find(&behavior)
        .ok_or(SlotParseError::Behavior)?;
    if !definition.supports_argument_cells(&behavior) {
        return Err(SlotParseError::Behavior);
    }
    if definition
        .supports
        .is_some_and(|supports| !supports(&behavior))
        || (has_registered_syntax && definition.supports.is_none())
    {
        return Err(if (definition.unsupported_args)(&behavior) {
            SlotParseError::BehaviorConfig(BehaviorConfigError::Unsupported)
        } else {
            SlotParseError::Behavior
        });
    }
    (definition.validate_config)(db, &behavior).map_err(SlotParseError::BehaviorConfig)?;

    let conditions = parse_conditions(db, condition);
    let round_limit = crate::engine::skill::condition::registry::round_limit::effective_round_limit(
        round_limit,
        &conditions,
    );
    let compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile_configured(
        db,
        &conditions,
        &behavior,
        is_passive,
    );
    if let Err(RouteError::StandaloneConditionRequired {
        condition,
        required,
        ..
    }) = &compiled_route
    {
        return Err(SlotParseError::StandaloneCondition {
            condition: *condition,
            required: *required,
        });
    }
    if let Err(RouteError::MissingConditionDriver { condition, event }) = &compiled_route {
        return Err(SlotParseError::UnsupportedCondition {
            condition: *condition,
            reason: RuleIssueReason::MissingConditionDriver {
                condition: *condition,
                event: *event,
            },
        });
    }
    if let Err(RouteError::UnsupportedConditionBehavior {
        condition,
        required,
    }) = &compiled_route
    {
        return Err(SlotParseError::UnsupportedCondition {
            condition: *condition,
            reason: RuleIssueReason::UnsupportedConditionBehavior {
                condition: *condition,
                required,
            },
        });
    }
    let parsed_condition_target =
        parse_target(condition_target).ok_or_else(|| target_error(condition_target))?;
    if !crate::engine::skill::target::is_supported_target(&parsed_condition_target) {
        return Err(target_error(condition_target));
    }
    let parsed_target = parse_target(target).ok_or_else(|| target_error(target))?;
    if crate::engine::skill::condition::buff::reads_one_holder(&conditions) {
        let self_only = parsed_condition_target.code
            == crate::engine::skill::target::request::SOURCE_TARGET_CODE;
        let hit_recipient = parsed_condition_target.code == 0
            && parsed_target.code == 999
            && parsed_target.raw.is_empty()
            && definition.key == crate::engine::skill::behavior::registry::ATTR_FIX_KEY
            && crate::engine::skill::condition::buff::reads_hit_recipient_layers(&conditions);
        if !parsed_condition_target.raw.is_empty() || !(self_only || hit_recipient) {
            return Err(target_error(condition_target));
        }
    }
    if let [condition] = conditions.as_slice()
        && let ParsedConditionKind::AccTeamEnemyBuffLayers { type_id, .. } = condition.kind
    {
        if parsed_condition_target.code != 206 || !parsed_condition_target.raw.is_empty() {
            return Err(target_error(condition_target));
        }
        if db.skill_bufftype.get(type_id).is_none() {
            return Err(SlotParseError::BehaviorConfig(
                BehaviorConfigError::Unsupported,
            ));
        }
        if parsed_target.code != crate::engine::skill::target::request::SOURCE_TARGET_CODE
            || !parsed_target.raw.is_empty()
        {
            return Err(target_error(target));
        }
    }
    if parsed_target.code != 999
        && !crate::engine::skill::target::is_supported_target(&parsed_target)
    {
        return Err(target_error(target));
    }
    let target_from_condition = parsed_target.code == 999;
    let target = match parsed_target {
        target if target.code == 999 && parsed_condition_target.code != 0 => {
            parsed_condition_target.clone()
        }
        target if target.code == 999 => {
            let target = parse_target(logic_target).ok_or_else(|| target_error(logic_target))?;
            if !crate::engine::skill::target::is_supported_target(&target) {
                return Err(target_error(logic_target));
            }
            target
        }
        target => target,
    };

    let slot = SkillEffectSlot {
        behavior,
        conditions,
        compiled_route,
        condition_target: parsed_condition_target,
        target,
        target_from_condition,
        delegated_reward_phase: None,
        ordered_phase: None,
        limit,
        round_limit,
    };
    (definition.validate_slot)(&slot, condition).map_err(SlotParseError::BehaviorConfig)?;
    Ok(slot)
}

pub(super) fn parse_target(raw: &str) -> Option<TargetRequest> {
    if raw.trim().is_empty() {
        return Some(TargetRequest::default());
    }
    let mut values = raw
        .split('#')
        .map(str::trim)
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let code = values.remove(0);
    Some(TargetRequest { code, raw: values })
}

#[cfg(test)]
pub(super) fn parse_i32_list(raw: &str) -> Vec<i32> {
    parse_parts(raw)
        .into_iter()
        .filter_map(|part| part.parse().ok())
        .collect()
}

fn parse_parts(raw: &str) -> Vec<String> {
    raw.split('#').map(str::trim).map(str::to_owned).collect()
}

pub(super) fn monster_model_skills(db: &GameDB, model_id: i32) -> Vec<i32> {
    let Some(monster) = db.monster.get(model_id) else {
        return Vec::new();
    };
    let Some(template) = db.monster_skill_template.get(monster.skill_template) else {
        return Vec::new();
    };
    let mut skills = crate::engine::entity::skill::parse_skill_group(&template.active_skill, 1);
    skills.extend(crate::engine::entity::skill::parse_skill_group(
        &template.active_skill,
        2,
    ));
    skills.extend(
        crate::engine::entity::skill::split_ids(&template.passive_skill)
            .into_iter()
            .take(monster.passive_skill_count.max(0) as usize),
    );
    skills.extend(crate::engine::entity::skill::split_ids(
        &monster.passive_skills_ex,
    ));
    skills.extend(db.toughness_passive_skills(monster.toughness_skill));
    skills.extend(
        template
            .unique_skill
            .split('#')
            .next()
            .and_then(|value| value.parse::<i32>().ok()),
    );
    skills.retain(|skill_id| *skill_id > 0 && db.skill.get(*skill_id).is_some());
    skills
}

pub(crate) fn has_configured_behaviors(row: &config::skill_effect::SkillEffect) -> bool {
    row_slots(row)
        .iter()
        .any(|(behavior, ..)| !behavior.trim().is_empty())
}

pub(super) fn row_slots(
    row: &config::skill_effect::SkillEffect,
) -> [(&str, &str, &str, &str, i32, i32); 20] {
    [
        (
            &row.behavior1,
            &row.behavior_target1,
            &row.condition1,
            &row.condition_target1,
            row.limit1,
            row.round_limit1,
        ),
        (
            &row.behavior2,
            &row.behavior_target2,
            &row.condition2,
            &row.condition_target2,
            row.limit2,
            row.round_limit2,
        ),
        (
            &row.behavior3,
            &row.behavior_target3,
            &row.condition3,
            &row.condition_target3,
            row.limit3,
            row.round_limit3,
        ),
        (
            &row.behavior4,
            &row.behavior_target4,
            &row.condition4,
            &row.condition_target4,
            row.limit4,
            row.round_limit4,
        ),
        (
            &row.behavior5,
            &row.behavior_target5,
            &row.condition5,
            &row.condition_target5,
            row.limit5,
            row.round_limit5,
        ),
        (
            &row.behavior6,
            &row.behavior_target6,
            &row.condition6,
            &row.condition_target6,
            row.limit6,
            row.round_limit6,
        ),
        (
            &row.behavior7,
            &row.behavior_target7,
            &row.condition7,
            &row.condition_target7,
            row.limit7,
            row.round_limit7,
        ),
        (
            &row.behavior8,
            &row.behavior_target8,
            &row.condition8,
            &row.condition_target8,
            row.limit8,
            row.round_limit8,
        ),
        (
            &row.behavior9,
            &row.behavior_target9,
            &row.condition9,
            &row.condition_target9,
            row.limit9,
            row.round_limit9,
        ),
        (
            &row.behavior10,
            &row.behavior_target10,
            &row.condition10,
            &row.condition_target10,
            row.limit10,
            row.round_limit10,
        ),
        (
            &row.behavior11,
            &row.behavior_target11,
            &row.condition11,
            &row.condition_target11,
            row.limit11,
            row.round_limit11,
        ),
        (
            &row.behavior12,
            &row.behavior_target12,
            &row.condition12,
            &row.condition_target12,
            row.limit12,
            row.round_limit12,
        ),
        (
            &row.behavior13,
            &row.behavior_target13,
            &row.condition13,
            &row.condition_target13,
            row.limit13,
            row.round_limit13,
        ),
        (
            &row.behavior14,
            &row.behavior_target14,
            &row.condition14,
            &row.condition_target14,
            row.limit14,
            row.round_limit14,
        ),
        (
            &row.behavior15,
            &row.behavior_target15,
            &row.condition15,
            &row.condition_target15,
            row.limit15,
            row.round_limit15,
        ),
        (
            &row.behavior16,
            &row.behavior_target16,
            &row.condition16,
            &row.condition_target16,
            row.limit16,
            row.round_limit16,
        ),
        (
            &row.behavior17,
            &row.behavior_target17,
            &row.condition17,
            &row.condition_target17,
            row.limit17,
            row.round_limit17,
        ),
        (
            &row.behavior18,
            &row.behavior_target18,
            &row.condition18,
            &row.condition_target18,
            row.limit18,
            row.round_limit18,
        ),
        (
            &row.behavior19,
            &row.behavior_target19,
            &row.condition19,
            &row.condition_target19,
            row.limit19,
            row.round_limit19,
        ),
        (
            &row.behavior20,
            &row.behavior_target20,
            &row.condition20,
            &row.condition_target20,
            row.limit20,
            row.round_limit20,
        ),
    ]
}
