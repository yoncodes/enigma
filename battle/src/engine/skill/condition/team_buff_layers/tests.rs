use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use crate::engine::skill::condition::{conditions_fire_count, parse_conditions};

use super::*;

#[test]
fn combines_living_field_enemy_layers_before_dividing() {
    crate::test_support::init_config();
    let entity = |uid, hp, layer| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        buffs: vec![BuffInfo {
            uid: Some(uid + 100),
            buff_id: Some(4_150_001),
            layer: Some(layer),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100, 20)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(20, 100, 1), entity(21, 0, 10)],
            sp_entitys: vec![entity(22, 100, 3)],
            sub_entitys: vec![entity(23, 100, 20)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .buff
        .register_entity(&fight.defender.as_ref().unwrap().sp_entitys[0], 2);
    let conditions = parse_conditions(config::configs::get(), "667302#2#2#4150001");
    assert_eq!(
        conditions_fire_count(
            &conditions,
            10,
            &[10],
            Some(&managers),
            &pool,
            Default::default()
        ),
        2
    );
}
