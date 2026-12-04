use super::*;

#[test]
fn buff_incantation_settles_before_its_psychube_and_ally_cast_reactions() {
    crate::test_support::init_config();
    let ally = |uid, model_id, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    equips: vec![sonettobuf::EquipRecord {
                        equip_id: Some(1515),
                        refine_lv: Some(1),
                        ..Default::default()
                    }],
                    passive_skill: vec![431511],
                    skill_group2: vec![30730241],
                    ..ally(10, 3073, 1)
                },
                FightEntityInfo {
                    passive_skill: vec![30950143],
                    ..ally(11, 3095, 2)
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: 30730241,
    });
    cast.mode = SkillExecutionMode::Active;
    cast.target = SkillTarget::Explicit(11);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(cast)],
    )
    .unwrap();

    let grants = result.events.iter().filter_map(|event| match event {
        BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)
            if matches!(
                change.buff_id,
                4150002 | 30730211 | 30730241 | 431811 | 30950113
            ) =>
        {
            Some((change.target_uid, change.buff_id))
        }
        _ => None,
    });
    assert_eq!(
        grants.collect::<Vec<_>>(),
        [
            (10, 4150002),
            (10, 30730211),
            (10, 30730241),
            (10, 431811),
            (11, 30950113),
            (10, 30950113),
        ]
    );
    assert_eq!(managers.buff.buff_id_amount(10, 431811), 1);
}
