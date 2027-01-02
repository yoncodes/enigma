use super::*;
use crate::test_support::init_config;

#[test]
fn selected_build_uses_requested_psychube_and_destiny_levels() {
    init_config();
    let passives = Passive::for_config(3086, Some((1527, 4)), Some((308601, 3)));
    assert_eq!(
        passives,
        Passive::configured(
            crate::test_support::game_data(),
            3086,
            Some((1527, 4)),
            Some((308601, 3)),
        )
    );

    assert!(passives.iter().any(|passive| {
        passive.skill_id == 432714
            && passive.source.kind == PassiveSourceKind::Psychube
            && passive.source.rank == 4
    }));
}

#[test]
fn owned_insight_roots_are_filtered_before_portrait_upgrades() {
    let game = crate::test_support::game_data();
    for (rank, level, portrait, insight_three) in [
        (3, 71, 5, None),
        (4, 121, 0, Some(31490191)),
        (4, 121, 5, Some(31492191)),
    ] {
        let passives = Passive::for_build(
            game,
            &HeroBuildInput {
                hero_id: 3149,
                rank,
                level,
                ex_skill_level: portrait,
                ..Default::default()
            },
            &[],
            None,
        );
        assert_eq!(
            passives
                .iter()
                .find(|passive| passive.source.kind == PassiveSourceKind::Insight
                    && passive.source.rank == 3)
                .map(|passive| passive.skill_id),
            insight_three
        );
        for skill_id in [
            if portrait == 0 { 31490171 } else { 31495171 },
            31490181,
            31490161,
        ] {
            assert!(passives.iter().any(|passive| passive.skill_id == skill_id));
        }
    }
}

#[test]
fn euphoria_exchanges_the_portrait_upgraded_passive() {
    init_config();
    let skills = Passive::loadout(
        crate::test_support::game_data(),
        3094,
        2,
        None,
        Some((309401, 1)),
    )
    .into_iter()
    .map(|passive| passive.skill_id)
    .collect::<Vec<_>>();
    assert!(skills.contains(&30941142));
    assert!(!skills.contains(&30941141));
}

#[test]
fn rank_passives_reach_owned_heroes_once() {
    init_config();
    let game = crate::test_support::game_data();
    let owned = |hero_id| {
        Passive::for_build(
            game,
            &HeroBuildInput {
                hero_id,
                rank: 3,
                level: 1,
                ..Default::default()
            },
            &[],
            None,
        )
        .into_iter()
        .map(|passive| passive.skill_id)
        .collect::<Vec<_>>()
    };
    assert!(owned(3126).contains(&31260191));
    let trial = Passive::ranked(game, 3146, 3, 2, None, None);
    assert_eq!(
        trial
            .iter()
            .filter(|passive| passive.skill_id == 31460142)
            .count(),
        1
    );
}

#[test]
fn ui_filtered_passives_come_with_their_insight_level() {
    init_config();
    let game = crate::test_support::game_data();
    let at = |rank| {
        Passive::ranked(game, 3066, rank, 0, None, None)
            .into_iter()
            .map(|passive| passive.skill_id)
            .collect::<Vec<_>>()
    };
    assert!(!at(1).contains(&30660191));
    assert!(at(2).contains(&30660191));
}

#[test]
fn portrait_levels_exchange_passives_at_an_ex_level_facet() {
    init_config();
    let skills = |rank, portrait| {
        Passive::loadout(
            crate::test_support::game_data(),
            3053,
            portrait,
            None,
            Some((305301, rank)),
        )
        .into_iter()
        .map(|passive| passive.skill_id)
        .collect::<Vec<_>>()
    };
    let exchanged = skills(4, 4);
    assert!(exchanged.contains(&30530156) && exchanged.contains(&30530157));
    let below = skills(3, 4);
    assert!(!below.contains(&30530156) && !below.contains(&30530157));
}

fn destiny_build_skills(hero_id: i32, destiny_stone: i32, destiny_rank: i32) -> Vec<i32> {
    Passive::for_build(
        crate::test_support::game_data(),
        &HeroBuildInput {
            hero_id,
            rank: 3,
            level: 1,
            destiny_stone,
            destiny_rank,
            ..Default::default()
        },
        &[],
        None,
    )
    .into_iter()
    .map(|passive| passive.skill_id)
    .collect()
}

#[test]
fn marcus_euphoria_levels_add_their_unlinked_passives() {
    init_config();
    let at = |rank| destiny_build_skills(3065, 306501, rank);
    assert!(!at(2).contains(&30650202));
    assert!(at(3).contains(&30650202) && !at(3).contains(&30650203));
    assert!(at(4).contains(&30650202) && at(4).contains(&30650203));
}

#[test]
fn isolde_euphoria_adds_interlude_and_intermezzo_passives() {
    init_config();
    let at = |rank| destiny_build_skills(3081, 308101, rank);
    assert!(!at(1).contains(&30810251));
    assert!(at(2).contains(&30810251) && !at(2).contains(&30810301));
    assert!(at(4).contains(&30810251) && at(4).contains(&30810301));
}

#[test]
fn each_euphoria_level_adds_its_own_unlinked_passive() {
    init_config();
    let levels = [30510144, 30510145, 30510146, 30510147];
    for rank in 0..=4 {
        let skills = destiny_build_skills(3051, 305101, rank);
        for (level, skill_id) in (1..).zip(levels) {
            assert_eq!(
                skills.contains(&skill_id),
                level <= rank,
                "rank {rank} skill {skill_id}"
            );
        }
    }
    assert!(destiny_build_skills(3047, 304701, 3).contains(&30470171));
}

#[test]
fn mercuria_euphoria_two_adds_the_round_start_rank_passive() {
    init_config();
    assert!(!destiny_build_skills(3095, 309501, 1).contains(&309501511));
    assert!(destiny_build_skills(3095, 309501, 2).contains(&309501511));
    assert!(
        Passive::configured(
            crate::test_support::game_data(),
            3095,
            None,
            Some((309501, 2))
        )
        .iter()
        .any(|passive| passive.skill_id == 309501511
            && passive.source.kind == PassiveSourceKind::Destiny)
    );
}

#[test]
fn ezra_second_facet_accumulates_only_the_added_passives() {
    init_config();
    let added = [30740203, 30740213, 30740253, 30740263];
    for (rank, count) in [(0, 0), (1, 2), (2, 2), (3, 3), (4, 4)] {
        let skills = destiny_build_skills(3074, 307402, rank)
            .into_iter()
            .filter(|id| added.contains(id))
            .collect::<Vec<_>>();
        assert_eq!(skills, added[..count]);
    }
    assert!(
        destiny_build_skills(3074, 307401, 4)
            .iter()
            .all(|id| !added.contains(id))
    );
}
