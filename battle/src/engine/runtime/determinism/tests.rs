use sonettobuf::CardInfo;
use std::collections::HashSet;

use super::{
    AiSkillChoice, ConditionOutcomes, ConditionRandomChoice, CrystalReuseChoice,
    MoxieReductionResistanceChoice, QteAllyBuffChoice, RoundDeterminism,
};

#[test]
fn unordered_condition_observation_preserves_counts_and_randomizes_order() {
    let mut orders = HashSet::new();
    for offset in 0..16 {
        let mut natural = RoundDeterminism::default();
        for _ in 0..offset {
            natural.lua_random_index(2);
        }
        let mut replay = natural.clone();
        replay.replace_condition_outcomes(vec![ConditionOutcomes {
            skill_id: 7,
            source_uid: 10,
            opcode: 11,
            passes: 1,
            misses: 1,
        }]);
        let outcomes = std::array::from_fn(|_| replay.condition_random_roll(7, 10, 11));
        orders.insert(outcomes);
        natural.lua_random_index(2);
        assert_eq!(
            replay.condition_random_roll(7, 10, 11),
            natural.condition_random_roll(7, 10, 11)
        );
    }
    assert_eq!(orders, HashSet::from([[0, 999], [999, 0]]));
}

#[test]
fn crit_roll_respects_impossible_and_guaranteed_chances() {
    let mut determinism = RoundDeterminism::default();
    assert!(!determinism.roll_crit(1, 2, 3, 0));
    assert!(determinism.roll_crit(1, 2, 3, 1000));
}

#[test]
fn periodic_origin_witness_preserves_the_next_natural_crit_roll() {
    let mut observed = RoundDeterminism::default();
    let mut natural = observed.clone();
    observed.replace_periodic_origin_crits([((100, 1, -1), true)]);

    assert!(observed.roll_periodic_origin_crit(100, 1, -1, 0));
    assert!(!natural.roll_periodic_origin_crit(100, 1, -1, 0));
    for skill_id in 200..208 {
        assert_eq!(
            observed.roll_crit(skill_id, 2, -3, 500),
            natural.roll_crit(skill_id, 2, -3, 500)
        );
    }
}

#[test]
fn ai_skill_choices_are_separate_from_the_card_envelope() {
    let mut determinism = RoundDeterminism::default();
    let choice = AiSkillChoice {
        source_uid: -2,
        skill_id: 530000511,
        target_uid: -2,
    };

    determinism.enqueue_ai_skills(vec![choice]);

    assert_eq!(determinism.take_ai_skills(), Some(vec![choice]));
}

#[test]
fn empty_ai_observations_do_not_override_owned_runtime_state() {
    let mut determinism = RoundDeterminism::default();

    determinism.enqueue_next_ai_card_snapshot(Vec::new());
    determinism.enqueue_ai_skills(Vec::new());

    assert_eq!(determinism.take_next_ai_card_snapshot(), None);
    assert_eq!(determinism.take_ai_skills(), None);
}

#[test]
fn captured_random_skill_only_consumes_a_matching_choice() {
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_random_skills([20]);

    assert_eq!(determinism.take_random_skill(&[10]), None);
    assert!(!determinism.has_scripted_random_skill(&[10]));
    assert_eq!(determinism.take_random_skill(&[10, 20]), Some(20));
    assert!(determinism.has_scripted_random_skill(&[10, 20]));
}

#[test]
fn status_grant_accepts_observed_zero_hit_rolls_when_applications_match() {
    use std::collections::BTreeMap;

    let mut determinism = RoundDeterminism::default();
    determinism.replace_status_grants(vec![super::StatusGrantObservation {
        actor: 10,
        skill: 30980121,
        applier: 10,
        carrier: 30980142,
        applications: BTreeMap::from([((-1, 2), 2)]),
        recipients: Vec::new(),
    }]);

    assert_eq!(
        determinism.take_status_grants(10, 30980121, 10, 30980142, [(-1, 2), (-1, 2)].into_iter()),
        Some(Vec::new())
    );
}

#[test]
fn captured_random_buff_only_consumes_a_matching_choice() {
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_random_buffs([20]);

    assert_eq!(determinism.take_random_buff(&[10]), None);
    assert_eq!(determinism.take_random_buff(&[10, 20]), Some(20));
}

