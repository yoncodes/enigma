use super::*;
use crate::engine::round::outcome::BattleOutcome;

#[test]
fn terminal_winner_settles_round_end_moxie_before_the_carrier_expires() {
    init_config();
    let owner = |uid: i64, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ex_point: Some(1),
        ex_point_max: Some(5),
        buffs: vec![BuffInfo {
            uid: Some(uid.abs() + 100),
            buff_id: Some(31390152),
            from_uid: Some(uid),
            duration: Some(1),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![owner(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.commit_terminal(BattleOutcome::Victory);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    run_finished_attacker_settlement(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 2);
    assert_eq!(managers.ex_point.get(-1), 1);
    assert_eq!(managers.buff.buff_id_amount(10, 31390152), 0);
}
