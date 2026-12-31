use super::*;

#[test]
fn moves_cards_before_playing() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200), card(12, 300)]);

    cards.move_card(0, 2);
    let expected_anchor = cards.hand_anchor(0, 11);
    let plan = cards.play_card(0, Some(-1), None, None, None);

    assert_eq!(
        plan,
        Some(PlayedCard {
            target_uid: Some(-1),
            card_index: 1,
            history_index: 0,
            hand_index: Some(0),
            play_hand_position: Some((0, 3)),
            hand_anchor: expected_anchor,
            skill_id: 200,
            judged_rank: None,
            ultimate_rank: None,
            uses_action_point: false,
            rank_change_pending: false,
            rewritten: false,
            card: card(11, 200),
            caster_uid: 11,
            recorded_skill: None,
        })
    );
    assert_eq!(
        cards.hand().iter().map(|card| card.uid).collect::<Vec<_>>(),
        vec![Some(12), Some(10)]
    );
    assert_eq!(cards.played()[0].skill_id, 200);
    assert_eq!(
        cards
            .committed_hand()
            .iter()
            .map(|card| card.uid)
            .collect::<Vec<_>>(),
        vec![Some(11), Some(12), Some(10)]
    );
    assert_eq!(cards.played_skill_counts(11), vec![(200, 1)]);
}

#[test]
fn fight_step_card_index_is_play_order_not_hand_slot() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200), card(12, 300)]);

    let first = cards.play_card(0, None, None, None, None).unwrap();
    let second = cards.play_card(1, None, None, None, None).unwrap();

    assert_eq!((first.card_index, second.card_index), (1, 2));
    assert_eq!((first.hand_index, second.hand_index), (Some(0), Some(2)));
}

#[test]
fn assist_action_takes_the_next_action_index() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200)]);
    let assist = cards.queue_assist_action(CardInfo {
        uid: Some(-1),
        skill_id: Some(370001001),
        ..Default::default()
    });
    let first = cards.play_card(0, None, None, None, None).unwrap();
    let second = cards.play_card(0, None, None, None, None).unwrap();

    assert_eq!(assist.card_index, 1);
    assert_eq!((first.card_index, second.card_index), (2, 3));
}

#[test]
fn last_action_index_counts_assist_actions() {
    let mut cards = CardManager::new(vec![card(10, 100), card(11, 200)]);
    assert_eq!(cards.last_action_index(), 0);
    cards.play_card(0, None, None, None, None).unwrap();
    cards.play_card(0, None, None, None, None).unwrap();
    let assist = cards.queue_assist_action(CardInfo {
        uid: Some(-1),
        skill_id: Some(370001001),
        ..Default::default()
    });

    assert_eq!(cards.last_action_index(), 3);
    assert_eq!(assist.card_index, 3);
}

#[test]
fn is_assist_action_matches_the_queued_assist_index_and_source() {
    let mut cards = CardManager::new(vec![card(10, 100)]);
    cards.play_card(0, None, None, None, None).unwrap();
    let assist = cards.queue_assist_action(CardInfo {
        uid: Some(-2),
        skill_id: Some(1251001),
        ..Default::default()
    });

    assert!(cards.is_assist_action(-2, assist.card_index));
    assert!(!cards.is_assist_action(-2, assist.card_index + 1));
    assert!(!cards.is_assist_action(10, assist.card_index));
    assert!(!cards.is_assist_action(-2, 1));
    assert!(!cards.is_assist_action(-2, 0));
}

#[test]
fn queued_rank_up_uses_the_cards_owner_skill_group() {
    let mut cards = CardManager::new(vec![card(10, 100), card(10, 100)]);
    cards.rank_up.insert((10, 100), 101);
    cards.rank_up.insert((10, 101), 102);
    cards.play_card(0, None, None, None, None).unwrap();
    let played = cards.play_card(0, None, None, None, None).unwrap();

    assert_eq!(cards.rank_up_played(played.card_index, 2, true), Some(102));
    assert_eq!(cards.played()[1].skill_id, 102);
    assert_eq!(cards.played()[1].card.skill_id, Some(100));
    assert_eq!(cards.played_skill_counts(10), [(100, 2)]);

    let changes = cards.resolve_played_ranks();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].card.skill_id, Some(102));
    assert!(changes[0].rewritten);
    assert_eq!(cards.played_skill_counts(10), [(100, 1), (102, 1)]);
}