#[test]
fn crystal_reuse_choices_are_owned_by_source_and_skill() {
    let mut determinism = RoundDeterminism::default();
    determinism.replace_crystal_reuse_choices([
        CrystalReuseChoice {
            source_uid: 10,
            skill_id: 100,
            result_skill_id: 101,
            success: false,
        },
        CrystalReuseChoice {
            source_uid: 10,
            skill_id: 100,
            result_skill_id: 101,
            success: true,
        },
        CrystalReuseChoice {
            source_uid: 20,
            skill_id: 100,
            result_skill_id: 101,
            success: true,
        },
    ]);

    assert!(!determinism.roll_crystal_reuse(10, 999, 101, 0));
    assert!(!determinism.roll_crystal_reuse(10, 100, 999, 0));
    assert!(!determinism.roll_crystal_reuse(10, 100, 101, 1000));
    assert!(determinism.roll_crystal_reuse(10, 100, 101, 0));
    assert!(determinism.roll_crystal_reuse(20, 100, 101, 0));
}

#[test]
fn qte_ally_buff_choices_match_owner_and_buff_before_permille_fallback() {
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_permille_rolls([0, 999]);
    determinism.replace_qte_ally_buff_choices([
        QteAllyBuffChoice {
            owner_uid: 10,
            buff_id: 306600081,
            granted: false,
        },
        QteAllyBuffChoice {
            owner_uid: 20,
            buff_id: 306600081,
            granted: true,
        },
    ]);

    assert!(determinism.roll_qte_ally_buff(20, 306600081, 0));
    assert!(!determinism.roll_qte_ally_buff(10, 306600081, 1000));
    // Once matching entries are consumed, fall back to permille_rolls in order.
    assert!(determinism.roll_qte_ally_buff(10, 306600081, 400));
    assert!(!determinism.roll_qte_ally_buff(10, 999, 400));
}

#[test]
fn target_preview_does_not_consume_the_damage_decision() {
    let mut determinism = RoundDeterminism::default();
    determinism.skill_targets.push(super::SkillTargetChoice {
        skill_id: 10,
        source_uid: 1,
        target_code: 202,
        targets: vec![-1],
        additional_targets: Vec::new(),
        crit_targets: vec![-1],
        additional_crit_targets: Vec::new(),
    });

    assert_eq!(determinism.take_skill_targets(10, 1, 202), Some(vec![-1]));
    assert_eq!(
        determinism
            .take_skill_target_choice(10, 1, 202)
            .unwrap()
            .crit_targets,
        vec![-1]
    );
}

#[test]
fn new_action_observations_replace_leftover_targets() {
    let mut determinism = RoundDeterminism::default();
    let choice = |target| super::SkillTargetChoice {
        skill_id: 10,
        source_uid: 1,
        target_code: 206,
        targets: vec![target],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    };

    determinism.replace_skill_target_choices([choice(-3)]);
    assert_eq!(determinism.take_skill_targets(10, 1, 206), Some(vec![-3]));

    determinism.replace_skill_target_choices([choice(-1), choice(-2)]);
    assert_eq!(determinism.take_skill_targets(10, 1, 206), Some(vec![-1]));
    determinism.take_skill_target_choice(10, 1, 206).unwrap();
    assert_eq!(determinism.take_skill_targets(10, 1, 206), Some(vec![-2]));

    determinism.replace_skill_target_choices([]);
    assert_eq!(determinism.take_skill_targets(10, 1, 206), None);
}

#[test]
fn conduit_aim_choices_follow_each_activation_and_require_the_live_target_set() {
    let mut determinism = RoundDeterminism::default();
    let slot = super::ConduitAimSlot {
        source_uid: 10,
        device_index: 1,
        skill_position: 2,
    };
    determinism.replace_conduit_aims([
        super::ConduitAimChoice {
            slot,
            skill_id: Some(100),
            targets: vec![-3, -2],
        },
        super::ConduitAimChoice {
            slot,
            skill_id: None,
            targets: vec![],
        },
        super::ConduitAimChoice {
            slot,
            skill_id: Some(100),
            targets: vec![-4, -2],
        },
    ]);

    let first = determinism.take_conduit_aim(slot, Some(100)).unwrap();
    assert_eq!(first.target([-2, -3, -4].into_iter()), None);
    assert_eq!(first.target([-2, -3].into_iter()), Some(-3));
    assert_eq!(
        determinism.take_conduit_aim(slot, None).unwrap().skill_id,
        None
    );
    let next = determinism.take_conduit_aim(slot, Some(100)).unwrap();
    assert_eq!(next.target([-2, -4].into_iter()), Some(-4));
    assert_eq!(determinism.take_conduit_aim(slot, Some(100)), None);
}

