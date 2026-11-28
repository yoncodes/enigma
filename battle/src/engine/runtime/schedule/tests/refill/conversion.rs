use super::*;

#[test]
fn dream_converts_only_the_refilled_incantation_at_its_composed_rank() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3137),
                    position: Some(1),
                    current_hp: Some(1_000),
                    skill_group1: vec![31370114, 31370115, 31370116],
                    skill_group2: vec![31370181, 31370182, 31370183],
                    buffs: vec![BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31370133),
                        from_uid: Some(10),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3095),
                    position: Some(2),
                    current_hp: Some(1_000),
                    skill_group1: vec![30950111, 30950112, 30950113],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card(10, 31370114), card(11, 30950112)],
            draw_pile: vec![card(10, 31370181); 2],
            deck_num: 2,
        }))
        .unwrap();
    let mut determinism = RoundDeterminism::default();
    run_round_refill(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut determinism,
        TargetContext::default(),
        4,
        1,
    )
    .unwrap();

    assert_eq!(
        managers
            .card
            .hand()
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![
            (Some(10), Some(31370114)),
            (Some(11), Some(30950113)),
            (Some(11), Some(30950111))
        ]
    );
    assert_eq!(
        managers.card.refilled(),
        vec![card(10, 31370181); 3].as_slice()
    );
    assert_eq!(managers.ex_point.get(11), 1);
}
