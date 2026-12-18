use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;

#[test]
fn reads_the_configured_action_point_bonus() {
    let feature = ActiveBuffFeature {
        owner_uid: 1,
        source_uid: 1,
        buff_uid: 1,
        buff_id: 1,
        amount: 2,
        team_type: 1,
        owner_alive: true,
        act_type: "BuffAddAct".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        raw: "709#1".to_owned(),
        values: vec![709, 1],
    };

    assert_eq!(contribution(&feature), Some((BuffActKind::BuffAddAct, 2)));

    let limit = ActiveBuffFeature {
        act_type: "BuffAddActLimit".to_owned(),
        raw: "920#1".to_owned(),
        values: vec![920, 1],
        ..feature.clone()
    };
    assert_eq!(
        contribution(&limit),
        Some((BuffActKind::BuffAddActLimit, 2))
    );

    let dead = ActiveBuffFeature {
        owner_alive: false,
        ..feature
    };
    assert_eq!(contribution(&dead), None);
}

#[test]
fn team_bonus_counts_equivalent_limited_buffs_once() {
    crate::test_support::init_config();
    let unit = |uid: i64, team_type, buffs: &[i32]| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        buffs: buffs
            .iter()
            .enumerate()
            .map(|(index, buff_id)| BuffInfo {
                uid: Some(uid.abs() * 100 + index as i64),
                buff_id: Some(*buff_id),
                from_uid: Some(uid),
                duration: Some(1),
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                unit(1, 1, &[31370138, 30530303, 2137001]),
                unit(2, 1, &[31050121, 306600021, 2137001]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-3, 2, &[31050121])],
            ..Default::default()
        }),
        ..Default::default()
    });

    assert_eq!(team_bonus(&managers, 1), 3);
    assert_eq!(team_bonus(&managers, 2), 1);
}
