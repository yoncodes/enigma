use super::*;
use sonettobuf::effect_type_enum::EffectType;

fn carrier(uid: i64, buff_id: i32, layers: i32) -> BuffInfo {
    BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(10),
        layer: (layers > 0).then_some(layers),
        duration: Some(if layers > 0 { -1 } else { 3 }),
        ..Default::default()
    }
}

fn encounter(counter: i32, points: &str, swiftness: Option<(i32, i32)>) -> Fight {
    let entity = |uid, position, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(if uid > 0 { 1 } else { 2 }),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut owner = FightEntityInfo {
        model_id: Some(3110),
        skill_group1: vec![31100111, 31100112, 31100113],
        skill_group2: vec![31100121, 31100122, 31100123],
        buffs: vec![
            carrier(30, 31100131, 0),
            BuffInfo {
                act_common_params: Some(points.to_owned()),
                ..carrier(31, counter, 0)
            },
        ],
        ..entity(10, 1, 10_000)
    };
    if let Some((buff, layers)) = swiftness {
        owner.buffs.push(carrier(32, buff, layers));
    }
    let teammate = FightEntityInfo {
        model_id: Some(3061),
        skill_group1: vec![30610111, 30610112, 30610113],
        ..entity(11, 2, 10_000)
    };
    Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![owner, teammate],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 1_000_000)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn play(
    fight: Fight,
    caster: i64,
    hand_len: usize,
    hand_index: usize,
) -> (BattleManagers, Vec<sonettobuf::FightStep>) {
    let db = crate::test_support::game_data();
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let steps = play_card(&mut managers, &pool, &catalog, caster, hand_len, hand_index);
    (managers, steps)
}

