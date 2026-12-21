use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffRemove, BuffRemoveSelector},
        emitter,
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

fn actor(uid: i64, attack: i32, team: i32, buffs: Vec<BuffInfo>) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(1000),
        attr: Some(HeroAttribute {
            hp: Some(1000),
            attack: Some(attack),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    }
}

#[test]
fn transfers_aggregate_base_attack_per_living_holder() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![actor(1, 2380, 1, Vec::new()), actor(5, 1000, 1, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: (2..=4)
                .map(|uid| {
                    let buffs = [12_510_012, 12_520_062]
                        .into_iter()
                        .zip([uid * 10, uid * 10 + 1])
                        .map(|(buff_id, buff_uid)| BuffInfo {
                            uid: Some(buff_uid),
                            buff_id: Some(buff_id),
                            from_uid: Some(1),
                            ..Default::default()
                        })
                        .collect();
                    actor(uid, 2215, 2, buffs)
                })
                .collect(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);

    assert_eq!(managers.origin_attribute(1, AttrId::Attack), 3043);
    assert_eq!(managers.origin_attribute(2, AttrId::Attack), 1994);
    assert_eq!(
        emitter::average_ally_flat_attack(
            &managers.emitter,
            &managers.attribute,
            &managers.buff,
            &managers.hp,
            &managers.buff.active_features(&managers.hp),
        ),
        331
    );
    managers.hp.lose(4, 1000, 0, None).unwrap();
    assert_eq!(managers.origin_attribute(1, AttrId::Attack), 2822);

    managers
        .execute_buff(BuffCommand::Remove(BuffRemove {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(835, "FixAttrAddFrom"),
            },
            target_uid: 2,
            selector: BuffRemoveSelector::Uid(20),
        }))
        .unwrap();
    assert_eq!(managers.origin_attribute(1, AttrId::Attack), 2711);
    assert_eq!(managers.origin_attribute(2, AttrId::Attack), 2105);
}
