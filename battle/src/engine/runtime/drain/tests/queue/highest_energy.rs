use super::*;
use crate::engine::{
    manager::{
        card::{CARD_ENERGY_CLEAR_ORIGIN, CardPlay},
        emitter,
    },
    mechanic::impromptu::{inspiration_key, team_energy_key},
    runtime::schedule::run_player_action_queue,
};
use sonettobuf::effect_type_enum::EffectType;

const RECORD: i32 = 228105;
const PRECAST: i32 = 228101;
const RECORD_ACT: i32 = 1016;

fn round(current_round: i32) -> TargetContext {
    TargetContext {
        current_round,
        ..Default::default()
    }
}

fn held(owner: i64, uid: i64, id: i32) -> BuffInfo {
    BuffInfo {
        uid: Some(uid),
        buff_id: Some(id),
        from_uid: Some(owner),
        layer: Some(1),
        duration: Some(-1),
        ..Default::default()
    }
}

fn with_record(owner: i64, uid: i64, record: &str) -> BuffInfo {
    BuffInfo {
        act_info: vec![BuffActInfo {
            act_id: Some(RECORD_ACT),
            str_param: Some(record.into()),
            param: vec![],
        }],
        ..held(owner, uid, RECORD)
    }
}

fn encounter() -> Fight {
    let unit = |uid, model_id, position| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        position: Some(position),
        team_type: Some(if uid > 0 { 1 } else { 2 }),
        entity_type: Some(1),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    Fight {
        version: Some(7),
        cur_round: Some(1),
        battle_id: Some(1107),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    buffs: vec![held(10, 70, 2240000)],
                    skill_group1: vec![30250111, 30250112, 30250113],
                    passive_skill: vec![228102],
                    power_infos: vec![PowerInfo {
                        power_id: Some(1),
                        num: Some(0),
                        max: Some(5),
                    }],
                    ..unit(10, 3025, 1)
                },
                FightEntityInfo {
                    skill_group1: vec![30610111, 30610112, 30610113],
                    ..unit(11, 3061, 2)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 3061, 1)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn setup(fight: &Fight) -> (BattleManagers, TargetPool, SkillEffectCatalog) {
    let db = crate::test_support::game_data();
    let mut managers = BattleManagers::seeded(fight);
    let pool = TargetPool::from_fight(fight);
    let mut catalog = SkillEffectCatalog::from_fight(db, fight);
    catalog.extend_roots(db, [PRECAST, 30610111], []);
    for stage in [SetupStage::BattleStart, SetupStage::EnterFight] {
        run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::with_seed(421),
            round(1),
            stage,
            0,
        )
        .unwrap();
    }
    (managers, pool, catalog)
}

fn hand(managers: &mut BattleManagers, cards: &[(i64, i32, i32)]) {
    let hand = cards
        .iter()
        .map(|&(uid, skill, energy)| CardInfo {
            uid: Some(uid),
            skill_id: Some(skill),
            energy: Some(energy),
            temp_card: Some(false),
            ..Default::default()
        })
        .collect();
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand,
            draw_pile: vec![],
            deck_num: 0,
        }))
        .unwrap();
}

fn commit(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    turn: i32,
    index: Option<usize>,
) -> DrainResult {
    let play = index.map(|hand_index| CardPlay {
        hand_index,
        origin: CARD_PLAY_ORIGIN,
        target_uid: None,
        chosen_skill_id: None,
        choice: None,
        recorded_skill: None,
    });
    run_player_action_queue(
        BattleAccess::new(
            managers,
            pool,
            catalog,
            &mut RoundDeterminism::with_seed(421),
            round(turn),
        ),
        play,
        1,
        emitter::UID,
    )
    .unwrap()
}

fn recorded(managers: &BattleManagers, owner: i64) -> Option<String> {
    let uid = managers.buff.buff_id_uid(owner, RECORD)?;
    managers
        .buff
        .snapshot(owner, uid)?
        .act_info
        .into_iter()
        .find(|info| info.act_id == Some(RECORD_ACT))?
        .str_param
}

fn emitter_energy(managers: &BattleManagers) -> i32 {
    managers
        .gauge
        .get(inspiration_key(emitter::UID))
        .unwrap()
        .current
}