fn play_card(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    caster: i64,
    hand_len: usize,
    hand_index: usize,
) -> Vec<sonettobuf::FightStep> {
    let card = CardInfo {
        uid: Some(caster),
        skill_id: Some(if caster == 10 { 31100111 } else { 30610111 }),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card; hand_len],
            draw_pile: Vec::new(),
            deck_num: 16,
        }))
        .unwrap();
    let result = run_player_action_queue(
        BattleAccess::new(
            managers,
            pool,
            catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        [CardPlay {
            origin: CARD_PLAY_ORIGIN,
            hand_index,
            target_uid: Some(-1),
            chosen_skill_id: None,
            choice: None,
            recorded_skill: None,
        }],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();
    crate::engine::packet::timeline::project_wire_fixture(
        &result.frames,
        crate::engine::fight::versions::FightVersion::V7,
    )
    .unwrap()
}

fn points(managers: &BattleManagers) -> String {
    managers
        .buff
        .snapshot(10, 31)
        .unwrap()
        .act_common_params
        .unwrap_or_default()
}

fn triggers(steps: &[sonettobuf::FightStep]) -> Vec<(i64, String)> {
    let mut effects = vec![];
    crate::test_support::effects(steps, &mut effects);
    effects
        .into_iter()
        .filter(|effect| effect.effect_type == Some(EffectType::Redorbluecountexskill as i32))
        .map(|effect| {
            (
                effect.reserve_id.unwrap(),
                effect.reserve_str.clone().unwrap(),
            )
        })
        .collect()
}

#[test]
fn played_area_contributes_one_point_after_the_owners_extra_skill_points() {
    for (caster, count, index, expected) in [
        (10, 8, 0, "897#2#2"),
        (10, 8, 7, "897#2#1"),
        (10, 5, 2, "897#2#3"),
        (10, 8, 3, "897#2"),
        (11, 8, 0, "897#2"),
        (11, 8, 7, "897#1"),
        (11, 5, 2, "897#3"),
        (11, 8, 3, ""),
    ] {
        let (managers, steps) = play(encounter(31100142, "", None), caster, count, index);
        assert_eq!(points(&managers), expected, "actor {caster}, index {index}");
        assert!(triggers(&steps).is_empty());
        if !expected.is_empty() {
            let mut effects = vec![];
            crate::test_support::effects(&steps, &mut effects);
            let last = effects
                .iter()
                .rev()
                .find(|effect| effect.effect_type == Some(EffectType::Redorbluecountchange as i32))
                .unwrap();
            assert_eq!(last.reserve_str.as_deref(), expected.strip_prefix("897#"));
        }
    }
}

#[test]
fn swiftness_changes_the_fifo_threshold_and_only_the_selected_skill_changes_its_layers() {
    for (start, hand_len, index, child, totals, after) in [
        ("897#2#2#2", 8, 0, 31100151, "4.0#0.0", 0),
        ("897#1#1#1", 8, 7, 31100153, "0.0#4.0", 0),
        ("897#2#1#3", 5, 2, 31100152, "2.0#2.0", 2),
    ] {
        let fight = encounter(31100142, start, Some((31100141, 2)));
        let (managers, steps) = play(fight, 11, hand_len, index);
        assert_eq!(triggers(&steps), [(i64::from(child), totals.to_owned())]);
        assert!(
            steps
                .iter()
                .any(|step| crate::test_support::contains_skill(step, child))
        );
        assert_eq!(points(&managers), "");
        assert_eq!(managers.buff.buff_id_amount(10, 31100141), after);
        assert_eq!(managers.buff.buff_id_amount(11, 31100111), 4);
    }
}

#[test]
fn extra_points_precede_the_overlap_color_and_leave_the_unused_tail_for_the_next_cast() {
    let fight = encounter(31100142, "897#1#2#3", Some((31100141, 2)));
    let (managers, steps) = play(fight, 10, 5, 2);
    assert_eq!(triggers(&steps), [(31100151, "2.5#1.5".into())]);
    assert_eq!(points(&managers), "897#3");
    assert_eq!(managers.buff.buff_id_amount(10, 31100141), 0);
}

#[test]
fn the_five_point_variant_observes_three_layers_only_on_its_own_holder() {
    let fight = encounter(31100149, "897#2", Some((31100147, 3)));
    let (managers, steps) = play(fight, 11, 8, 0);
    assert_eq!(triggers(&steps), [(31100174, "2.0#0.0".into())]);
    assert_eq!(managers.buff.buff_id_amount(10, 31100147), 0);
    let mut fight = encounter(31100149, "897#2", None);
    fight.attacker.as_mut().unwrap().entitys[1]
        .buffs
        .push(carrier(32, 31100147, 3));
    let (managers, steps) = play(fight, 11, 8, 0);
    assert!(triggers(&steps).is_empty());
    assert_eq!(points(&managers), "897#2#2");
    assert_eq!(managers.buff.buff_id_amount(11, 31100147), 3);
}

#[test]
fn each_counter_variant_uses_its_configured_skill_and_consumes_only_the_adjusted_count() {
    for (counter, modifier, layers, consumed, expected_skill) in [
        (31100142, 31100141, 2, 4, 31100151),
        (31100145, 31100141, 2, 4, 31100151),
        (31100146, 31100150, 2, 3, 31100177),
        (31100148, 31100151, 2, 3, 31100171),
        (31100149, 31100147, 3, 2, 31100174),
        (825000102, 825000103, 3, 3, 31100151),
        (31100231, 31100141, 2, 4, 31100241),
        (31100232, 31100141, 2, 4, 31100241),
        (31100233, 31100150, 2, 3, 31100244),
        (31100234, 31100151, 2, 3, 31100247),
        (31100235, 31100147, 3, 2, 31100250),
        (31100261, 31100271, 2, 4, 31100271),
        (31100262, 31100271, 2, 4, 31100271),
        (31100263, 31100272, 2, 3, 31100274),
        (31100264, 31100273, 2, 3, 31100277),
        (31100265, 31100274, 3, 2, 31100280),
        (31100551, 31100271, 2, 4, 31100561),
        (31100552, 31100271, 2, 4, 31100561),
        (31100553, 31100272, 2, 3, 31100564),
        (31100554, 31100273, 2, 3, 31100567),
        (31100555, 31100274, 3, 2, 31100570),
    ] {
        let stored = format!("897{}", "#2".repeat(consumed));
        let fight = encounter(counter, &stored, Some((modifier, layers)));
        let (managers, steps) = play(fight, 11, 8, 7);
        assert_eq!(
            triggers(&steps),
            [(expected_skill, format!("{consumed}.0#0.0"))],
            "counter {counter}"
        );
        assert_eq!(points(&managers), "897#1", "counter {counter}");
    }
}

#[test]
fn balance_rechecks_the_tail_once_for_each_three_layer_counter() {
    for (counter, modifier, balance) in [
        (31100149, 31100147, 31100175),
        (31100235, 31100147, 31100251),
        (31100265, 31100274, 31100281),
        (31100555, 31100274, 31100571),
    ] {
        for (index, second, totals) in [(0, balance - 1, "2.0#0.0"), (7, balance + 1, "0.0#2.0")] {
            let last = if index == 0 { 2 } else { 1 };
            let stored = format!("897#2#1#3#{last}");
            let fight = encounter(counter, &stored, Some((modifier, 2)));
            let (managers, steps) = play(fight.clone(), 11, 8, index);
            assert_eq!(
                triggers(&steps),
                [(balance, "1.5#1.5".to_owned()), (second, totals.to_owned())],
                "counter {counter}, index {index}"
            );
            assert_eq!(points(&managers), "");
            assert_eq!(managers.buff.buff_id_amount(10, modifier), 0);
            let (replayed, frames) = play(fight, 11, 8, index);
            assert_eq!(frames, steps);
            assert_eq!(points(&replayed), points(&managers));
            assert_eq!(replayed.hp.current(-1), managers.hp.current(-1));
        }
    }
}
