use crate::engine::skill::condition::parse::{
    ActiveUseScope, ConditionCompare, ParsedCondition, ParsedConditionKind, first_i32,
    parse_i32_list,
};

pub fn active_use(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ActiveUseSkill {
        slot: first_i32(args)?,
        scope: ActiveUseScope::Action,
    })
}

pub(super) fn bind_tagged_incantation(conditions: &mut [ParsedCondition]) {
    use super::registry::{CAST_BATTLE_TAG_KEY, IMMEDIATE_ACTIVE_USE_KEY};

    if !conditions.iter().any(|condition| {
        CAST_BATTLE_TAG_KEY.matches(condition.opcode, &condition.type_name)
            && matches!(condition.kind, ParsedConditionKind::TargetBattleTag(_))
    }) {
        return;
    }
    for condition in conditions {
        if IMMEDIATE_ACTIVE_USE_KEY.matches(condition.opcode, &condition.type_name)
            && let ParsedConditionKind::ActiveUseSkill { scope, .. } = &mut condition.kind
        {
            *scope = ActiveUseScope::Incantation;
        }
    }
}

pub fn active_ally_use(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ActiveAllyUseSkill {
        slot: first_i32(args)?,
    })
}

pub fn active_source_use(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ActiveUseSkillBySource {
        slot: first_i32(args)?,
    })
}

pub fn use_skill(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::UseSkillRank(parse_i32_list(
        args.first()?,
    )?))
}

pub fn incantation_rank(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw_rank] = args else {
        return None;
    };
    let rank = raw_rank.parse().ok()?;
    matches!(rank, 2 | 3).then_some(ParsedConditionKind::UseSkillRank(vec![rank]))
}

pub fn after_damage_incantation_rank(
    _: i32,
    _: &str,
    args: &[String],
) -> Option<ParsedConditionKind> {
    let [raw_rank] = args else {
        return None;
    };
    let rank = raw_rank.parse().ok()?;
    matches!(rank, 1..=3).then_some(ParsedConditionKind::UseSkillRank(vec![rank]))
}

pub fn received_incantation_rank(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw_rank] = args else {
        return None;
    };
    let rank = raw_rank.parse().ok()?;
    matches!(rank, 1..=3).then_some(ParsedConditionKind::ReceivedSkillRank(vec![rank]))
}

pub fn hurt_skill(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty().then_some(ParsedConditionKind::UseHurtSkill)
}

pub fn attack_target_buff_group(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [group_id] = args else {
        return None;
    };
    let group_id = group_id.parse().ok()?;
    (group_id > 0).then_some(ParsedConditionKind::ActiveAttackTargetBuffGroup { group_id })
}

pub(crate) fn include_assist_caster(
    casters: &mut Vec<i64>,
    selector: &crate::engine::skill::target::TargetRequest,
    conditions: &[super::ParsedCondition],
    pool: &crate::engine::skill::target::TargetPool,
    owner_uid: i64,
) {
    use crate::engine::skill::target::request::MAIN_ALLIES_TARGET_CODE;

    if selector.code == MAIN_ALLIES_TARGET_CODE
        && super::query::find(conditions, &|condition| {
            matches!(
                condition.kind,
                ParsedConditionKind::ActiveAttackTargetBuffGroup { .. }
            )
        })
        .is_some()
    {
        casters.extend(pool.assist_boss(owner_uid));
    }
}

pub fn device_cast(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty().then_some(ParsedConditionKind::DeviceCast)
}

pub fn device_hurt_skill(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty()
        .then_some(ParsedConditionKind::UseDeviceSkill)
}

pub fn qte_skill(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty()
        .then_some(ParsedConditionKind::ActiveUseQteSkill)
}

pub fn skill_id(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ActiveSkillId(parse_i32_list(
        args.first()?,
    )?))
}

pub fn can_use_skill(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::CanUseSkill(parse_i32_list(
        args.first()?,
    )?))
}

pub fn specific_skill(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let (group, rank) = match args {
        [group] if matches!(group.parse::<i32>().ok(), Some(3 | 4)) => (group.parse().ok()?, 0),
        [group, rank] => (group.parse().ok()?, rank.parse().ok()?),
        _ => return None,
    };
    matches!(
        (group, rank),
        (0, 2 | 3) | (1, 0 | 2 | 3) | (2, 0 | 2 | 3) | (3, 0 | 1 | 3) | (4, 0..=3) | (5, 0..=3)
    )
    .then_some(ParsedConditionKind::SpecificSkill { group, rank })
}

pub fn received_specific_skill(
    opcode: i32,
    type_name: &str,
    args: &[String],
) -> Option<ParsedConditionKind> {
    let ParsedConditionKind::SpecificSkill { group, rank } =
        specific_skill(opcode, type_name, args)?
    else {
        return None;
    };
    Some(ParsedConditionKind::ReceivedSpecificSkill { group, rank })
}

pub fn skill_type(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ActiveSkillType(first_i32(args)?))
}

pub fn completed_attack_type(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [kind] = args else {
        return None;
    };
    let kind = kind.parse().ok()?;
    matches!(kind, 1 | 2).then_some(ParsedConditionKind::DamageTargetCountKind(kind))
}

pub fn effect_tag(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ActiveSkillEffectTag(parse_i32_list(
        args.first()?,
    )?))
}

pub fn effect_tags(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let mut tags = Vec::new();
    for arg in args {
        tags.extend(parse_i32_list(arg)?);
    }
    (!tags.is_empty()).then_some(ParsedConditionKind::ActiveSkillEffectTag(tags))
}

pub fn strict_effect_tags(opcode: i32, name: &str, args: &[String]) -> Option<ParsedConditionKind> {
    if args
        .iter()
        .flat_map(|arg| arg.split([',', '，']))
        .any(|tag| tag.trim().is_empty())
    {
        return None;
    }
    effect_tags(opcode, name, args)
}

pub fn single_effect_tag(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw] = args else {
        return None;
    };
    let tag = raw.parse().ok()?;
    (1..=6)
        .contains(&tag)
        .then_some(ParsedConditionKind::ActiveSkillEffectTag(vec![tag]))
}

pub fn rank(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ActiveSkillRank {
        compare: ConditionCompare::Equal,
        ranks: parse_i32_list(args.first()?)?,
    })
}

pub fn judged_rank(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [rank] = args else {
        return None;
    };
    let rank = rank.parse().ok()?;
    (1..=3)
        .contains(&rank)
        .then_some(ParsedConditionKind::JudgedSkillRank {
            compare: ConditionCompare::Equal,
            ranks: vec![rank],
        })
}

#[cfg(test)]
mod tests;
