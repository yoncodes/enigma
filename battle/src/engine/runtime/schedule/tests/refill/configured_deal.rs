use sonettobuf::effect_type_enum::EffectType;

use super::*;

#[test]
fn configured_opening_composes_the_entire_authored_hand_before_deck_counts() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ex_skill: Some(900),
                skill_group1: vec![100, 101],
                skill_group2: vec![200, 201],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let card = |id| CardInfo {
        uid: Some(10),
        skill_id: Some(id),
        ..Default::default()
    };
    let start = |hand| {
        let mut managers = BattleManagers::seeded(&fight);
        let result = run_start(
            managers.catalog(),
            BattleAccess::new(
                &mut managers,
                &pool,
                &SkillEffectCatalog::default(),
                &mut RoundDeterminism::default(),
                TargetContext {
                    current_round: 1,
                    ..Default::default()
                },
            ),
            OpeningSource::Configured(CardSetup {
                hand,
                draw_pile: Vec::new(),
                deck_num: 16,
            }),
            4,
        );
        (result, managers)
    };
    let authored = [100, 200, 200, 100, 100, 200].map(card).to_vec();
    let (result, managers) = start(authored.clone());
    let (result, _) = result.unwrap();

    let opening = result
        .frames
        .iter()
        .find(|frame| matches!(frame.owner, FrameOwner::RoundPhase(RoundPhase::OpeningDeal)))
        .unwrap();
    let projected =
        crate::engine::packet::timeline::project_test(std::slice::from_ref(opening)).unwrap();
    let effects = projected
        .iter()
        .flat_map(|step| &step.act_effect)
        .map(|effect| {
            (
                EffectType::try_from(effect.effect_type.unwrap()).unwrap(),
                effect.effect_num.unwrap_or_default(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        effects,
        [
            (EffectType::Expointchange, 1),
            (EffectType::Cardscompose, 0),
            (EffectType::Expointchange, 1),
            (EffectType::Cardscompose, 0),
            (EffectType::Carddecknum, 16),
            (EffectType::Carddecknum, 16),
        ]
    );
    assert_eq!(managers.card.opening_deal(), Some(authored.as_slice()));
    assert_eq!(managers.card.hand().len(), 4);

    let oversized = [100, 200, 100, 200, 100].map(card).to_vec();
    let (result, _) = start(oversized);
    assert!(matches!(
        result,
        Err(DrainError::ConfiguredOpeningHandTooLarge { count: 5, limit: 4 })
    ));
}
