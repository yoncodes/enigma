use super::*;
use crate::engine::{
    manager::{BattleManagers, card::CardManager},
    runtime::determinism::{HandEnchantCard, HandEnchantChoice, RoundDeterminism},
    skill::{
        action::SkillModifiers,
        target::{TargetContext, TargetPool},
    },
};
use sonettobuf::CardInfo;

#[test]
fn seeded_precision_uses_the_observed_eligible_cards_in_order() {
    let mut managers = BattleManagers::default();
    managers.card = CardManager::new(
        (10..13)
            .map(|uid| CardInfo {
                uid: Some(uid),
                skill_id: Some(30880111),
                ..Default::default()
            })
            .collect(),
    );
    let behavior = ParsedBehavior::new(60041, "Enchant", vec![10006, -1, 3, 2]);
    let selected_indices = |determinism: &mut RoundDeterminism| {
        let ops = enchant_hand_ops(
            BehaviorOpContext {
                source_uid: 0,
                source_team: 1,
                target_uid: 0,
                active_skill_id: 222103,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &TargetPool::default(),
                determinism,
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            &behavior,
        )
        .unwrap();
        let [RuleOp::Command(BattleCommand::Card(CardCommand::EnchantHand(enchant)))] =
            ops.as_slice()
        else {
            panic!("expected a hand enchant command");
        };
        enchant.indices.clone()
    };
    let unseeded = selected_indices(&mut RoundDeterminism::default());
    assert_ne!(unseeded, [2, 1]);

    for (source_uid, second_uid, expected) in [
        (0, 11, &[2, 1][..]),
        (0, 99, unseeded.as_slice()),
        (10, 11, unseeded.as_slice()),
    ] {
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hand_enchants([HandEnchantChoice {
            action: SkillRequest {
                source_uid,
                skill_id: 222103,
            },
            cards: [(2, 12), (1, second_uid)]
                .map(|(index, uid)| HandEnchantCard {
                    index,
                    uid,
                    skill_id: 30880111,
                })
                .to_vec(),
        }]);
        assert_eq!(selected_indices(&mut determinism), expected);
    }
}
