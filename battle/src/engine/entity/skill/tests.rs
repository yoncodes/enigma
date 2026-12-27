use super::{Skill, parse_skill_group};
use crate::test_support::init_config;

#[test]
fn parses_requested_skill_group() {
    assert_eq!(parse_skill_group("1#10#11|2#20#21", 2), vec![20, 21]);
}

#[test]
fn parses_only_the_first_choice_family() {
    assert_eq!(
        parse_skill_group("1#10#11#12,20#21#22|2#30#31", 1),
        vec![10, 11, 12]
    );
}

#[test]
fn nautika_portrayal_tiers_keep_only_the_primary_choice_family() {
    init_config();
    let game = crate::test_support::game_data();
    for (level, expected) in [
        (1, vec![312001213, 312001223, 312001233]),
        (3, vec![312001214, 312001224, 312001234]),
        (4, vec![312001215, 312001225, 312001235]),
    ] {
        let (_, group2, _) = Skill::active_skills(game, 3120, 3, level);
        assert_eq!(group2, expected, "portrayal level {level}");
    }
}

#[test]
fn nautika_swaps_kit_and_gains_ultimate_at_insight_two() {
    init_config();
    let game = crate::test_support::game_data();
    assert_eq!(
        Skill::active_skills(game, 3120, 2, 5),
        (
            vec![31200201, 31200202, 31200203],
            vec![31200211, 31200212, 31200213],
            0,
        )
    );
    assert_eq!(
        Skill::active_skills(game, 3120, 3, 0),
        (
            vec![31200111, 31200112, 31200113],
            vec![31200121, 31200122, 31200123],
            31200131,
        )
    );
    assert_eq!(Skill::active_skills(game, 3120, 3, 1).2, 31200131);
}

#[test]
fn paper_heron_initial_loadout_keeps_only_the_primary_choice_family() {
    init_config();
    let game = crate::test_support::game_data();
    assert_eq!(
        Skill::active_skills(game, 3135, 0, 0),
        (
            vec![31350111, 31350112, 31350113],
            vec![31350121, 31350122, 31350123],
            31350131,
        )
    );
    assert_eq!(
        Skill::active_skills(game, 3135, 0, 1).0,
        vec![31350114, 31350115, 31350116]
    );
}

#[test]
fn selected_level_replaces_active_skills_and_ultimate_cumulatively() {
    init_config();

    assert_eq!(
        Skill::active_skills(crate::test_support::game_data(), 3134, 0, 5),
        (
            vec![31345111, 31345112, 31345113],
            vec![31344121, 31344122, 31344123],
            31345131,
        )
    );
}

fn euphoria_loadout(hero_id: i32, stone: i32, ex_skill_level: i32) -> (Vec<i32>, Vec<i32>, i32) {
    let game = crate::test_support::game_data();
    let hero = crate::engine::entity::input::HeroBuildInput {
        hero_id,
        rank: 3,
        ex_skill_level,
        destiny_stone: stone,
        destiny_rank: 4,
        ..Default::default()
    };
    let destiny = crate::engine::entity::destiny::Destiny::exchanges(game, stone, 4);
    Skill::loadout(game, &hero, destiny.as_ref())
}

#[test]
fn ex_level_exchange_facets_take_the_portrait_row_kit() {
    init_config();
    assert_eq!(
        euphoria_loadout(3053, 305301, 4),
        (
            vec![30530167, 30530168, 30530169],
            vec![30530174, 30530175, 30530176],
            30530183,
        )
    );
    assert_eq!(
        euphoria_loadout(3007, 300701, 3),
        (
            vec![30072211, 30072212, 30072213],
            vec![30070221, 30070222, 30070223],
            30073231,
        )
    );
}

#[test]
fn ex_level_exchange_facets_keep_the_facet_kit_without_portraits() {
    init_config();
    assert_eq!(
        euphoria_loadout(3053, 305301, 0),
        (
            vec![30530161, 30530162, 30530163],
            vec![30530171, 30530172, 30530173],
            30530181,
        )
    );
    assert_eq!(
        euphoria_loadout(3081, 308101, 0),
        (
            vec![30810481, 30810482, 30810483],
            vec![30810226, 30810227, 30810228],
            30810331,
        )
    );
}

#[test]
fn ex_level_exchange_facets_inherit_earlier_portrait_skill_overrides() {
    init_config();
    assert_eq!(
        euphoria_loadout(3066, 306601, 0),
        (
            vec![306601111, 306601121, 306601131],
            vec![306601211, 306601221, 306601231],
            306601311,
        )
    );
    assert_eq!(
        euphoria_loadout(3066, 306601, 1),
        (
            vec![306601111, 306601121, 306601131],
            vec![306601211, 306601221, 306601231],
            306611321,
        )
    );
    assert_eq!(
        euphoria_loadout(3066, 306601, 2),
        (
            vec![306601111, 306601121, 306601131],
            vec![306601211, 306601221, 306601231],
            306611321,
        )
    );
    assert_eq!(
        euphoria_loadout(3066, 306601, 3),
        (
            vec![306631111, 306631121, 306631131],
            vec![306631211, 306631221, 306631231],
            306631321,
        )
    );
    assert_eq!(
        euphoria_loadout(3066, 306601, 4),
        (
            vec![306641111, 306641121, 306641131],
            vec![306631211, 306631221, 306631231],
            306641321,
        )
    );
    assert_eq!(
        euphoria_loadout(3066, 306601, 5),
        (
            vec![306641111, 306641121, 306641131],
            vec![306631211, 306631221, 306631231],
            306651321,
        )
    );
}
