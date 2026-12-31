use super::*;

#[test]
fn draw_add_temp_compose_and_dissolve_update_hand_state() {
    let mut cards =
        CardManager::with_draw_pile(vec![card(10, 100)], vec![card(11, 200), card(12, 300)]);

    assert_eq!(cards.draw(1)[0].uid, Some(11));
    assert_eq!(cards.hand().len(), 2);
    assert_eq!(cards.draw_pile().len(), 1);

    let temp = cards.add_temp_card(999);
    assert_eq!(temp.temp_card, Some(true));
    assert_eq!(cards.generated().len(), 1);

    let composed = cards.compose(&[0, 1], card(13, 400)).unwrap();
    assert_eq!(composed.skill_id, Some(400));
    assert_eq!(cards.hand().len(), 2);

    let removed = cards.dissolve(0, Some(card(14, 500))).unwrap();
    assert_eq!(removed.skill_id, Some(999));
    assert_eq!(cards.hand().last().unwrap().skill_id, Some(500));
}

#[test]
fn change_to_temp_replaces_card_in_place() {
    let mut cards = CardManager::new(vec![card(10, 100)]);

    let changed = cards.change_to_temp_card(0, 777).unwrap();

    assert_eq!(changed.skill_id, Some(777));
    assert_eq!(cards.hand()[0].uid, Some(0));
    assert_eq!(cards.hand()[0].temp_card, Some(true));
}

#[test]
fn refill_composes_adjacent_cards_and_reports_the_moxie_owner() {
    let mut cards = CardManager::new(vec![card(10, 100)]);
    cards.rank_up.insert((10, 100), 101);

    let mut draws = vec![card(10, 100), card(11, 200)].into_iter();
    let refill = cards.refill_to(3, || draws.next());

    assert_eq!(refill.drawn.len(), 2);
    assert_eq!(refill.composed_owners, vec![10]);
    assert_eq!(cards.hand()[0].skill_id, Some(101));
    assert_eq!(cards.hand()[0].temp_card, Some(false));
    assert_eq!(cards.hand()[0].energy, Some(0));
    assert_eq!(cards.hand()[1], card(11, 200));
}

#[test]
fn removing_an_owner_composes_the_new_ai_queue_neighbors() {
    let mut manager = CardManager::default();
    manager.rank_up.insert((10, 100), 101);
    manager.set_ai_queue(vec![card(10, 100), card(11, 200), card(10, 100)]);

    let composed = manager.remove_ai_owner_cards(11, &[]);

    assert_eq!(composed, Some(vec![10]));
    assert_eq!(manager.remove_ai_owner_cards(11, &[]), None);
    assert_eq!(manager.ai_hand()[0].skill_id, Some(101));
    assert_eq!(manager.ai_hand()[0].temp_card, Some(false));
    assert_eq!(manager.ai_hand()[0].energy, Some(0));
    assert_eq!(
        manager
            .ai_queue()
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![
            (Some(10), Some(100)),
            (Some(11), Some(200)),
            (Some(10), Some(100))
        ],
        "committed ai_queue must remain intact after REMOVEENTITYCARDS cleanup"
    );
}

