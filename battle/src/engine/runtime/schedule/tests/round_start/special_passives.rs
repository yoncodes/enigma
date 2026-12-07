use super::*;

#[test]
fn living_defender_special_runs_its_configured_start_heal() {
    init_config();
    let entity = |uid, team_type, current_hp, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(current_hp),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(100),
            attack: Some(1),
            ..Default::default()
        }),
        ..Default::default()
    };
    let passive = 523_004_902;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 100, Vec::new()),
                entity(-2, 2, 100, Vec::new()),
                entity(-3, 2, 100, Vec::new()),
                entity(-4, 2, 0, Vec::new()),
            ],
            sp_entitys: vec![
                entity(-7, 2, 50, vec![passive]),
                entity(-8, 2, 0, vec![passive]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    run_before_ai_round_start(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext {
                current_round: 2,
                ..Default::default()
            },
        ),
        2,
        &[],
        Some(2),
    )
    .unwrap();

    assert_eq!(managers.hp.current(-7), 59);
    assert_eq!(managers.hp.current(-8), 0);
}
