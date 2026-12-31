use super::parse::{ParsedConditionKind, parse_i32_args};

pub fn any(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    args.is_empty()
        .then_some(ParsedConditionKind::InAnyMagicCircle)
}

pub fn present(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::InMagicCircleId(parse_i32_args(args)?))
}

pub fn active(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let [raw] = args else { return None };
    let id = raw.parse().ok().filter(|id| *id > 0)?;
    Some(ParsedConditionKind::InActiveMagicCircle(id))
}

pub fn absent(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::NotInMagicCircleId(parse_i32_args(
        args,
    )?))
}

pub fn added(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::AddedMagicCircle(parse_i32_args(args)?))
}

pub fn removed(_: i32, _: &str, args: &[String]) -> Option<ParsedConditionKind> {
    Some(ParsedConditionKind::RemovedMagicCircle(parse_i32_args(
        args,
    )?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_magic_circle_conditions() {
        let present = present(542208, "InMagicCircleId", &["10,11".into()]).unwrap();
        let added = added(711039, "AddMagicCircle", &["10".into()]).unwrap();
        let removed = removed(712040, "RemoveMagicCircle", &["10".into()]).unwrap();

        assert!(matches!(present, ParsedConditionKind::InMagicCircleId(_)));
        assert!(matches!(added, ParsedConditionKind::AddedMagicCircle(_)));
        assert!(matches!(
            removed,
            ParsedConditionKind::RemovedMagicCircle(_)
        ));
    }

    #[test]
    fn in_any_magic_circle_541302_requires_no_args_and_matches_active_field() {
        use crate::engine::{
            manager::BattleManagers,
            skill::{
                condition::{conditions_match, parse::ParsedCondition},
                target::{TargetContext, TargetPool},
            },
        };
        use sonettobuf::{Fight, FightEntityInfo, FightTeam};

        assert_eq!(
            any(541302, "InMagicCircle", &[]),
            Some(ParsedConditionKind::InAnyMagicCircle)
        );
        assert_eq!(any(541302, "InMagicCircle", &["30003".into()]), None);

        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                assist_boss: Some(FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let conditions = [ParsedCondition {
            opcode: 541302,
            type_name: "InMagicCircle".into(),
            kind: ParsedConditionKind::InAnyMagicCircle,
            raw_args: Vec::new(),
        }];

        assert!(!conditions_match(
            &conditions,
            -2,
            &[-2],
            Some(&managers),
            &pool,
            TargetContext::default(),
        ));
        assert!(conditions_match(
            &conditions,
            -2,
            &[-2],
            Some(&managers),
            &pool,
            TargetContext {
                magic_circle_id: 230002,
                ..Default::default()
            },
        ));
    }
}
