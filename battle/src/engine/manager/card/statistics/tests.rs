use sonettobuf::CardInfo;

use super::*;

#[test]
fn played_skill_counts_group_by_bucket_and_keep_play_order_on_collisions() {
    let mut cards = CardManager::new(
        [31490201, 31446021, 31446022, 31490201, 31446012]
            .into_iter()
            .map(|skill_id| CardInfo {
                uid: Some(10),
                skill_id: Some(skill_id),
                ..Default::default()
            })
            .collect(),
    );
    for _ in 0..5 {
        cards.play_card(0, None, None, None, None).unwrap();
    }
    assert_eq!(
        cards.played_skill_counts(10),
        [(31446012, 1), (31490201, 2), (31446022, 1), (31446021, 1)]
    );
}
