use crate::engine::skill::condition::parse::{ParsedConditionKind, parse_i32_list};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExtraSkillKind {
    ExtraAction,
    FollowUp,
    Riposte,
    Reinforced,
    Other(i32),
}

impl ExtraSkillKind {
    pub const fn id(self) -> i32 {
        match self {
            Self::ExtraAction => 1,
            Self::FollowUp => 2,
            Self::Riposte => 3,
            Self::Reinforced => 5,
            Self::Other(value) => value,
        }
    }

    pub const fn is_extra_action(self) -> bool {
        matches!(self, Self::ExtraAction | Self::FollowUp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExtraActionConditionMode {
    ActiveAction,
    OtherAllyAction,
    TargetedActor,
    DamageAction,
    IncomingAttack,
}

pub fn skill_kind_from_is_extra(is_extra: i32) -> Option<ExtraSkillKind> {
    match is_extra {
        0 => None,
        1 => Some(ExtraSkillKind::ExtraAction),
        2 => Some(ExtraSkillKind::FollowUp),
        3 => Some(ExtraSkillKind::Riposte),
        5 => Some(ExtraSkillKind::Reinforced),
        other => Some(ExtraSkillKind::Other(other)),
    }
}

pub fn active_action(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::ExtraAction {
        mode: ExtraActionConditionMode::ActiveAction,
        kinds: parse_i32_list(args.first()?)?,
    })
}

pub fn active_action_after_damage(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw] = args else {
        return None;
    };
    (raw == "1").then(|| ParsedConditionKind::ExtraAction {
        mode: ExtraActionConditionMode::ActiveAction,
        kinds: vec![1],
    })
}

pub fn active_action_after_damage_kinds(
    _: i32,
    _: &str,
    args: &[String],
) -> Option<ParsedConditionKind> {
    let [first, second, third] = args else {
        return None;
    };
    if (first.as_str(), second.as_str(), third.as_str()) != ("1", "2", "3") {
        return None;
    }
    Some(ParsedConditionKind::ExtraAction {
        mode: ExtraActionConditionMode::ActiveAction,
        kinds: vec![1, 2, 3],
    })
}

pub fn active_action_kinds(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw] = args else {
        return None;
    };
    let kinds = match raw.as_str() {
        "1" => vec![1],
        "1,2,3" => vec![1, 2, 3],
        _ => return None,
    };
    Some(ParsedConditionKind::ExtraAction {
        mode: ExtraActionConditionMode::ActiveAction,
        kinds,
    })
}

pub fn skill_extra_type(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw] = args else {
        return None;
    };
    match raw.as_str() {
        "1" => Some(ParsedConditionKind::ExtraAction {
            mode: ExtraActionConditionMode::OtherAllyAction,
            kinds: vec![1],
        }),
        "3" => Some(targeted_actor(vec![3])),
        _ => None,
    }
}

pub fn action_skill_extra_type(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw] = args else {
        return None;
    };
    let kinds = match raw.as_str() {
        "1,2" => vec![1, 2],
        "3" => vec![3],
        "1,2,3" => vec![1, 2, 3],
        _ => return None,
    };
    Some(targeted_actor(kinds))
}

fn targeted_actor(kinds: Vec<i32>) -> ParsedConditionKind {
    ParsedConditionKind::ExtraAction {
        mode: ExtraActionConditionMode::TargetedActor,
        kinds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_extra_keeps_action_followup_and_riposte_distinct() {
        assert_eq!(skill_kind_from_is_extra(0), None);
        assert_eq!(
            skill_kind_from_is_extra(1),
            Some(ExtraSkillKind::ExtraAction)
        );
        assert_eq!(skill_kind_from_is_extra(2), Some(ExtraSkillKind::FollowUp));
        assert_eq!(skill_kind_from_is_extra(3), Some(ExtraSkillKind::Riposte));
        assert!(ExtraSkillKind::ExtraAction.is_extra_action());
        assert!(ExtraSkillKind::FollowUp.is_extra_action());
        assert!(!ExtraSkillKind::Riposte.is_extra_action());
        assert_eq!(
            skill_kind_from_is_extra(5),
            Some(ExtraSkillKind::Reinforced)
        );
    }
}
