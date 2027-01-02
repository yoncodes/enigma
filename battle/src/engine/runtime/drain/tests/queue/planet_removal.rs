use super::*;
use crate::engine::skill::condition::extra::ExtraSkillKind;

fn encounter(buffs: &[(i32, i32)], passives: &[i32]) -> Fight {
    let entity = |uid, model, team| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut owner = entity(10, 3070, 1);
    owner.passive_skill.extend_from_slice(passives);
    for (n, &(id, amount)) in buffs.iter().enumerate() {
        if amount > 0 {
            owner.buffs.push(BuffInfo {
                uid: Some(100 + n as i64),
                from_uid: Some(10),
                buff_id: Some(id),
                layer: Some(amount),
                count: Some(amount),
                duration: Some(-1),
                ..Default::default()
            });
        }
    }
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 10001, 2)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn cast(fight: &Fight, skill_id: i32) -> (BattleManagers, DrainResult) {
    let db = crate::test_support::game_data();
    let pool = TargetPool::from_fight(fight);
    let catalog = SkillEffectCatalog::from_fight(db, fight);
    let mut managers = BattleManagers::seeded(fight);
    let mut rng = RoundDeterminism::with_seed(421);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        invocation,
    )
    .unwrap();
    crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    (managers, result)
}

fn party(ritual: i32, carrier: i32, planet: i32, count: i32) -> Fight {
    let mut fight = encounter(&[(carrier, 1)], &[]);
    let hero = &mut fight.attacker.as_mut().unwrap().entitys[0];
    hero.ex_skill = Some(ritual);
    for index in 0..count {
        hero.buffs.push(BuffInfo {
            uid: Some(i64::from(index) + 120),
            from_uid: Some(10),
            layer: Some(1),
            buff_id: Some(planet),
            duration: Some(-1),
            ..Default::default()
        });
    }
    fight
}

#[test]
fn consumed_planets_choose_one_skill_for_the_removed_count_before_the_new_moons() {
    for (carrier, ritual, planet, children) in [
        (
            307001811,
            307001313,
            307002111,
            [307001812, 307001822, 307001832, 307001842],
        ),
        (
            307001812,
            307001323,
            307002112,
            [307001812, 307001822, 307001832, 307001842],
        ),
        (
            307001813,
            307001333,
            307002113,
            [307001852, 307001862, 307001872, 307001882],
        ),
        (
            307001814,
            307001313,
            307002211,
            [307001912, 307001922, 307001932, 307001942],
        ),
        (
            307001815,
            307001323,
            307002212,
            [307001912, 307001922, 307001932, 307001942],
        ),
        (
            307001816,
            307001343,
            307002213,
            [307001952, 307001962, 307001972, 307001982],
        ),
        (
            307001817,
            307001313,
            307001311,
            [307002011, 307002012, 307002013, 307002014],
        ),
        (
            307001818,
            307001323,
            307001312,
            [307002011, 307002012, 307002013, 307002014],
        ),
        (
            307001819,
            307001343,
            307001313,
            [307002011, 307002012, 307002013, 307002014],
        ),
        (
            114320004,
            114320003,
            307001112,
            [30700181, 30700182, 30700183, 30700184],
        ),
    ] {
        for count in 0..=if ritual == 307001313 { 3 } else { 4 } {
            let fight = party(ritual, carrier, planet, count);
            let (managers, result) = cast(&fight, ritual);
            for (idx, skill) in children.iter().enumerate() {
                assert_eq!(
                    result
                        .frames
                        .iter()
                        .any(|s| crate::test_support::frame_contains_skill(s, *skill)),
                    count as usize == idx + 1,
                    "carrier {carrier} planet {planet} count {count} skill {skill}"
                );
            }
            if children[0] == 307002011 {
                assert_eq!(managers.buff.buff_id_amount(10, 307001901), count);
            } else if count > 0 {
                let hits = result
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        BattleEvent::AllyAction(action) if children.contains(&action.skill_id) => {
                            Some(action)
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>();
                assert_eq!(hits.len(), 1);
                assert_eq!(hits[0].target_uid, -1);
                assert_eq!(hits[0].extra_skill_kind, ExtraSkillKind::FollowUp.id());
                assert!(hits[0].damage_amount > 0);
            }
        }
    }
}

fn copies(owner: i64, buff_id: i32, count: i64) -> Vec<BuffInfo> {
    (0..count)
        .map(|n| BuffInfo {
            uid: Some(200 + n),
            buff_id: Some(buff_id),
            from_uid: Some(owner),
            duration: Some(-1),
            ..Default::default()
        })
        .collect()
}

fn assert_distinct_copies(managers: &BattleManagers, owner: i64, buff_id: i32, expected: usize) {
    let uids = managers
        .buff
        .active_for(owner)
        .filter(|buff| buff.buff_id == Some(buff_id))
        .map(|buff| buff.uid.unwrap())
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(uids.len(), expected);
}

#[test]
fn planet_spells_follow_up_once_for_the_number_evicted_and_replay_identically() {
    // Single-target spells replace Mars with Saturn. Group spells do the reverse.
    for (spells, new, old, carrier, limit, children) in [
        (
            [307001112, 307001122, 307001132],
            307002111,
            307002211,
            307001814,
            3,
            [307001912, 307001922, 307001932],
        ),
        (
            [307001142, 307001152, 307001162],
            307002112,
            307002212,
            307001815,
            4,
            [307001912, 307001922, 307001932],
        ),
        (
            [307001172, 307001182, 307001192],
            307002113,
            307002213,
            307001816,
            4,
            [307001952, 307001962, 307001972],
        ),
        (
            [307001212, 307001222, 307001232],
            307002211,
            307002111,
            307001811,
            3,
            [307001812, 307001822, 307001832],
        ),
        (
            [307001242, 307001252, 307001262],
            307002212,
            307002112,
            307001812,
            4,
            [307001812, 307001822, 307001832],
        ),
        (
            [307001272, 307001282, 307001292],
            307002213,
            307002113,
            307001813,
            4,
            [307001852, 307001862, 307001872],
        ),
    ] {
        for (rank, spell) in spells.into_iter().enumerate() {
            for initial in 0..=limit {
                let mut fight = encounter(&[(carrier, 1)], &[]);
                let hero = &mut fight.attacker.as_mut().unwrap().entitys[0];
                hero.skill_group1 = spells.to_vec();
                hero.buffs.extend(copies(10, old, initial));
                let (managers, result) = cast(&fight, spell);
                let (replayed, replay) = cast(&fight, spell);
                let packets =
                    crate::engine::packet::timeline::project_test(&result.frames).unwrap();
                assert_eq!(
                    packets,
                    crate::engine::packet::timeline::project_test(&replay.frames).unwrap()
                );
                assert!(
                    managers
                        .buff
                        .active_for(10)
                        .eq(replayed.buff.active_for(10))
                );
                let amount = rank as i64 + 1;
                let overflow = (initial + amount - limit).max(0);
                assert_eq!(
                    managers.buff.buff_id_amount(10, old),
                    (initial - overflow) as i32,
                    "spell {spell}, initial {initial}"
                );
                assert_eq!(managers.buff.buff_id_amount(10, new), amount as i32);
                assert_distinct_copies(&managers, 10, new, amount as usize);
                let follow_ups: Vec<_> = result
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        BattleEvent::AllyAction(action) if children.contains(&action.skill_id) => {
                            assert_eq!(action.mode, SkillExecutionMode::NestedExtra);
                            assert_eq!(action.target_uid, -1);
                            assert_eq!(action.extra_skill_kind, ExtraSkillKind::FollowUp.id());
                            assert!(action.damage_amount > 0);
                            Some(action.skill_id)
                        }
                        _ => None,
                    })
                    .collect();
                let expected = (overflow > 0).then(|| children[overflow as usize - 1]);
                assert_eq!(
                    follow_ups.as_slice(),
                    expected.as_slice(),
                    "spell {spell}, initial {initial}"
                );
            }
        }
    }
}

