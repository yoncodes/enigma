use super::*;
use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};

fn origin(name: &'static str) -> CommandOrigin {
    CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, name),
    }
}

#[test]
fn managed_ai_hand_pins_committed_cards_across_death_cleanup_and_composes_on_settlement() {
    let mut manager = CardManager::default();
    manager.rank_up.insert((-3, 100), 101);
    manager.rank_up.insert((-4, 200), 201);

    manager
        .execute_command(CardCommand::DealAiHand(CardDealAiHand {
            origin: origin("OpeningAiHand"),
            cards: vec![card(-4, 200), card(-3, 100), card(-4, 200), card(-3, 100)],
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::SetAiQueue(CardSetAiQueue {
            origin: origin("OpeningAiQueue"),
            cards: vec![card(-3, 100)],
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::CommitAiQueueSlots(CardCommitAiQueueSlots {
            origin: origin("OpeningAiQueueSlots"),
            indices: vec![Some(1)],
        }))
        .unwrap();

    // Defeating -3 before its turn removes its unpinned slot (index 3), while keeping
    // its committed queue slot (index 1) pinned until CARDINVALID + SMALLROUNDEND(1).
    let cleanup = manager
        .execute_command(CardCommand::RemoveDefeatedAiOwner {
            owner: CardRemoveOwner {
                origin: origin("EntityCardCleanup"),
                owner_uid: -3,
                team_type: 2,
            },
            defeated: std::sync::Arc::from([-3]),
        })
        .unwrap();
    assert!(cleanup.composed_owners.is_empty());
    assert_eq!(manager.ai_hand().len(), 3);

    // Consuming -3's CARDINVALID card marks its pinned slot for settlement; clearing
    // the executed queue afterward (AiActionQueueSettlement) must preserve consumed slots
    // until SettleAiPlayedCards runs at SMALLROUNDEND(1).
    manager
        .execute_command(CardCommand::ConsumeAiQueueHead(CardConsumeAiQueueHead {
            origin: origin("AiActionQueueConsume"),
            owner_uid: -3,
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::SetAiQueue(CardSetAiQueue {
            origin: origin("AiActionQueueSettlement"),
            cards: Vec::new(),
        }))
        .unwrap();
    let settled = manager
        .execute_command(CardCommand::SettleAiPlayedCards(CardSettleAiPlayedCards {
            origin: origin("AiPlayedCardSettlement"),
            defeated: std::sync::Arc::from([-3]),
        }))
        .unwrap();
    assert_eq!(settled.composed_owners, vec![-4]);
    assert_eq!(
        manager
            .ai_hand()
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![(Some(-4), Some(201))]
    );
}

#[test]
fn managed_ai_hand_refill_composes_from_left_and_ultimate_leaves_hand_untouched() {
    let mut manager = CardManager::default();
    manager.rank_up.insert((-1, 10), 11);
    manager.rank_up.insert((-1, 20), 21);

    manager
        .execute_command(CardCommand::DealAiHand(CardDealAiHand {
            origin: origin("OpeningAiHand"),
            cards: vec![card(-1, 10), card(-1, 20), card(-1, 10)],
        }))
        .unwrap();

    // Ultimate (99) is not in ai_hand, so playing and settling it produces no merge.
    manager
        .execute_command(CardCommand::SetAiQueue(CardSetAiQueue {
            origin: origin("OpeningAiQueue"),
            cards: vec![card(-1, 99)],
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::ConsumeAiQueueHead(CardConsumeAiQueueHead {
            origin: origin("AiActionQueueConsume"),
            owner_uid: -1,
        }))
        .unwrap();
    let ult_settled = manager
        .execute_command(CardCommand::SettleAiPlayedCards(CardSettleAiPlayedCards {
            origin: origin("AiPlayedCardSettlement"),
            defeated: std::sync::Arc::from([]),
        }))
        .unwrap();
    assert!(ult_settled.composed_owners.is_empty());
    assert_eq!(manager.ai_hand().len(), 3);

    // Refilling a matching rank-1 card at index 0 merges (-1, 10) + (-1, 10) -> (-1, 11).
    let refilled = manager
        .execute_command(CardCommand::RefillAiHandBatch(CardRefillAiHandBatch {
            origin: origin("AiHandRefill"),
            cards: vec![card(-1, 10)],
            defeated: std::sync::Arc::from([]),
        }))
        .unwrap();
    assert_eq!(refilled.composed_owners, vec![-1]);
    assert_eq!(
        manager
            .ai_hand()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![11, 20, 10]
    );
}

#[test]
fn remove_defeated_owner_preserves_pin_when_pinned_right_card_merges_left() {
    let mut manager = CardManager::default();
    manager.rank_up.insert((-4, 200), 201);

    // Hand: [(-4, 200) unpinned, (-3, 100) unpinned, (-4, 200) PINNED, (-4, 210)]
    manager
        .execute_command(CardCommand::DealAiHand(CardDealAiHand {
            origin: origin("OpeningAiHand"),
            cards: vec![card(-4, 200), card(-3, 100), card(-4, 200), card(-4, 210)],
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::SetAiQueue(CardSetAiQueue {
            origin: origin("OpeningAiQueue"),
            cards: vec![card(-4, 200)],
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::CommitAiQueueSlots(CardCommitAiQueueSlots {
            origin: origin("OpeningAiQueueSlots"),
            indices: vec![Some(2)],
        }))
        .unwrap();

    // Removing defeated -3 merges unpinned slot 0 with pinned slot 2 -> slot 0 becomes (-4, 201)
    // and must inherit the pin from the removed right-hand card.
    let cleanup = manager
        .execute_command(CardCommand::RemoveDefeatedAiOwner {
            owner: CardRemoveOwner {
                origin: origin("EntityCardCleanup"),
                owner_uid: -3,
                team_type: 2,
            },
            defeated: std::sync::Arc::from([-3]),
        })
        .unwrap();
    assert_eq!(cleanup.composed_owners, vec![-4]);
    assert_eq!(manager.ai_hand().len(), 2);

    manager
        .execute_command(CardCommand::ConsumeAiQueueHead(CardConsumeAiQueueHead {
            origin: origin("AiActionQueueConsume"),
            owner_uid: -4,
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::SettleAiPlayedCards(CardSettleAiPlayedCards {
            origin: origin("AiPlayedCardSettlement"),
            defeated: std::sync::Arc::from([-3]),
        }))
        .unwrap();
    assert_eq!(
        manager
            .ai_hand()
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![(Some(-4), Some(210))]
    );
}

#[test]
fn invalidate_ai_owner_with_ultimate_keeps_committed_slots_aligned() {
    let mut manager = CardManager::default();
    manager.rank_up.insert((-4, 200), 201);

    manager
        .execute_command(CardCommand::DealAiHand(CardDealAiHand {
            origin: origin("OpeningAiHand"),
            cards: vec![card(-4, 200), card(-4, 210), card(-4, 200)],
        }))
        .unwrap();
    // Queue has -3's Ultimate (None slot) before -4's normal card at index 1.
    manager
        .execute_command(CardCommand::SetAiQueue(CardSetAiQueue {
            origin: origin("OpeningAiQueue"),
            cards: vec![card(-3, 999), card(-4, 210)],
        }))
        .unwrap();
    manager
        .execute_command(CardCommand::CommitAiQueueSlots(CardCommitAiQueueSlots {
            origin: origin("OpeningAiQueueSlots"),
            indices: vec![None, Some(1)],
        }))
        .unwrap();

    // Invalidating -3 must drop its None slot alongside its ai_queue entry so -4 stays aligned.
    manager
        .execute_command(CardCommand::InvalidateAiOwner(CardInvalidateAiOwner {
            origin: origin("TransformInvalidate"),
            owner_uid: -3,
            team_type: 2,
        }))
        .unwrap();
    assert_eq!(manager.ai_queue().len(), 1);

    manager
        .execute_command(CardCommand::ConsumeAiQueueHead(CardConsumeAiQueueHead {
            origin: origin("AiActionQueueConsume"),
            owner_uid: -4,
        }))
        .unwrap();
    let settled = manager
        .execute_command(CardCommand::SettleAiPlayedCards(CardSettleAiPlayedCards {
            origin: origin("AiPlayedCardSettlement"),
            defeated: std::sync::Arc::from([]),
        }))
        .unwrap();
    assert_eq!(settled.composed_owners, vec![-4]);
    assert_eq!(
        manager
            .ai_hand()
            .iter()
            .map(|card| (card.uid, card.skill_id))
            .collect::<Vec<_>>(),
        vec![(Some(-4), Some(201))]
    );
}

#[test]
fn ai_hand_determinism_validates_inputs_and_isolates_attacker_rng() {
    use crate::engine::{manager::BattleManagers, runtime::determinism::RoundDeterminism};
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                skill_group1: vec![10, 11],
                skill_group2: vec![20, 21],
                ex_skill: Some(99),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let required = vec![card(-1, 10)];

    // Invalid seeded hand containing adjacent mergeable cards must be rejected in favor of a
    // valid 0-merge hand, and random AI draws must never perturb attacker card_random_index.
    let mut det_with_ai = RoundDeterminism::with_seed(42);
    det_with_ai.enqueue_opening_ai_hand(vec![card(-1, 10); DEFENDER_HAND_SIZE]);
    let dealt = super::ai::deal_opening_ai_hand(&fight, &managers, &required, &mut det_with_ai);
    assert_eq!(dealt.len(), DEFENDER_HAND_SIZE);
    assert!(
        dealt
            .windows(2)
            .all(|pair| pair[0].skill_id != pair[1].skill_id)
    );

    let candidates = super::ai::living_enemy_normal_cards(&fight, &managers.hp);
    det_with_ai.replace_ai_card_draws([card(-99, 999)]);
    assert!(det_with_ai.take_ai_card_draw(&candidates).is_none());
    let _ = det_with_ai.draw_random_ai_card(&candidates);

    let mut det_attacker_only = RoundDeterminism::with_seed(42);
    assert_eq!(
        det_with_ai.card_random_index(1000),
        det_attacker_only.card_random_index(1000)
    );
}

#[test]
fn opening_ai_hand_allows_seeded_adjacent_merge_and_composes_with_owner_reward() {
    use crate::engine::{manager::BattleManagers, runtime::determinism::RoundDeterminism};
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                skill_group1: vec![10, 11],
                skill_group2: vec![20, 21],
                ex_skill: Some(99),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let required = vec![card(-1, 20)];
    let seeded = vec![
        card(-1, 10),
        card(-1, 10),
        card(-1, 20),
        card(-1, 10),
        card(-1, 20),
        card(-1, 10),
        card(-1, 20),
        card(-1, 10),
    ];
    let mut det = RoundDeterminism::with_seed(7);
    det.enqueue_opening_ai_hand(seeded.clone());

    let dealt = super::ai::deal_opening_ai_hand(&fight, &managers, &required, &mut det);
    assert_eq!(dealt.len(), DEFENDER_HAND_SIZE);
    assert_eq!(
        dealt.iter().map(|c| c.skill_id).collect::<Vec<_>>(),
        seeded.iter().map(|c| c.skill_id).collect::<Vec<_>>()
    );

    managers
        .execute_card(CardCommand::DealAiHand(CardDealAiHand {
            origin: origin("OpeningAiHand"),
            cards: dealt,
        }))
        .unwrap();
    let composed = managers
        .execute_card(CardCommand::ComposeAiHand {
            origin: origin("OpeningAiHandCompose"),
        })
        .unwrap();
    assert_eq!(composed.composed_owners, vec![-1]);
    assert_eq!(managers.card.ai_hand_len(), DEFENDER_HAND_SIZE - 1);
    assert_eq!(managers.card.ai_hand()[0].skill_id, Some(11));
}