#[test]
fn removing_a_player_owner_clears_player_cards_without_touching_ai() {
    crate::test_support::init_config();
    let precast = selected_precast_card(10, 3092, 301);
    let authored = CardInfo {
        temp_card: Some(false),
        ..precast.clone()
    };
    let mut manager = CardManager::default();
    manager.reset(
        vec![card(10, 100), card(11, 200)],
        vec![
            card(10, 300),
            authored.clone(),
            card(12, 400),
            card(12, 401),
            card(10, 31446062),
        ],
        4,
    );
    assert!(manager.deal_opening_cards(&[card(10, 300), card(12, 400)], 2));
    manager
        .execute_command(CardCommand::AddSelectedPrecast(CardAddPrecast {
            origin: CARD_PLAY_ORIGIN,
            card: precast,
        }))
        .unwrap();
    manager.begin_round();
    assert_eq!(manager.expire_temporary().len(), 1);
    assert_eq!(
        manager
            .draw_pile()
            .iter()
            .filter(|card| card.skill_id == Some(301))
            .collect::<Vec<_>>(),
        vec![&authored, &authored]
    );
    assert_eq!(manager.deck_num(), 2);
    manager.set_team_cards(vec![card(10, 500), card(13, 600)]);
    manager.set_ai_queue(vec![card(-1, 700)]);
    manager.add_temp_card_for(10, 800, None, 0, 1);

    assert_eq!(manager.remove_owner_cards(10, 1, &[]), Some(Vec::new()));
    assert!(manager.hand().iter().all(|card| card.uid != Some(10)));
    assert!(manager.draw_pile().iter().all(|card| card.uid != Some(10)));
    assert!(manager.generated().iter().all(|card| card.uid != Some(10)));
    assert!(manager.team_cards().iter().all(|card| card.uid != Some(10)));
    assert_eq!(manager.ai_queue(), &[card(-1, 700)]);
    assert_eq!(manager.remove_owner_cards(10, 1, &[]), None);
    assert_eq!(manager.deck_num(), 1);
    assert!(manager.deal_opening_cards(&[card(12, 401)], 1));
    assert_eq!(manager.recycle_draw_pile(), Some(2));
}

#[test]
fn reset_preserves_the_attached_catalog() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let mut manager = CardManager::default();
    manager.set_catalog(catalog);

    manager.reset(vec![card(10, 100)], vec![card(11, 200)], 2);

    assert_eq!(manager.deck.attached_catalog(), Some(catalog));
}

#[test]
fn redeal_eligibility_fails_closed_without_complete_catalog_identity() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let normal = card(10, 100);
    let missing_skill = CardInfo {
        uid: Some(10),
        ..Default::default()
    };

    assert!(!is_redealable(&normal, None));
    assert!(!is_redealable(&missing_skill, Some(catalog)));
    assert!(is_redealable(&normal, Some(catalog)));
}

#[test]
fn observed_redeal_result_resolves_legal_base_rank_draws() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let mut manager = CardManager::with_draw_pile(
        vec![card(10, 31340112), card(20, 31270121)],
        vec![card(20, 31270121), card(10, 31340111)],
    );
    manager.set_catalog(catalog);
    manager.rank_up.insert((20, 31270121), 31270122);
    manager.rank_up.insert((10, 31340111), 31340112);

    let draws = manager
        .observed_redeal_draws(&[card(20, 31270122), card(10, 31340111)], &[])
        .unwrap();

    assert_eq!(draws, vec![card(20, 31270121), card(10, 31340111)]);
}

#[test]
fn observed_redeal_validates_a_legal_draw_before_basic_coverage() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let first = card(10, 31340111);
    let missing = card(10, 31340121);
    let mut manager = CardManager::with_draw_pile(vec![first.clone(); 2], vec![first.clone()]);
    manager.set_catalog(catalog);
    let basics = [first.clone(), missing.clone()];

    let observed = [first.clone(), missing.clone()];
    assert!(manager.observed_redeal_draws(&observed, &[]).is_err());
    let draws = manager.observed_redeal_draws(&observed, &basics).unwrap();
    assert_eq!(draws, vec![first.clone(); 2]);
    let oversize_hand = vec![first.clone(); 40];
    let mut oversize = CardManager::with_draw_pile(oversize_hand.clone(), basics.to_vec());
    oversize.set_catalog(catalog);
    assert!(
        oversize
            .observed_redeal_draws(&oversize_hand, &basics)
            .is_err()
    );
    assert!(
        manager
            .observed_redeal_draws(&[missing.clone(), missing], &basics)
            .is_err()
    );
}