#[test]
fn planet_carriers_select_by_portrait_then_settle_three_distinct_families_in_one_ritual() {
    let db = crate::test_support::game_data();
    for (portrait, ritual, saturn, mars, moon, saturn_child, mars_child) in [
        (
            0, 307001313, 307002111, 307002211, 307001311, 307001812, 307001912,
        ),
        (
            1, 307001323, 307002112, 307002212, 307001312, 307001812, 307001912,
        ),
        (
            2, 307001333, 307002112, 307002212, 307001312, 307001812, 307001912,
        ),
        (
            3, 307001333, 307002113, 307002212, 307001312, 307001852, 307001912,
        ),
        (
            4, 307001333, 307002113, 307002213, 307001312, 307001852, 307001952,
        ),
        (
            5, 307001343, 307002113, 307002213, 307001313, 307001852, 307001952,
        ),
    ] {
        let mut fight = encounter(&[(saturn, 1), (mars, 1), (moon, 1)], &[307001743]);
        let hero = &mut fight.attacker.as_mut().unwrap().entitys[0];
        hero.ex_skill = Some(ritual);
        hero.ex_skill_level = Some(portrait);
        hero.destiny_stone = Some(307001);
        hero.destiny_rank = Some(3);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut rng = RoundDeterminism::with_seed(421);
        run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            TargetContext::default(),
            SetupStage::EnterFight,
            0,
        )
        .unwrap();
        assert_eq!(
            (307001811..=307001819)
                .filter(|&id| managers.buff.has_buff_id(10, id))
                .count(),
            3
        );
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: ritual,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut rng,
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        for skill in [saturn_child, mars_child, 307002011] {
            assert!(
                result
                    .frames
                    .iter()
                    .any(|s| crate::test_support::frame_contains_skill(s, skill)),
                "portrait {portrait} missing {skill}"
            );
        }
        assert_eq!(managers.buff.buff_id_amount(10, 307001901), 1);
        assert_eq!(
            managers.buff.buff_id_amount(10, moon),
            match portrait {
                0 | 1 => 2,
                5 => 4,
                _ => 3,
            }
        );
    }
}

#[test]
fn planet_follow_up_does_not_retarget_after_the_original_enemy_dies() {
    let mut fight = party(307001313, 307001811, 307002111, 1);
    let enemies = &mut fight.defender.as_mut().unwrap().entitys;
    let mut survivor = enemies[0].clone();
    survivor.uid = Some(-2);
    survivor.position = Some(2);
    enemies[0].current_hp = Some(1);
    enemies.push(survivor);
    let (managers, result) = cast(&fight, 307001313);
    assert_eq!(managers.hp.current(-1), 0);
    assert_eq!(managers.hp.current(-2), 100_000);
    assert!(result.events.iter().any(|event| matches!(event,
        BattleEvent::BuffRemoved(change) if change.buff_id == 307002111)));
    assert!(
        !result
            .frames
            .iter()
            .any(|frame| crate::test_support::frame_contains_skill(frame, 307001812))
    );
}