#[test]
fn queue_preparation_changes_only_the_configured_following_cards() {
    use crate::engine::skill::{
        behavior::registry,
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp},
    };
    crate::test_support::init_config();
    let emanation = 31340169;
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [emanation], []);
    let behavior = &catalog.get(emanation).unwrap().slots[0].behavior;
    let collect = registry::find(behavior)
        .unwrap()
        .collect_queue_preparation
        .unwrap();
    let ops = collect(1, behavior).unwrap();
    let [RuleOp::Command(BattleCommand::Card(command))] = ops.as_slice() else {
        panic!("expected one queued rank command");
    };

    let mut cards = CardManager::new(vec![
        card(10, emanation),
        card(11, 31200121),
        card(12, 300),
        card(13, 400),
        card(14, 500),
    ]);
    cards.rank_up.extend([
        ((11, 31200121), 31200122),
        ((12, 300), 301),
        ((13, 400), 401),
        ((14, 500), 501),
    ]);
    for chosen_skill_id in [None, Some(31200161), None, None, None] {
        cards
            .execute_command(CardCommand::Play(CardPlay {
                origin: CARD_PLAY_ORIGIN,
                hand_index: 0,
                target_uid: None,
                chosen_skill_id,
                choice: None,
                recorded_skill: None,
            }))
            .unwrap();
    }

    let changes = cards.execute_command(command.clone()).unwrap();
    assert!(matches!(
        changes.rank_results.as_slice(),
        [CardRankResult::Failed(failure), CardRankResult::Changed(first), CardRankResult::Changed(second)]
            if failure.card_index == 2 && failure.requested_delta == 1
                && first.card_index == 3 && second.card_index == 4
    ));
    assert_eq!(
        cards
            .played()
            .iter()
            .map(|played| played.skill_id)
            .collect::<Vec<_>>(),
        [emanation, 31200161, 301, 401, 500]
    );
    assert_eq!(cards.played_skill_counts(11), [(31200161, 1)]);
    assert_eq!(cards.played_skill_counts(12), [(301, 1)]);
}

#[test]
fn selecting_an_alternate_skill_does_not_create_a_rank_change() {
    let mut cards = CardManager::new(vec![card(10, 100)]);

    let played = cards.play_card(0, None, Some(900), None, None).unwrap();

    assert_eq!(played.skill_id, 900);
    assert_eq!(played.card.skill_id, Some(100));
    assert!(cards.resolve_played_ranks().is_empty());
}

#[test]
fn chosen_skill_overrides_choice_card_skill() {
    let mut cards = CardManager::new(vec![card(10, 100)]);

    let plan = cards.play_card(0, None, Some(999), None, None);

    assert_eq!(plan.unwrap().skill_id, 999);
}

#[test]
fn card_energy_only_changes_basic_incantations() {
    let mut basic = card(10, 100);
    basic.card_effect = Some(1);
    let mut ultimate = card(10, 200);
    ultimate.card_effect = Some(0);
    let mut temp = basic.clone();
    temp.temp_card = Some(true);
    let mut cards = CardManager::new(vec![basic, ultimate, temp]);

    cards.add_basic_card_energy(-1, 1);

    assert_eq!(
        cards
            .hand()
            .iter()
            .map(|card| card.energy)
            .collect::<Vec<_>>(),
        vec![Some(-1), None, None]
    );
}

#[test]
fn clearing_card_energy_updates_the_owned_hand() {
    let mut first = card(10, 100);
    first.energy = Some(3);
    let mut second = card(11, 200);
    second.energy = Some(1);
    let mut cards = CardManager::new(vec![first, second]);

    cards.clear_energy();

    assert!(cards.hand().iter().all(|card| card.energy == Some(0)));
}

#[test]
fn universal_card_cannot_merge_a_lorenz_rewritten_card() {
    let universal = card(0, UniversalCardSkill::RankOne.id());
    let mut rewritten = card(10, 100);
    rewritten.enchants.push(sonettobuf::CardEnchant {
        enchant_id: Some(EnchantedType::Lorenz.id()),
        ..Default::default()
    });
    let mut cards = CardManager::new(vec![universal, rewritten]);
    cards.rank_up.insert((10, 100), 101);

    assert_eq!(cards.use_universal(0, 1), None);
    assert_eq!(cards.hand().len(), 2);
}

