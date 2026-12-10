use super::*;
use crate::engine::skill::rule::SetupStage;

#[test]
fn sturdiness_round_interval_grants_the_extra_stack_only_with_a_living_ally() {
    init_config();
    let db = config::configs::get();
    for skill_id in [212000242, 1163855126] {
        for (completed_round, ally_hp, expected) in [
            (0, 100, 0),
            (1, 100, 0),
            (2, 0, 1),
            (2, 100, 2),
            (3, 100, 0),
            (4, 100, 2),
        ] {
            let fight = Fight {
                version: Some(FightVersion::V7.as_i32()),
                defender: Some(FightTeam {
                    entitys: vec![
                        FightEntityInfo {
                            uid: Some(-1),
                            team_type: Some(2),
                            current_hp: Some(100),
                            passive_skill: vec![skill_id],
                            ..Default::default()
                        },
                        FightEntityInfo {
                            uid: Some(-2),
                            team_type: Some(2),
                            current_hp: Some(ally_hp),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let catalog = SkillEffectCatalog::from_fight(db, &fight);
            let pool = TargetPool::from_fight(&fight);
            let mut managers = BattleManagers::seeded(&fight);
            drain::run_setup_stage_for_owners(
                BattleAccess::new(
                    &mut managers,
                    &pool,
                    &catalog,
                    &mut RoundDeterminism::default(),
                    TargetContext {
                        current_round: completed_round + 1,
                        ..Default::default()
                    },
                ),
                SetupStage::RoundTransitionStart,
                0,
                &[-1],
            )
            .unwrap();
            assert_eq!(managers.buff.buff_id_amount(-1, 302), expected);
        }
    }
}
