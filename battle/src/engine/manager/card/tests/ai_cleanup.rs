use super::*;

#[test]
fn defender_reserve_cleanup_composes_only_surviving_cards() {
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};

    let mut manager = CardManager::default();
    manager.rank_up.insert((10, 100), 101);
    manager.rank_up.insert((12, 300), 301);
    manager.set_ai_queue(vec![
        card(10, 100),
        card(11, 200),
        card(10, 100),
        card(12, 300),
        card(11, 200),
        card(12, 300),
    ]);
    let defeated = std::sync::Arc::<[i64]>::from([10, 11]);
    let removal = |owner_uid| CardCommand::RemoveDefeatedAiOwner {
        owner: CardRemoveOwner {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "EntityCardCleanup"),
            },
            owner_uid,
            team_type: 2,
        },
        defeated: defeated.clone(),
    };

    let first = manager.execute_command(removal(11)).unwrap();
    assert_eq!(first.owner_removal.unwrap().owner_uid, 11);
    assert_eq!(first.composed_owners, [12]);
    assert_eq!(
        manager
            .ai_hand()
            .iter()
            .map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        [Some(100), Some(100), Some(301)]
    );
    let second = manager.execute_command(removal(10)).unwrap();
    assert_eq!(second.owner_removal.unwrap().owner_uid, 10);
    assert!(second.composed_owners.is_empty());
    assert_eq!(manager.ai_hand().len(), 1);
    assert_eq!(manager.ai_hand()[0].skill_id, Some(301));
    assert_eq!(
        manager.ai_queue().len(),
        6,
        "committed ai_queue stays intact for CARDINVALID resolution on the defender turn"
    );
}