#[test]
fn highest_energy_committed_hand_records_max_and_real_precast_uses_the_previous_round() {
    let fight = encounter();
    let (mut managers, pool, catalog) = setup(&fight);
    assert!(managers.buff.has_buff_id(10, RECORD));
    assert_eq!(managers.gauge.get(team_energy_key(1)).unwrap().current, 3);
    hand(
        &mut managers,
        &[
            (11, 30610111, 8),
            (10, 30250111, 2),
            (11, 30610112, 5),
            (10, 30250112, 4),
        ],
    );
    let result = commit(&mut managers, &pool, &catalog, 1, Some(0));
    assert_eq!(emitter_energy(&managers), 8);
    assert_eq!(recorded(&managers, 10).as_deref(), Some("1#5"));
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let mut effects = Vec::new();
    crate::test_support::effects(&steps, &mut effects);
    let markers = effects
        .into_iter()
        .filter(|effect| {
            effect.effect_type == Some(EffectType::Buffactinfoupdate as i32)
                && effect.buff_act_info.as_ref().and_then(|info| info.act_id) == Some(RECORD_ACT)
        })
        .collect::<Vec<_>>();
    assert_eq!(markers.len(), 1);
    assert_eq!(markers[0].target_id, Some(10));
    assert_eq!(markers[0].reserve_id, managers.buff.buff_id_uid(10, RECORD));
    assert_eq!(
        markers[0]
            .buff_act_info
            .as_ref()
            .unwrap()
            .str_param
            .as_deref(),
        Some("1#5")
    );
    managers
        .execute_card(CardCommand::ClearEnergy {
            origin: CARD_ENERGY_CLEAR_ORIGIN,
        })
        .unwrap();
    assert_eq!(recorded(&managers, 10).as_deref(), Some("1#5"));
    managers.begin_round();
    hand(&mut managers, &[(11, 30610111, 3)]);
    run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::with_seed(421),
        round(2),
        SetupStage::CardSetup,
        0,
    )
    .unwrap();
    let index = managers
        .card
        .hand()
        .iter()
        .position(|c| c.skill_id == Some(PRECAST) && c.temp_card == Some(true))
        .expect("round two precast");
    let initial = emitter_energy(&managers);
    let result = commit(&mut managers, &pool, &catalog, 2, Some(index));
    assert_eq!(emitter_energy(&managers), initial + 5);
    assert_eq!(recorded(&managers, 10).as_deref(), Some("1#5|2#3"));
    assert_eq!(managers.card.hand()[0].energy, Some(3));
    let gains = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::GaugeChanged(change) if change.origin.key.opcode == 60217 => {
                Some(change.applied_delta)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(gains, [5]);
}

#[test]
fn highest_energy_empty_action_and_empty_hand_write_distinct_rounds_without_stale_credit() {
    let (mut managers, pool, catalog) = setup(&encounter());
    hand(&mut managers, &[(10, 30250111, 4), (11, 30610112, 4)]);
    commit(&mut managers, &pool, &catalog, 1, None);
    assert_eq!(recorded(&managers, 10).as_deref(), Some("1#4"));
    managers.begin_round();
    hand(&mut managers, &[]);
    commit(&mut managers, &pool, &catalog, 2, None);
    assert_eq!(recorded(&managers, 10).as_deref(), Some("1#4|2#0"));
    managers.begin_round();
    hand(&mut managers, &[(10, PRECAST, 0), (10, 30250111, 7)]);
    commit(&mut managers, &pool, &catalog, 3, Some(0));
    assert_eq!(emitter_energy(&managers), 0);
    assert_eq!(recorded(&managers, 10).as_deref(), Some("2#0|3#7"));
}