#[test]
fn captured_choice_prefers_the_client_slot_between_duplicate_sources() {
    let source = card(10, 100);
    let mut cards = CardManager::new(vec![source.clone(), card(11, 200), source.clone()]);

    let plan = cards.play_card(
        0,
        Some(-1),
        None,
        Some(CardPlayChoice {
            source,
            played: card(12, 999),
        }),
        None,
    );

    assert_eq!(plan.unwrap().skill_id, 999);
    assert_eq!(cards.hand(), &[card(11, 200), card(10, 100)]);
}

#[test]
fn captured_choice_does_not_replace_manager_owned_card_identity() {
    let mut cards = CardManager::new(vec![card(10, 100)]);
    let captured = card(10, 200);

    let played = cards
        .play_card(
            0,
            Some(-1),
            None,
            Some(CardPlayChoice {
                source: captured.clone(),
                played: captured.clone(),
            }),
            None,
        )
        .unwrap();

    assert_eq!(played.card, card(10, 100));
    assert_eq!(played.caster_uid, 10);
    assert_eq!(played.skill_id, 200);
    assert!(cards.hand().is_empty());
}

#[test]
fn rewritten_choice_keeps_consumed_card_and_resolved_caster_distinct() {
    let source = card(10, 100);
    let mut cards = CardManager::new(vec![source.clone()]);

    let played = cards
        .play_card(
            0,
            Some(-1),
            None,
            Some(CardPlayChoice {
                source: card(20, 200),
                played: card(20, 200),
            }),
            None,
        )
        .unwrap();

    assert_eq!(played.card, source);
    assert_eq!(played.caster_uid, 20);
    assert_eq!(played.skill_id, 200);
    assert!(cards.hand().is_empty());
    assert_eq!(cards.played_skill_counts(10), Vec::new());
    assert_eq!(cards.played_skill_counts(20), vec![(200, 1)]);
}

#[test]
fn wire_temp_card_uid_does_not_erase_its_manager_owned_caster() {
    let source = precast_card(10, 900);
    let wire = temp_card(900);
    assert_eq!(source.card_effect, None);
    assert_eq!(wire.card_effect, None);
    let mut cards = CardManager::new(vec![source.clone()]);

    let played = cards
        .play_card(
            0,
            Some(-1),
            None,
            Some(CardPlayChoice {
                source: wire.clone(),
                played: wire,
            }),
            None,
        )
        .unwrap();

    assert_eq!(played.card, source);
    assert_eq!(played.skill_id, 900);
}

#[test]
fn recorded_skill_survives_action_queue_card_removal() {
    let recorded = crate::engine::skill::action::SkillRequest {
        source_uid: 11,
        skill_id: 200,
    };
    let mut cards = CardManager::new(vec![card(10, 900), card(11, 200)]);

    let ultimate = cards
        .play_card(0, None, None, None, Some(recorded))
        .unwrap();
    cards.play_card(0, None, None, None, None).unwrap();

    assert_eq!(ultimate.recorded_skill, Some(recorded));
    assert!(cards.hand().is_empty());

    let mut cards = CardManager::new(vec![card(10, 900)]);
    let spoofed = cards
        .play_card(
            0,
            None,
            None,
            None,
            Some(crate::engine::skill::action::SkillRequest {
                source_uid: 11,
                skill_id: 200,
            }),
        )
        .unwrap();
    assert_eq!(spoofed.recorded_skill, None);
}

#[test]
fn team_card_is_playable_without_counting_as_a_hand_card() {
    let team_card = card(10, 900);
    let mut cards = CardManager::new(vec![card(10, 100)]);
    cards.set_team_cards(vec![team_card.clone()]);

    let played = cards.play_card(
        1,
        Some(-1),
        None,
        Some(CardPlayChoice {
            source: team_card.clone(),
            played: team_card,
        }),
        None,
    );

    assert_eq!(played.unwrap().skill_id, 900);
    assert_eq!(cards.hand(), &[card(10, 100)]);
    assert!(cards.team_cards().is_empty());
}
