use super::*;
use sonettobuf::Rouge2FightMusicNote;

fn musical_card(skill_id: i32, color: i32, blue: i32) -> CardInfo {
    let mut value = card(10, skill_id);
    value.music_note = Some(Rouge2FightMusicNote {
        r#type: Some(color),
        blue_value: Some(blue),
    });
    value
}

#[test]
fn rouge2_notes_merge_all_colors_and_keep_the_sum_independent_of_color() {
    crate::test_support::init_config();
    let rank_up = HashMap::from([((10, 100), 101)]);
    for a in 0..=3 {
        for b in 0..=3 {
            let mut deck = CardDeck::new(vec![musical_card(100, a, 2), musical_card(100, b, 3)]);
            assert_eq!(deck.compose_adjacent(&rank_up), [10]);
            let expected = match (a, b) {
                (0, _) => b,
                (_, 0) => a,
                _ if a == b => a,
                _ => 6 - a - b,
            };
            let merged = deck.hand()[0].music_note.unwrap();
            assert_eq!(merged.r#type, Some(expected), "colors {a} and {b}");
            assert_eq!(merged.blue_value, Some(5), "colors {a} and {b}");
        }
    }
}

#[test]
fn rouge2_notes_survive_opening_and_chained_merges_with_legacy_cards() {
    crate::test_support::init_config();
    let rank_up = HashMap::from([((10, 100), 101), ((10, 101), 102)]);
    let mut deck = CardDeck::new(vec![
        card(10, 100),
        musical_card(100, 1, 2),
        musical_card(101, 3, 1),
    ]);
    assert_eq!(deck.compose_opening_pair(&rank_up), Some(10));
    assert_eq!(
        deck.hand()[0].music_note,
        musical_card(101, 1, 2).music_note
    );
    assert_eq!(deck.compose_adjacent(&rank_up), [10]);
    assert_eq!(
        deck.hand()[0].music_note,
        musical_card(102, 2, 3).music_note
    );
    let mut legacy = CardDeck::new(vec![card(10, 100), card(10, 100)]);
    assert_eq!(legacy.compose_adjacent(&rank_up), [10]);
    assert_eq!(legacy.hand()[0].music_note, None);
}

#[test]
fn rouge2_notes_merge_universal_on_either_side_without_losing_target_state() {
    crate::test_support::init_config();
    for universal_index in [0, 1] {
        let mut joker = musical_card(
            crate::engine::manager::card::UniversalCardSkill::RankOne.id(),
            1,
            3,
        );
        joker.uid = Some(0);
        let mut target = musical_card(100, 2, 4);
        target.temp_card = Some(true);
        target.energy = Some(2);
        joker.energy = Some(3);
        let mut hand = vec![target.clone()];
        hand.insert(universal_index, joker);
        let mut deck = CardDeck::new(hand);
        target.skill_id = Some(101);
        let result = deck
            .combine_universal(universal_index, 1 - universal_index, target)
            .unwrap();
        assert_eq!(result.music_note, musical_card(101, 3, 7).music_note);
        assert_eq!(result.temp_card, Some(false));
        assert_eq!(result.energy, Some(5));
        assert_eq!(deck.hand(), &[result]);
    }
}

#[test]
fn rouge2_notes_reject_unknown_color_and_overflow_before_removing_cards() {
    crate::test_support::init_config();
    let rank_up = HashMap::from([((10, 100), 101)]);
    for second in [
        musical_card(100, 4, 0),
        musical_card(100, -1, 0),
        musical_card(100, 1, i32::MAX),
    ] {
        let target = musical_card(100, 3, 1);
        let mut deck = CardDeck::new(vec![target.clone(), second]);
        let old = deck.clone();
        assert!(deck.compose_adjacent(&rank_up).is_empty());
        assert_eq!(deck, old);
        assert!(deck.combine_universal(1, 0, target).is_none());
        assert_eq!(deck, old);
    }
}
