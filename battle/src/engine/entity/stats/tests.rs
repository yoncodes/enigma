use super::*;

#[test]
fn stat_inputs_use_only_normalized_battle_build_data() {
    let hero = HeroBuildInput {
        hero_id: 3127,
        level: 121,
        rank: 4,
        destiny_rank: 3,
        talent: 10,
        talent_style: 2,
        talent_placements: vec![11, 12],
        ..Default::default()
    };
    let equip = EquipmentBuildInput {
        equip_id: 1502,
        level: 50,
        break_level: 4,
        ..Default::default()
    };

    assert_eq!(
        StatInputs::from_build_input(&hero, Some(&equip)),
        StatInputs {
            hero_id: 3127,
            level: 121,
            rank: 4,
            destiny_rank: 3,
            equip_id: 1502,
            equip_level: 50,
            equip_break_level: 4,
            talent: 10,
            talent_style: 2,
            talent_placements: vec![11, 12],
        }
    );
}

#[test]
fn configured_pickles_stats_are_generated_from_build_inputs() {
    crate::test_support::init_config();
    let input = StatInputs {
        hero_id: 3063,
        level: 180,
        rank: 4,
        destiny_rank: 4,
        equip_id: 1523,
        equip_level: 60,
        talent: 10,
        talent_style: 0,
        talent_placements: vec![10, 10, 61, 15, 12, 10, 12, 16, 17, 13, 14, 17, 19, 19],
        ..Default::default()
    };
    let stats = Stats::build(&input);
    assert_eq!(
        Stats::configured(crate::test_support::game_data(), &input, true),
        stats
    );
    assert_eq!(
        (stats.hp, stats.atk, stats.def, stats.mdef, stats.technic),
        (10914, 1874, 831, 927, 305)
    );
    assert_eq!(
        (
            stats.cri,
            stats.recri,
            stats.cri_def,
            stats.add_dmg,
            stats.drop_dmg
        ),
        (365, 190, 50, 165, 155)
    );
    assert_eq!(stats.reuse_dmg, 100);
    assert_eq!(stats.cri_dmg, 1360);
}

#[test]
fn captured_empty_talent_layout_stays_empty() {
    crate::test_support::init_config();
    let hero = HeroBuildInput {
        hero_id: 3145,
        level: 1,
        rank: 1,
        talent: 1,
        ..Default::default()
    };

    let inferred = Stats::build_for_loadout(&hero, &[]);
    let captured = Stats::build_for_captured_loadout(&hero, &[]);

    assert_eq!((captured.add_dmg, captured.drop_dmg), (0, 0));
    assert_eq!((inferred.add_dmg, inferred.drop_dmg), (5, 15));
}

#[test]
fn rank_comes_from_character_rank_level_caps() {
    crate::test_support::init_config();
    assert_eq!(rank_from_level(3063, 30), 1);
    assert_eq!(rank_from_level(3063, 31), 2);
    assert_eq!(rank_from_level(3063, 71), 3);
    assert_eq!(rank_from_level(3063, 121), 4);
}

#[test]
fn monster_hidden_stats_follow_the_model_template_curve() {
    crate::test_support::init_config();

    let stats = test_monster_ex_stats(30111001, 180).unwrap();
    assert_eq!(
        (
            stats.cri,
            stats.recri,
            stats.cri_dmg,
            stats.cri_def,
            stats.add_dmg,
            stats.drop_dmg,
        ),
        (217, 0, 1290, 135, 416, 95)
    );
}

#[test]
fn monster_hidden_stats_truncate_after_normalized_terms_are_combined() {
    crate::test_support::init_config();

    let stats = test_monster_ex_stats(119384111, 90).unwrap();

    assert_eq!(stats.cri_dmg, 1242);
}

#[test]
fn monster_hidden_stats_avoid_float_truncation_drift() {
    crate::test_support::init_config();

    let stats = test_monster_ex_stats(104332081, 180).unwrap();

    assert_eq!(stats.drop_dmg, 330);
    assert_eq!(stats.cri_def, 402);
}

#[test]
fn destiny_poison_rate_uses_unlocked_config_slots() {
    crate::test_support::init_config();

    assert_eq!(destiny_poison_add_rate(3009, 4), 100);
}

#[test]
fn battle_balance_applies_configured_stat_floors() {
    crate::test_support::init_config();

    let balance = BattleBalance::parse("140#12#60").unwrap();
    let base = StatInputs {
        hero_id: 3127,
        level: 121,
        rank: 4,
        equip_id: 1502,
        equip_level: 50,
        talent: 10,
        talent_placements: vec![1, 2, 3],
        ..Default::default()
    };
    let inputs = balance.apply(base.clone());
    assert_eq!(
        balance.configured(crate::test_support::game_data(), base),
        inputs
    );
    let stats = Stats::build(&inputs);

    assert_eq!(
        (inputs.level, inputs.rank, inputs.talent, inputs.equip_level),
        (140, 4, 12, 60)
    );
    assert!(inputs.talent_placements.is_empty());
    assert_eq!(
        (stats.hp, stats.atk, stats.def, stats.mdef, stats.technic),
        (9628, 1737, 820, 858, 504)
    );
    assert_eq!(stats.cri, 325);
}

#[test]
fn battle_balance_rejects_unconfigured_shapes() {
    assert_eq!(BattleBalance::parse(""), None);
    assert_eq!(BattleBalance::parse("140#12"), None);
    assert_eq!(BattleBalance::parse("140#12#60#1"), None);
    assert_eq!(BattleBalance::parse("140#0#60"), None);
}

#[test]
fn battle_balance_preserves_talent_style_when_raising_talent() {
    crate::test_support::init_config();

    let balance = BattleBalance::parse("140#12#60").unwrap();
    let base = StatInputs {
        hero_id: 3066,
        level: 180,
        rank: 4,
        destiny_rank: 4,
        equip_id: 1579,
        equip_level: 60,
        equip_break_level: 2,
        talent: 10,
        talent_style: 4,
        talent_placements: vec![11, 11, 62, 15, 10, 10, 19, 16, 11, 12, 14, 17, 17, 20],
    };
    let inputs = balance.apply(base);
    let stats = Stats::build(&inputs);

    assert_eq!((inputs.talent, inputs.talent_style), (12, 4));
    assert!(inputs.talent_placements.is_empty());
    assert_eq!(
        (stats.hp, stats.atk, stats.def, stats.mdef, stats.technic),
        (9543, 2182, 825, 928, 436)
    );
    assert_eq!((stats.cri, stats.recri, stats.cri_dmg), (495, 80, 1960));
}
