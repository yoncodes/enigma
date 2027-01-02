use super::*;
use crate::engine::skill::rule::{DefinitionKey, RuleDomain};

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Behavior,
    key: DefinitionKey::new(60175, "DirectUseBigSkill"),
};

mod mutation;
mod play_and_queue;

#[test]
fn deck_extract_transfers_selected_instances_in_order_and_recycles_only_drawn_cards() {
    let mut manager = CardManager::default();
    let stock = (1..=4)
        .map(|id| CardInfo {
            uid: Some(10),
            skill_id: Some(id),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    manager.reset(vec![], stock.clone(), 4);
    let draw = |indices| CardCommand::ExtractDeckCards {
        origin: ORIGIN,
        selection: DeckSelection::Bottom(2),
        indices,
    };
    for invalid in [vec![], vec![0, 0], vec![3, 4]] {
        assert_eq!(
            manager.execute_command(draw(invalid)),
            Err(CardCommandError::InvalidCommand)
        );
        assert!(manager.hand().is_empty());
        assert_eq!(manager.draw_pile(), stock);
    }
    let changes = manager.execute_command(draw(vec![3, 2])).unwrap();
    assert_eq!(changes.drawn, [stock[3].clone(), stock[2].clone()]);
    assert_eq!(manager.hand(), changes.drawn);
    assert_eq!(manager.deck_num(), 2);
    manager
        .execute_command(CardCommand::DeleteDeckCards {
            selection: DeckSelection::Top(2),
            origin: ORIGIN,
            indices: vec![0, 1],
        })
        .unwrap();
    assert_eq!(manager.deck_num(), 0);
    assert_eq!(manager.recycle_draw_pile(), Some(2));
    assert_eq!(manager.draw_pile(), changes.drawn);
}

#[test]
fn spellbox_deletion_validates_the_whole_selection_and_never_recycles_removed_cards() {
    let cards: Vec<_> = (1..=4)
        .map(|id| CardInfo {
            uid: Some(10),
            skill_id: Some(id),
            ..Default::default()
        })
        .collect();
    let mut manager = CardManager::default();
    manager.reset(vec![], cards.clone(), 4);
    let delete = |indices| CardCommand::DeleteDeckCards {
        selection: DeckSelection::Top(2),
        origin: ORIGIN,
        indices,
    };
    for indices in [vec![], vec![0, 0], vec![1, 4]] {
        assert_eq!(
            manager.execute_command(delete(indices)),
            Err(CardCommandError::InvalidCommand)
        );
        assert_eq!(manager.draw_pile(), cards);
        assert_eq!(manager.deck_num(), 4);
    }
    manager.execute_command(delete(vec![3, 1])).unwrap();
    assert_eq!(manager.deck_num(), 2);
    assert_eq!(manager.draw_pile(), [cards[0].clone(), cards[2].clone()]);
    assert!(manager.consume_draw_card(&cards[0]));
    assert!(manager.consume_draw_card(&cards[2]));
    assert_eq!(manager.recycle_draw_pile(), Some(2));
    assert_eq!(manager.draw_pile(), [cards[0].clone(), cards[2].clone()]);
}
