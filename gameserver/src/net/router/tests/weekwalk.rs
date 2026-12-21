use super::*;
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

mod v1_battle;
mod v1_rpc;
mod v2;

fn victory_runtime(battle_id: i32) -> ::battle::Battle {
    let wave = i32::try_from(
        configs::get()
            .battle
            .get(battle_id)
            .unwrap()
            .monster_group_ids
            .split('#')
            .count(),
    )
    .unwrap();
    ::battle::tooling::unstarted_battle(
        ::battle::catalog::BattleCatalog::new(configs::get()),
        Fight {
            version: Some(6),
            battle_id: Some(battle_id),
            cur_round: Some(1),
            cur_wave: Some(wave),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap()
}