#[test]
fn observed_redeal_uses_the_live_rank_projection_for_upgraded_draws() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let base = card(10, 31340111);
    let rank_two = card(10, 31340112);
    let rank_three = card(10, 31340113);
    let other = card(10, 31340121);
    let mut manager = CardManager::with_draw_pile(
        vec![rank_three.clone(), base.clone()],
        vec![rank_two.clone(), base.clone()],
    );
    manager.set_catalog(catalog);
    manager.rank_up.insert((10, 31340111), 31340112);
    manager.rank_up.insert((10, 31340112), 31340113);

    let basics = [base.clone(), other.clone()];
    let mut draws = manager
        .observed_redeal_draws(&[rank_three, other], &basics)
        .unwrap();
    draw::cover_basics(&basics, &mut draws);
    assert_eq!(draws.as_slice(), basics.as_slice());
    let rank_three = card(10, 31340113);
    let other = card(10, 31340121);
    let mut coverage = CardManager::with_draw_pile(
        vec![rank_three.clone(), base.clone(), base.clone()],
        vec![base.clone(), rank_two.clone()],
    );
    coverage.set_catalog(catalog);
    coverage.rank_up.clone_from(&manager.rank_up);
    let basics = [base.clone(), other.clone()];
    let draws = coverage
        .observed_redeal_draws(&[rank_three, other, base.clone()], &basics)
        .unwrap();
    assert_eq!(
        draws,
        vec![rank_two.clone(), rank_two.clone(), base.clone()]
    );

    for before in [base, card(10, 31340113)] {
        let mut ranked = CardManager::with_draw_pile(vec![before], vec![rank_two.clone()]);
        ranked.set_catalog(catalog);
        ranked.rank_up.insert((10, 31340112), 31340113);
        let mut live = ranked.clone();
        live.redeal_keep_ranks(vec![rank_two.clone()]);
        let draws = ranked.observed_redeal_draws(live.hand(), &[]).unwrap();
        assert_eq!(draws, vec![rank_two.clone()]);
    }
}

#[test]
fn redeal_pool_includes_discarded_v7_deck_cards_and_excludes_removed_owners() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let first = card(10, 31340111);
    let second = card(10, 31340121);
    let third = card(20, 31270111);
    let fourth = card(20, 31270121);
    let mut manager = CardManager::with_draw_pile(
        Vec::new(),
        vec![first.clone(), second.clone(), third.clone(), fourth.clone()],
    );
    manager.set_catalog(catalog);

    // Move three cards into hand + discard_pile via normal draws, leaving only one card in draw_pile.
    assert_eq!(manager.draw(3).len(), 3);
    assert_eq!(manager.hand().len(), 3);
    assert_eq!(manager.draw_pile().len(), 1);
    assert_eq!(manager.redeal_pool().len(), 4);

    // Even when basics is larger than slots (slots < basics.len()), discarded active-deck cards remain legal.
    let basics = [first.clone(), second.clone(), third.clone(), fourth.clone()];
    let observed = [third.clone(), second.clone(), first.clone()];
    assert_eq!(
        manager.observed_redeal_draws(&observed, &basics).unwrap(),
        observed.to_vec()
    );

    // Removing an owner excludes its cards from both draw_pile and discard_pile.
    manager.remove_owner_cards(20, 1, &[]);
    assert!(manager.redeal_pool().iter().all(|c| c.uid != Some(20)));
    assert!(
        manager
            .observed_redeal_draws(&[third, second], &basics)
            .is_err()
    );
}

#[test]
fn refill_keeps_drawing_after_compositions_until_the_hand_is_full() {
    let mut cards = CardManager::new(vec![card(1, 10), card(2, 20), card(3, 30), card(4, 40)]);
    cards.rank_up.insert((2, 20), 21);
    cards.rank_up.insert((3, 31), 32);
    let mut draws = vec![
        card(2, 20),
        card(2, 20),
        card(1, 11),
        card(3, 31),
        card(3, 31),
        card(4, 41),
    ]
    .into_iter();

    let refill = cards.refill_to(8, || draws.next());

    assert_eq!(refill.drawn.len(), 6);
    assert_eq!(refill.composed_owners, vec![2, 3]);
    assert_eq!(cards.hand().len(), 8);
    assert!(cards.hand().iter().any(|card| card.skill_id == Some(21)));
    assert!(cards.hand().iter().any(|card| card.skill_id == Some(32)));
}

