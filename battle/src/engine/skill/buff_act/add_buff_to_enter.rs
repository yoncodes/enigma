use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        target::TargetPool,
    },
};

use super::registry::BuffActKind;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [buff_id] | [buff_id, 2] if *buff_id > 0)
}

pub fn referenced_buff(args: &[i32]) -> Option<i32> {
    supports(args).then(|| args[0])
}

pub fn linked_buff_id(kind: Option<BuffActKind>, values: &[i32]) -> Option<i32> {
    (kind == Some(BuffActKind::AddBuffToEnter)).then(|| referenced_buff(values.get(1..)?))?
}

pub fn entry_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    entering_uid: i64,
) -> Result<Vec<RuleOp>, i32> {
    let Some(entering_team) = pool.team_type(entering_uid) else {
        return Ok(Vec::new());
    };
    if managers.hp.current(entering_uid) <= 0 {
        return Ok(Vec::new());
    }
    let mut ops = Vec::new();
    for feature in managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| {
            feature.owner_alive && super::is_kind(feature, BuffActKind::AddBuffToEnter)
        })
    {
        let act_id = feature.act_id().unwrap_or_default();
        let (buff_id, applies) = match feature.values.get(1..) {
            Some([buff_id]) if *buff_id > 0 => (*buff_id, feature.team_type != entering_team),
            Some([buff_id, 2]) if *buff_id > 0 => (*buff_id, feature.owner_uid != entering_uid),
            _ => return Err(act_id),
        };
        if !applies {
            continue;
        }
        let origin = super::feature_command_origin(&feature).ok_or(act_id)?;
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::GrantUsingChildUid(BuffGrant {
                origin,
                source_uid: feature.owner_uid,
                target_uid: entering_uid,
                buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )));
    }
    Ok(ops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    #[test]
    fn accepts_only_enemy_or_all_combatant_entry_links() {
        assert_eq!(referenced_buff(&[31280120]), Some(31280120));
        assert_eq!(referenced_buff(&[31280120, 2]), Some(31280120));
        assert_eq!(referenced_buff(&[31280120, 1]), None);
        assert_eq!(referenced_buff(&[31280120, 0]), None);
        assert_eq!(referenced_buff(&[]), None);
    }

    #[test]
    fn entry_grants_filter_by_team_scope_and_carrier_life() {
        crate::test_support::init_config();
        let entity = |uid, team, hp, buffs| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            position: Some(1),
            current_hp: Some(hp),
            attr: Some(HeroAttribute {
                hp: Some(hp.max(100)),
                ..Default::default()
            }),
            buffs,
            ..Default::default()
        };
        let enemy_carrier = BuffInfo {
            uid: Some(100),
            buff_id: Some(31570011),
            from_uid: Some(10),
            ..Default::default()
        };
        let both_carrier = BuffInfo {
            uid: Some(101),
            buff_id: Some(303901413),
            from_uid: Some(11),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    entity(10, 1, 100, vec![enemy_carrier]),
                    entity(11, 1, 100, vec![both_carrier]),
                    entity(12, 1, 100, Vec::new()),
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-2, 2, 100, Vec::new())],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);

        let grants_for = |managers: &BattleManagers, target| {
            entry_rule_ops(managers, &pool, target)
                .unwrap()
                .into_iter()
                .map(|op| match op {
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantUsingChildUid(
                        grant,
                    ))) => grant,
                    other => panic!("expected child-uid entry buff grant, got {other:?}"),
                })
                .collect::<Vec<_>>()
        };

        let defender_grants = grants_for(&managers, -2);
        assert_eq!(defender_grants.len(), 2);
        assert_eq!(defender_grants[0].source_uid, 10);
        assert_eq!(defender_grants[0].target_uid, -2);
        assert_eq!(defender_grants[0].buff_id, 31570012);
        assert_eq!(defender_grants[0].amount, None);
        assert_eq!(defender_grants[0].origin.key.opcode, 1034);
        assert_eq!(defender_grants[1].source_uid, 11);
        assert_eq!(defender_grants[1].target_uid, -2);
        assert_eq!(defender_grants[1].buff_id, 303901411);
        assert_eq!(defender_grants[1].amount, None);

        let ally_grants = grants_for(&managers, 12);
        assert_eq!(ally_grants.len(), 1);
        assert_eq!(ally_grants[0].source_uid, 11);
        assert_eq!(ally_grants[0].buff_id, 303901411);
        assert!(grants_for(&managers, 11).is_empty());

        managers.hp.lose(10, 100, 0, None);
        let after_ko = grants_for(&managers, -2);
        assert_eq!(after_ko.len(), 1);
        assert_eq!(after_ko[0].source_uid, 11);
    }
}
