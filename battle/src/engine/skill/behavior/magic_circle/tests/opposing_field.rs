use super::*;
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

#[test]
fn v7_array_enemy_buffs_cover_the_living_opposing_field() {
    crate::test_support::init_config();
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 100)],
            sub_entitys: vec![entity(-2, 100)],
            sp_entitys: vec![entity(-3, 100), entity(-4, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::new(50019, "AddMagicCircle", vec![22100003]);

    for (version, expected) in [(FightVersion::V7, &[-1, -3][..]), (FightVersion::V6, &[-1])] {
        let managers =
            BattleManagers::seeded_with_catalog(pool.catalog(), &fight, version).unwrap();
        let ops = deploy_rule_ops(&behavior, 10, 1, &managers, &pool).unwrap();
        let recipients: Vec<_> = ops
            .into_iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantArray {
                    grant:
                        BuffGrantChild {
                            target_uid,
                            buff_id: 30980131,
                            ..
                        },
                    owner:
                        ArrayBuffOwner {
                            field_id: 22100003, ..
                        },
                })) => Some(target_uid),
                _ => None,
            })
            .collect();
        assert_eq!(recipients, expected);
    }
}