#[test]
fn a_conduit_stop_instead_of_a_cast_invalidates_the_following_aims_for_that_slot() {
    let mut determinism = RoundDeterminism::default();
    let slot = super::ConduitAimSlot {
        source_uid: 10,
        device_index: 1,
        skill_position: 2,
    };
    let choice = super::ConduitAimChoice {
        slot,
        skill_id: Some(100),
        targets: vec![-3, -2],
    };
    determinism.replace_conduit_aims([choice.clone(), choice]);

    assert_eq!(determinism.take_conduit_aim(slot, None), None);
    assert_eq!(determinism.take_conduit_aim(slot, Some(100)), None);
}

#[test]
fn zero_seed_lua_pool_order_matches_start_battle_rng() {
    let mut determinism = RoundDeterminism::default();

    assert_eq!(determinism.lua_random_index(4), Some(1));
    assert_eq!(determinism.lua_random_index(3), Some(0));
}

#[test]
fn card_draws_are_seeded_but_preview_can_supply_the_decision() {
    let candidates = vec![CardInfo {
        uid: Some(7),
        skill_id: Some(1),
        card_effect: Some(2),
        ..Default::default()
    }];
    let scripted = CardInfo {
        uid: Some(7),
        skill_id: Some(1),
        card_effect: Some(99),
        ..Default::default()
    };
    let mut determinism = RoundDeterminism::with_seed(7);
    determinism.enqueue_card_draws(vec![scripted]);

    assert_eq!(
        determinism.draw_cards(&candidates, 2),
        vec![candidates[0].clone(), candidates[0].clone()]
    );
}

