use super::*;

#[test]
fn sovereign_card_waives_ap_by_card_type() {
    let managers = BattleManagers::seeded(&Fight::default());
    let catalog = crate::engine::skill::effect::catalog::SkillEffectCatalog::default();
    let mut card = CardInfo {
        uid: Some(10),
        skill_id: Some(31472131),
        card_type: Some(sonettobuf::card_info::CardType::Skill3 as i32),
        ..Default::default()
    };

    assert!(!CardMechanic.uses_action_point(&card, 10, 31472131, &managers, &catalog));
    card.card_type = None;
    assert!(CardMechanic.uses_action_point(&card, 10, 31472131, &managers, &catalog));
}

#[test]
fn hero_temp_card_consumes_action_point_while_side_special_and_lorenz_waive_it() {
    let managers = BattleManagers::seeded(&Fight::default());
    let catalog = crate::engine::skill::effect::catalog::SkillEffectCatalog::default();

    let hero_precast = CardInfo {
        uid: Some(10),
        skill_id: Some(31424123),
        temp_card: Some(true),
        card_type: Some(sonettobuf::card_info::CardType::None as i32),
        ..Default::default()
    };
    assert!(CardMechanic.uses_action_point(&hero_precast, 10, 31424123, &managers, &catalog));

    let lorenz_card = CardInfo {
        enchants: vec![sonettobuf::CardEnchant {
            enchant_id: Some(crate::engine::manager::card::EnchantedType::Lorenz as i32),
            duration: Some(1),
            ex_info: Vec::new(),
        }],
        ..hero_precast.clone()
    };
    assert!(!CardMechanic.uses_action_point(&lorenz_card, 10, 31424123, &managers, &catalog));

    let mut side_special = CardInfo {
        uid: Some(0),
        skill_id: Some(900001),
        temp_card: Some(true),
        card_type: Some(sonettobuf::card_info::CardType::None as i32),
        ..Default::default()
    };
    assert!(!CardMechanic.uses_action_point(&side_special, 0, 900001, &managers, &catalog));

    side_special.card_type = Some(sonettobuf::card_info::CardType::CardDeckUseActPoint as i32);
    assert!(CardMechanic.uses_action_point(&side_special, 0, 900001, &managers, &catalog));
}

#[test]
fn common_ultimate_uses_base_gauge_before_cost_offset() {
    crate::test_support::init_config();
    for (moxie, ready) in [(4, false), (5, true)] {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3140),
                    current_hp: Some(100),
                    ex_point: Some(moxie),
                    ex_point_max: Some(6),
                    expoint_max_add: Some(-1),
                    ex_skill: Some(31402141),
                    buffs: [31400000, 31400010]
                        .into_iter()
                        .enumerate()
                        .map(|(index, buff_id)| BuffInfo {
                            uid: Some(index as i64 + 20),
                            buff_id: Some(buff_id),
                            from_uid: Some(10),
                            ..Default::default()
                        })
                        .collect(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers.ex_point.add_max(10, 2);
        let pool = TargetPool::from_fight(&fight);
        let unit = &pool.attacker_main[0];
        assert_eq!(managers.ex_point.maximum(10), Some(7));
        assert_eq!(CardMechanic.required_ultimate_cost(&managers, unit), 5);
        assert_eq!(
            !CardMechanic
                .special_team_cards(&pool, &managers, &[])
                .is_empty(),
            ready
        );
    }
}

#[test]
fn disabled_moxie_does_not_turn_an_existing_ultimate_into_a_free_card() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(80509212),
                current_hp: Some(100),
                ex_point_max: Some(0),
                ex_skill: Some(52720331),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let unit = &pool.attacker_main[0];
    assert_eq!(managers.ex_point.maximum(10), Some(0));
    assert_eq!(CardMechanic.required_ultimate_cost(&managers, unit), 5);
    assert!(!CardMechanic.ultimate_ready(&managers, unit));
}