#[test]
fn highest_energy_reads_one_living_ally_record_and_never_the_other_team_or_current_round() {
    for (record, expected) in [
        ("3#12|2#5", 5),
        ("2#0", 0),
        ("1#6|3#9", 7),
        ("2#bad|bad#4", 7),
    ] {
        let mut fight = encounter();
        let party = &mut fight.attacker.as_mut().unwrap().entitys;
        party[0].passive_skill.clear();
        party[0].buffs.push(with_record(10, 71, record));
        party[1].buffs.push(with_record(11, 72, "2#7"));
        fight.defender.as_mut().unwrap().entitys[0]
            .buffs
            .push(with_record(-1, 73, "2#99"));
        let (mut managers, pool, catalog) = setup(&fight);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: PRECAST,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(10);
        run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::with_seed(421),
                round(3),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        assert_eq!(emitter_energy(&managers), expected, "{record}");
        assert_eq!(recorded(&managers, 10).as_deref(), Some(record));
        assert_eq!(recorded(&managers, -1).as_deref(), Some("2#99"));
    }
}
#[test]
fn regulus_focus_follows_only_the_front_allys_selected_target_on_a_group_attack() {
    for position in [1, 2, 3] {
        let mut fight = encounter();
        let party = &mut fight.attacker.as_mut().unwrap().entitys;
        party[0].passive_skill = vec![228103];
        party[0].position = Some(position);
        party[1].position = Some(if position == 1 { 2 } else { 1 });
        party[1].model_id = Some(3023);
        let mut other = party[1].clone();
        other.uid = Some(12);
        other.position = Some(if position == 3 { 2 } else { 3 });
        party.push(other);
        let enemies = &mut fight.defender.as_mut().unwrap().entitys;
        for slot in [2, 3] {
            let mut enemy = enemies[0].clone();
            enemy.uid = Some(-i64::from(slot));
            enemy.position = Some(slot);
            enemies.push(enemy);
        }
        for target in [-2, -3] {
            let (mut managers, pool, mut catalog) = setup(&fight);
            catalog.extend_roots(crate::test_support::game_data(), [30230131], []);
            let mut rng = RoundDeterminism::with_seed(421);
            run_setup_stage(
                &mut managers,
                &pool,
                &catalog,
                &mut rng,
                round(1),
                SetupStage::RoundStartLate,
                0,
            )
            .unwrap();
            assert_eq!(managers.buff.has_buff_id(11, 228103), position == 2);
            assert_eq!(managers.buff.has_buff_id(12, 228103), position == 3);
            for uid in [-1, -2, -3] {
                assert!(!managers.buff.has_buff_id(uid, 228104));
            }
            let mut invocation: SkillInvocation = SkillRequest {
                source_uid: 11,
                skill_id: 30230131,
            }
            .into();
            invocation.mode = SkillExecutionMode::Active;
            invocation.target = SkillTarget::Explicit(target);
            let action = run_action(
                BattleAccess::new(&mut managers, &pool, &catalog, &mut rng, round(1)),
                [],
                None,
                invocation,
            )
            .unwrap();
            let steps = crate::engine::packet::timeline::project_test(&action.frames).unwrap();
            let mut effects = Vec::new();
            crate::test_support::effects(&steps, &mut effects);
            let marked: Vec<_> = effects
                .iter()
                .filter(|e| e.buff.as_ref().is_some_and(|b| b.buff_id == Some(228104)))
                .map(|e| e.target_id.unwrap())
                .collect();
            assert_eq!(marked, if position == 2 { vec![target] } else { vec![] });
            for uid in [-1, -2, -3] {
                assert!(managers.hp.current(uid) < 100_000);
                assert_eq!(
                    managers.buff.has_buff_id(uid, 228104),
                    position == 2 && uid == target
                );
            }
        }
    }
}

#[test]
fn single_after_attack_grants_follow_the_primary_target() {
    for (carrier, grant) in [
        (25581, 4101),
        (25582, 4101),
        (228103, 228104),
        (401101, 4081),
        (22301621, 22301643),
        (22301622, 22301643),
        (114100402, 4091),
    ] {
        let mut fight = encounter();
        let party = &mut fight.attacker.as_mut().unwrap().entitys;
        party[0].passive_skill.clear();
        party[1].model_id = Some(3020);
        party[1].buffs = vec![BuffInfo {
            count: matches!(carrier, 401101 | 114100402).then_some(1),
            ..held(11, 77, carrier)
        }];
        let enemies = &mut fight.defender.as_mut().unwrap().entitys;
        for slot in [2, 3] {
            let mut enemy = enemies[0].clone();
            enemy.uid = Some(-i64::from(slot));
            enemy.position = Some(slot);
            enemies.push(enemy);
        }
        for (skill_id, target) in [(30200111, -2), (30200111, -3), (30200112, -2)] {
            let (mut managers, pool, mut catalog) = setup(&fight);
            catalog.extend_roots(crate::test_support::game_data(), [skill_id], []);
            let mut rng = RoundDeterminism::with_seed(421);
            let mut invocation: SkillInvocation = SkillRequest {
                source_uid: 11,
                skill_id,
            }
            .into();
            invocation.mode = SkillExecutionMode::Active;
            invocation.target = SkillTarget::Explicit(target);
            let action = run_action(
                BattleAccess::new(&mut managers, &pool, &catalog, &mut rng, round(1)),
                [],
                None,
                invocation,
            )
            .unwrap();
            let steps = crate::engine::packet::timeline::project_test(&action.frames).unwrap();
            let mut effects = Vec::new();
            crate::test_support::effects(&steps, &mut effects);
            let marked: Vec<_> = effects
                .iter()
                .filter(|e| e.buff.as_ref().is_some_and(|b| b.buff_id == Some(grant)))
                .map(|e| e.target_id.unwrap())
                .collect();
            assert_eq!(marked, vec![target], "carrier {carrier}, skill {skill_id}");
            assert_eq!(
                [-1, -2, -3]
                    .into_iter()
                    .filter(|&uid| managers.hp.current(uid) < 100_000)
                    .count(),
                2
            );
            for uid in [-1, -2, -3] {
                assert_eq!(managers.buff.has_buff_id(uid, grant), uid == target);
            }
        }
    }
}
