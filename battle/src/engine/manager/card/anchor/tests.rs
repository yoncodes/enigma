use super::*;

fn card(uid: i64, skill_id: i32, card_type: Option<CardType>) -> CardInfo {
    CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        card_type: card_type.map(|kind| kind as i32),
        ..Default::default()
    }
}

#[test]
fn composing_cards_preserves_the_anchor_in_a_later_play() {
    let mut manager = CardManager::new(vec![
        card(20, 100, None),
        card(30, 200, None),
        card(20, 100, None),
        card(10, 300, Some(CardType::Skill3)),
        card(30, 400, None),
        card(10, 500, None),
    ]);
    manager.rank_up.insert((20, 100), 101);

    manager.play_card(1, None, None, None, None).unwrap();
    assert_eq!(manager.compose_adjacent(), vec![20]);
    assert_eq!(
        manager
            .play_card(2, None, None, None, None)
            .unwrap()
            .skill_id,
        400
    );
    assert_eq!(
        manager
            .play_card(2, None, None, None, None)
            .unwrap()
            .skill_id,
        500
    );
    assert_eq!(manager.anchor_order(10, 3), Some(Ordering::Greater));

    assert_eq!(
        manager
            .play_card(1, None, None, None, None)
            .unwrap()
            .skill_id,
        300
    );
    assert_eq!(manager.anchor_order(10, 3), Some(Ordering::Greater));
}

#[test]
fn invalidated_anchor_only_qualifies_while_restored_to_the_hand() {
    let mut manager = CardManager::new(vec![
        card(10, 100, Some(CardType::Skill3)),
        card(10, 200, None),
    ]);
    manager.play_card(0, None, None, None, None).unwrap();
    manager.play_card(0, None, None, None, None).unwrap();
    assert_eq!(manager.anchor_order(10, 2), None);

    let mut discarded = manager.clone();
    discarded.invalidate_played(1, false).unwrap();
    assert_eq!(discarded.anchor_order(10, 2), None);

    manager.invalidate_played(1, true).unwrap();
    assert_eq!(manager.anchor_order(10, 2), Some(Ordering::Less));
    manager.deck.take_for_play(0).unwrap();
    assert_eq!(manager.anchor_order(10, 2), None);
}