#[test]
fn redeal_keep_ranks_preserves_slot_energy() {
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};

    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let slot_one = CardInfo {
        energy: Some(5),
        ..card(10, 31170111)
    };
    let slot_two = CardInfo {
        energy: Some(2),
        card_effect: Some(2),
        ..card(20, 30530168)
    };
    let mut manager = CardManager::new(vec![slot_one, slot_two]);
    manager.set_catalog(catalog);
    manager.rank_up.insert((20, 306601111), 306601121);

    let redealt = manager
        .execute_command(CardCommand::ApplyRedealKeepRanks(CardRedealKeepRanks {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60012, "RedealCardKeepStar2"),
            },
            replacements: vec![
                CardInfo {
                    energy: None,
                    ..card(10, 30530167)
                },
                CardInfo {
                    energy: Some(0),
                    ..card(20, 306601111)
                },
            ],
        }))
        .unwrap();

    assert_eq!(redealt.kind, CardChangeKind::RedealtKeepRanks);
    assert_eq!(redealt.after[0].skill_id, Some(30530167));
    assert_eq!(redealt.after[0].energy, Some(5));
    assert_eq!(redealt.after[1].skill_id, Some(306601121));
    assert_eq!(redealt.after[1].energy, Some(2));
}

#[test]
fn redeal_keep_ranks_preserves_slot_enchants() {
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};
    use sonettobuf::CardEnchant;

    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let enchanted = vec![CardEnchant {
        enchant_id: Some(10011),
        duration: Some(1),
        ..Default::default()
    }];
    let slot_one = CardInfo {
        enchants: enchanted.clone(),
        ..card(10, 31170111)
    };
    let slot_two = card(20, 30530168);
    let mut manager = CardManager::new(vec![slot_one, slot_two]);
    manager.set_catalog(catalog);

    let redealt = manager
        .execute_command(CardCommand::ApplyRedealKeepRanks(CardRedealKeepRanks {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60012, "RedealCardKeepStar2"),
            },
            replacements: vec![card(10, 30530167), card(20, 306601111)],
        }))
        .unwrap();

    assert_eq!(redealt.kind, CardChangeKind::RedealtKeepRanks);
    assert_eq!(redealt.after[0].enchants, enchanted);
    assert!(redealt.after[1].enchants.is_empty());
}

#[test]
fn is_redealable_excludes_precast_and_energy_cards() {
    crate::test_support::init_config();
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let normal = card(10, 31340111);
    let precast_non_temp = CardInfo {
        card_type: Some(sonettobuf::card_info::CardType::Skill3 as i32),
        temp_card: Some(false),
        ..card(20, 31340111)
    };
    let device_card = CardInfo {
        card_type: Some(sonettobuf::card_info::CardType::Device as i32),
        temp_card: Some(false),
        ..card(21, 31340111)
    };
    let conduit_energy = card(30, 31446062);
    let hedone_energy = card(40, 31560181);
    let mut manager = CardManager::new(vec![
        normal.clone(),
        precast_non_temp,
        device_card,
        conduit_energy,
        hedone_energy,
    ]);
    manager.set_catalog(catalog);

    let redealable: Vec<_> = manager.redealable_cards().cloned().collect();
    assert_eq!(redealable, vec![normal]);
}

#[test]
fn begin_post_action_refill_refreshes_before_cards2_after_enchant_expiry() {
    let enchanted = CardInfo {
        enchants: vec![sonettobuf::CardEnchant {
            enchant_id: Some(10011),
            duration: Some(1),
            ex_info: Vec::new(),
        }],
        ..card(10, 31424121)
    };
    let mut manager = CardManager::new(vec![enchanted]);
    manager.complete_action_phase(&[]);
    // Player-turn-end enchant expiry clears 10011 before DEALCARD2 starts post-action refill.
    manager.hand_mut()[0].enchants.clear();
    manager.begin_post_action_refill();

    let (before_cards2, refilled) = manager
        .post_action_refill()
        .expect("post-action refill started");
    assert!(refilled.is_empty());
    assert_eq!(before_cards2.len(), 1);
    assert!(before_cards2[0].enchants.is_empty());
}
