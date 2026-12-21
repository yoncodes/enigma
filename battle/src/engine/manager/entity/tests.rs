use super::*;

use sonettobuf::FightTeam;

use crate::engine::skill::rule::{DefinitionKey, RuleDomain};

mod roster_and_reserves;
mod summons_and_transform;

fn catalog() -> crate::catalog::BattleCatalog {
    crate::catalog::BattleCatalog::new(crate::test_support::game_data())
}

fn summon_fixture() -> (Fight, EntityCommand) {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(9_000_261),
        episode_id: Some(90_002_601),
        defender: Some(FightTeam {
            sp_entitys: vec![FightEntityInfo {
                uid: Some(-7),
                model_id: Some(900_026_101),
                team_type: Some(2),
                position: Some(SPECIAL_POSITION),
                current_hp: Some(100),
                passive_skill: vec![523_004_901, 523_004_902, 370_003_002, 370_003_012],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let summon = EntityCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60008, "Summon"),
        },
        source_uid: -7,
        target_uid: -7,
        operation: EntityOperation::SummonCombatant {
            model_id: 900_026_102,
            position: 1,
        },
    };
    (fight, summon)
}
