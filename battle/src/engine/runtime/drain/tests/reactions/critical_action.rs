use super::*;

#[test]
fn measure_rewards_one_completed_allied_critical_action() {
    crate::test_support::init_config();
    let measure = 30770141;
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    passive_skill: vec![measure],
                    ..entity(10, 1)
                },
                entity(20, 2),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1), entity(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    for (source_uid, target_uid, crit_count, expected) in
        [(-1, 20, 2, 0), (20, -1, 0, 0), (20, -1, 2, 1)]
    {
        run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            BattleEvent::AllyAction(ActionEvent {
                source_uid,
                target_uid,
                crit_count,
                is_attack: true,
                mode: SkillExecutionMode::Active,
                ..Default::default()
            }),
        )
        .unwrap();
        assert_eq!(managers.buff.buff_id_amount(10, measure), expected);
    }
}
