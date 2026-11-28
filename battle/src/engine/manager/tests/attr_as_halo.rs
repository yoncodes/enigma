use super::*;
use crate::engine::entity::attr::AttrId;

#[test]
fn work_as_one_reads_current_layers_for_living_allies() {
    crate::test_support::init_config();
    let unit = |uid, team, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    for (layer, expected) in [(1, 350), (2, 700)] {
        let mut owner = unit(10, 1, 1);
        owner.buffs.push(BuffInfo {
            uid: Some(20),
            buff_id: Some(31370128),
            from_uid: Some(10),
            duration: Some(3),
            layer: Some(layer),
            ..Default::default()
        });
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![owner, unit(11, 1, 2)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![unit(-1, 2, 1)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        assert_eq!(managers.origin_attribute(10, AttrId::ExtraDmg), expected);
        assert_eq!(managers.origin_attribute(11, AttrId::ExtraDmg), expected);
        assert_eq!(managers.origin_attribute(-1, AttrId::ExtraDmg), 0);
    }
}