#[test]
fn a_deal_with_room_for_every_basic_shows_each_one() {
    let card = |skill_id| CardInfo {
        uid: Some(7),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let candidates = vec![card(1), card(2)];
    let mut determinism = RoundDeterminism::with_seed(7);
    determinism.enqueue_card_draws(vec![card(1), card(1), card(1)]);

    let dealt = determinism.deal_cards(&candidates, &candidates, 3);
    assert_eq!(dealt, vec![card(1), card(1), card(2)]);
    assert_eq!(determinism.deal_cards(&candidates, &candidates, 1).len(), 1);
}

#[test]
fn redeal_cards_draws_unique_non_adjacent_cycles_and_honors_queued_draws() {
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    // Simulate a realistic deck with multiple copies of each basic card.
    let unique = vec![
        card(1, 101),
        card(1, 102),
        card(2, 201),
        card(2, 202),
        card(3, 301),
        card(3, 302),
    ];
    let mut candidates = Vec::new();
    for _ in 0..8 {
        candidates.extend(unique.iter().cloned());
    }

    // When count <= unique candidates, every redealt card is strictly unique across seeds.
    for seed in 1..=20 {
        let mut determinism = RoundDeterminism::with_seed(seed);
        let redealt = determinism.redeal_cards(&candidates, &unique, 6);
        assert_eq!(redealt.len(), 6);
        let mut seen = std::collections::HashSet::new();
        for c in &redealt {
            assert!(
                seen.insert((c.uid, c.skill_id)),
                "duplicate card in redeal for seed {seed}: {redealt:?}"
            );
        }
    }

    // When count > unique candidates, wraps cleanly without adjacent duplicates.
    for seed in 1..=20 {
        let mut determinism = RoundDeterminism::with_seed(seed);
        let redealt = determinism.redeal_cards(&candidates, &unique, 8);
        assert_eq!(redealt.len(), 8);
        for pair in redealt.windows(2) {
            assert_ne!(
                (pair[0].uid, pair[0].skill_id),
                (pair[1].uid, pair[1].skill_id),
                "adjacent duplicate in redeal for seed {seed}: {redealt:?}"
            );
        }
    }

    // Replay-queued draws are still honored verbatim.
    let mut replay = RoundDeterminism::with_seed(7);
    let expected = vec![card(2, 202), card(1, 101), card(3, 301)];
    replay.enqueue_card_draws(expected.clone());
    assert_eq!(replay.redeal_cards(&candidates, &unique, 3), expected);
}

#[test]
fn refill_conversion_uses_the_roll_only_for_the_observed_source_card() {
    use super::RefillConversionChoice;
    use crate::engine::manager::card::RefilledCardSource;

    let candidates = [30950111, 30950127].map(|skill_id| CardInfo {
        uid: Some(11),
        skill_id: Some(skill_id),
        ..Default::default()
    });
    let mut determinism = RoundDeterminism::with_seed(7);
    let natural = determinism
        .clone()
        .card_random_index(candidates.len())
        .unwrap();
    let recorded = 1 - natural;
    let source = RefilledCardSource {
        owner_uid: 10,
        draw_index: 0,
        drawn_skill_id: 31370181,
        composed_skill_id: 31370181,
    };
    let choice = RefillConversionChoice {
        hand_index: 4,
        source,
        target_uid: 11,
        skill_id: candidates[recorded].skill_id.unwrap(),
    };
    determinism.replace_refill_conversion_choices([choice]);
    assert_eq!(
        determinism.refill_conversion_index(4, source, &candidates),
        Some(recorded)
    );

    determinism.replace_refill_conversion_choices([choice]);
    let different_source = RefilledCardSource {
        drawn_skill_id: 31370114,
        composed_skill_id: 31370114,
        ..source
    };
    assert_eq!(
        determinism.refill_conversion_index(4, different_source, &candidates),
        Some(natural)
    );
}

#[test]
fn injected_condition_roll_is_owned_by_source_skill_and_opcode() {
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_condition_random_choices(vec![ConditionRandomChoice {
        skill_id: 31260161,
        source_uid: 7,
        opcode: 552210,
        roll: 499,
    }]);

    let mut unseeded = RoundDeterminism::default();
    assert_eq!(
        determinism.condition_random_roll(31260161, 6, 552210),
        unseeded.condition_random_roll(31260161, 6, 552210),
    );
    assert_eq!(determinism.condition_random_roll(31260161, 7, 552210), 499);
    assert_eq!(
        determinism.condition_random_roll(31260161, 7, 552210),
        unseeded.condition_random_roll(31260161, 7, 552210),
    );
}

#[test]
fn observed_additional_crits_are_consumed_per_target_until_replaced() {
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_additional_crits(100, 10, -1, [false, true]);
    determinism.enqueue_additional_crits(100, 10, -2, [true]);

    assert!(!determinism.roll_additional_crit(100, 10, 20, -1, 1000));
    assert!(determinism.roll_additional_crit(100, 10, 20, -2, 0));
    assert!(determinism.roll_additional_crit(100, 10, 20, -1, 0));

    determinism.enqueue_hidden_crits(100, 10, [true]);
    determinism.enqueue_additional_crits(100, 10, -1, [true]);
    determinism.clear_crit_choices();
    assert!(!determinism.roll_hidden_crit(100, 10, -1, 0));
    assert!(!determinism.roll_additional_crit(100, 10, 20, -1, 0));
}

#[test]
fn observed_indirect_heal_crits_are_owned_by_producer_source_and_target() {
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_indirect_heal_crits([((31090112, 20, 10), true), ((999, 20, 10), false)]);

    assert!(!determinism.roll_indirect_heal_crit(999, 20, 10, 1000));
    assert!(determinism.roll_indirect_heal_crit(31090112, 20, 10, 0));
}

#[test]
fn observed_moxie_resistance_is_owned_by_behavior_source_and_target() {
    let mut determinism = RoundDeterminism::default();
    determinism.replace_moxie_reduction_resistance_choices([MoxieReductionResistanceChoice {
        producer_id: 30007,
        source_uid: 10,
        target_uid: -1,
        resisted: true,
    }]);

    assert!(!determinism.roll_moxie_reduction_resistance(30001, 10, -1, 0));
    assert!(determinism.roll_moxie_reduction_resistance(30007, 10, -1, 0));
}

#[test]
fn indirect_heal_fallback_uses_the_producers_critical_stream() {
    let mut expected = RoundDeterminism::with_seed(7);
    let expected = expected.roll_crit(31090112, 20, 10, 500);
    let mut actual = RoundDeterminism::with_seed(7);

    assert_eq!(
        actual.roll_indirect_heal_crit(31090112, 20, 10, 500),
        expected
    );
}

#[test]
fn proportional_damage_consumes_its_observation_before_a_rolled_additional_hit() {
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_additional_crits(100, 10, -1, [true, false]);

    determinism.consume_additional_crit_observation(100, 10, -1);

    assert!(!determinism.roll_additional_crit(100, 10, 20, -1, 1000));
}
