use super::*;
use crate::engine::{
    event::kind::EventKind,
    manager::gauge::{GaugeCommand, GaugeKey, GaugeOperation},
    mechanic::{bloodtithe, lingering_glow},
};

const ROUND_START: i32 = 30740263;
const ROUND_END: i32 = 30740213;

fn encounter(owner: i64, passives: &[i32]) -> Fight {
    let party = |team, ids: [i64; 4]| {
        let unit = |uid, model, position, current| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            model_id: Some(model),
            position: Some(position),
            current_hp: Some(current),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                attack: Some(1000),
                ..Default::default()
            }),
            passive_skill: if uid == owner {
                passives.to_vec()
            } else {
                vec![]
            },
            ..Default::default()
        };
        FightTeam {
            entitys: vec![
                unit(ids[0], 3074, 1, 7000),
                unit(ids[1], 3001, 2, 5000),
                unit(ids[2], 3002, 3, 2000),
                unit(ids[3], 3003, 4, 0),
            ],
            ..Default::default()
        }
    };
    Fight {
        version: Some(7),
        battle_id: Some(1107),
        cur_round: Some(2),
        attacker: Some(party(1, [10, 11, 12, 13])),
        defender: Some(party(2, [-1, -2, -3, -4])),
        ..Default::default()
    }
}

fn seed_pool(managers: &mut BattleManagers, key: GaugeKey, value: i32) {
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60191, "BloodPoolValueChange"),
    };
    let mut apply = |op| {
        managers
            .gauge
            .execute_command(
                GaugeCommand::new(origin, key, op)
                    .attributed_to(0, key.kind.shared_pool_config_effect()),
            )
            .unwrap();
    };
    apply(GaugeOperation::Enable { max: Some(10_000) });
    if value > 0 {
        apply(GaugeOperation::ChangeValue { delta: value });
    }
}

fn hp(managers: &BattleManagers, ids: [i64; 4]) -> [i32; 4] {
    ids.map(|uid| managers.hp.current(uid))
}

#[test]
fn ezra_round_start_uses_one_team_payment_after_all_targets_at_the_101_stage() {
    let db = crate::test_support::game_data();
    for (team, ids) in [(1, [10, 11, 12, 13]), (2, [-1, -2, -3, -4])] {
        let fight = encounter(ids[0], &[ROUND_START]);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let key = bloodtithe::rule::key(team);
        let opposite = bloodtithe::rule::key(3 - team);
        for (points, qualifies) in [
            (15, true),
            (14, false),
            (0, false),
            (9999, true),
            (10_000, false),
        ] {
            let mut managers = BattleManagers::seeded(&fight);
            seed_pool(&mut managers, key, points);
            seed_pool(&mut managers, opposite, 20);
            let mut rng = RoundDeterminism::with_seed(421);
            rng.enqueue_hidden_crits(ROUND_START, ids[0], [true; 4]);
            managers.attribute.override_ex(
                ids[0],
                &HeroExAttribute {
                    cri_dmg: Some(2000),
                    ..Default::default()
                },
            );
            let mut stage = |managers: &mut BattleManagers, priority| {
                run_setup_stage(
                    managers,
                    &pool,
                    &catalog,
                    &mut rng,
                    TargetContext {
                        current_round: 2,
                        ..Default::default()
                    },
                    SetupStage::RoundStartCondition,
                    priority,
                )
                .unwrap()
            };
            stage(&mut managers, 100);
            assert_eq!(hp(&managers, ids), [7000, 5000, 2000, 0]);
            let action = stage(&mut managers, 101);
            let expected = if qualifies {
                [7600, 6000, 3600, 0]
            } else {
                [7000, 5000, 2000, 0]
            };
            assert_eq!(hp(&managers, ids), expected, "team={team} blood={points}");
            let payments: Vec<_> = action
                .events
                .iter()
                .filter_map(|event| match event {
                    BattleEvent::GaugeChanged(change) if change.key == key => {
                        Some(change.applied_delta)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(payments, if qualifies { vec![-1] } else { vec![] });
            stage(&mut managers, 102);
            assert_eq!(hp(&managers, ids), expected);
            assert_eq!(
                managers.gauge.get(key).unwrap().current,
                points - i32::from(qualifies)
            );
            assert_eq!(managers.gauge.get(opposite).unwrap().current, 20);
            crate::engine::packet::timeline::project_test(&action.frames).unwrap();
        }
    }
}

#[test]
fn ezra_round_end_needs_both_the_owning_teams_blood_and_the_exact_mushroom_count() {
    let db = crate::test_support::game_data();
    for (team, ids, opponent) in [(1, [10, 11, 12, 13], -1), (2, [-1, -2, -3, -4], 10)] {
        let fight = encounter(ids[0], &[ROUND_END]);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::from_fight(db, &fight);
        catalog.extend_roots(db, [30740171, 307401713, 307401723], []);
        for (points, count, crit, rate) in [
            (5, 1, false, 80),
            (5, 2, false, 160),
            (5, 2, true, 208),
            (5, 0, false, 0),
            (4, 2, false, 0),
            (9999, 1, false, 80),
            (10_000, 1, false, 0),
        ] {
            let mut managers = BattleManagers::seeded(&fight);
            let key = bloodtithe::rule::key(team);
            seed_pool(&mut managers, key, points);
            seed_pool(&mut managers, bloodtithe::rule::key(3 - team), 30);
            managers.summon.add(opponent, opponent, 15001, 1, 1);
            for id in [150013, 150023].into_iter().take(count) {
                managers.summon.add(ids[0], ids[0], id, 1, 1);
            }
            managers.attribute.override_ex(
                ids[0],
                &HeroExAttribute {
                    cri_dmg: Some(2000),
                    ..Default::default()
                },
            );
            let mut rng = RoundDeterminism::with_seed(421);
            rng.enqueue_hidden_crits(ROUND_END, ids[0], [crit; 4]);
            let action = run_event(
                &mut managers,
                &pool,
                &catalog,
                &mut rng,
                TargetContext {
                    current_round: 2,
                    ..Default::default()
                },
                BattleEvent::Kind(EventKind::RoundEnd),
            )
            .unwrap();
            assert_eq!(
                hp(&managers, ids),
                [7000, 5000 + 5 * rate, 2000 + 8 * rate, 0],
                "team={team} blood={points} mushrooms={count} critical={crit}"
            );
            assert_eq!(managers.hp.current(opponent), 7000);
            assert_eq!(managers.gauge.get(key).unwrap().current, points);
            crate::engine::packet::timeline::project_test(&action.frames).unwrap();
        }
    }
}

#[test]
fn ezra_mushroom_recovery_and_insight_recovery_coexist_but_glow_cannot_pay_for_either_blood_rule() {
    let db = crate::test_support::game_data();
    let fight = encounter(10, &[307401614, ROUND_END, ROUND_START]);
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::from_fight(db, &fight);
    catalog.extend_roots(db, [307401713], []);
    for blood in [true, false] {
        let mut managers = BattleManagers::seeded(&fight);
        let key = if blood {
            bloodtithe::rule::key(1)
        } else {
            lingering_glow::key(1)
        };
        seed_pool(&mut managers, key, 15);
        managers.summon.add(10, 10, 150013, 1, 1);
        let mut rng = RoundDeterminism::with_seed(421);
        let context = TargetContext {
            current_round: 2,
            ..Default::default()
        };
        run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            context,
            BattleEvent::Kind(EventKind::RoundEnd),
        )
        .unwrap();
        let expected = if blood {
            [7240, 5400, 2640, 0]
        } else {
            [7240, 5000, 2000, 0]
        };
        assert_eq!(hp(&managers, [10, 11, 12, 13]), expected);
        run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            TargetContext {
                current_round: 3,
                ..context
            },
            SetupStage::RoundStartCondition,
            101,
        )
        .unwrap();
        assert_eq!(
            managers.gauge.get(key).unwrap().current,
            if blood { 14 } else { 15 }
        );
        assert_eq!(
            hp(&managers, [10, 11, 12, 13]),
            if blood {
                [7792, 6320, 4112, 0]
            } else {
                expected
            }
        );
    }
}

#[test]
fn cure_correct_applies_to_the_recipient_by_skill_or_status_and_stacks_per_layer() {
    let db = crate::test_support::game_data();
    for (buff, layers, from_skill, from_status) in [
        (6270502, 1, 1200, 600),
        (6270560, 1, 1150, 600),
        (6270585, 1, 1300, 600),
        (6270597, 1, 1500, 600),
        (1053202014, 1, 1200, 600),
        (370002110, 1, 1200, 480),
        (370002130, 1, 800, 720),
        (6305022, 1, 0, 0),
        (104320331, 1, 500, 300),
        (104320331, 2, 0, 0),
    ] {
        let mut fight = encounter(10, &[]);
        let held = |uid, buff_id, layer| BuffInfo {
            uid: Some(uid),
            buff_id: Some(buff_id),
            from_uid: Some(11),
            layer: Some(layer),
            duration: Some(2),
            ..Default::default()
        };
        fight.attacker.as_mut().unwrap().entitys[1].buffs =
            vec![held(81, buff, layers), held(82, 600104, 1)];
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::from_fight(db, &fight);
        catalog.extend_roots(db, [2171003], []);
        let mut rng = RoundDeterminism::with_seed(421);
        rng.enqueue_hidden_crits(2171003, 10, [false; 4]);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 2171003,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(10);
        run_action(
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
        assert_eq!(
            managers.hp.current(11),
            5000 + from_skill,
            "skill {buff}x{layers}"
        );
        assert_eq!(managers.hp.current(10), 8000);
        run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut rng,
            TargetContext::default(),
            BattleEvent::RoundStart,
        )
        .unwrap();
        assert_eq!(
            managers.hp.current(11),
            5000 + from_skill + from_status,
            "status {buff}x{layers}"
        );
    }
}

#[test]
fn cure_correct_ends_with_the_carrier_and_excludes_leech_and_damage_recovery() {
    use crate::engine::{
        damage::{handler, heal_settlement},
        manager::{buff::BuffDurationAdvance, hp::HpCommand},
    };
    let db = crate::test_support::game_data();
    let mut fight = encounter(10, &[]);
    let buff = |uid, id, duration| BuffInfo {
        uid: Some(uid),
        buff_id: Some(id),
        from_uid: Some(11),
        layer: Some(1),
        duration: Some(duration),
        ..Default::default()
    };
    fight.attacker.as_mut().unwrap().entitys[1].buffs =
        vec![buff(81, 370002110, 0), buff(82, 104320331, 1)];
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let rates = |state: &BattleManagers| {
        [
            handler::modified_heal(1000, 10, 11, state, &[]),
            handler::modified_status_heal(1000, 10, 11, state),
            handler::leech_amount(state, 11, 10_000, 100),
        ]
    };
    assert_eq!(rates(&managers), [700, 300, 1000]);
    let advance = BuffDurationAdvance::new(303, vec![11], Some(vec![82])).unwrap();
    managers
        .execute_buff(BuffCommand::AdvanceDuration(advance))
        .unwrap();
    assert_eq!(rates(&managers), [1200, 800, 1000]);
    managers.attribute.override_sp(
        11,
        &sonettobuf::HeroSpAttribute {
            revive: Some(300),
            ..Default::default()
        },
    );
    managers.hp.lose(11, 1000, 0, None).unwrap();
    let ops = heal_settlement::take_settlement_rule_ops(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::with_seed(421),
        TargetContext::default(),
        1,
    );
    assert!(
        matches!(ops.as_slice(), [RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal)))] if heal.target_uid == 11 && heal.amount == 300)
    );
    managers
        .execute_buff(BuffCommand::Remove(BuffRemove {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(90002, "Disperse2"),
            },
            target_uid: 11,
            selector: BuffRemoveSelector::Uid(81),
        }))
        .unwrap();
    assert_eq!(rates(&managers), [1000, 1000, 1000]);
}

#[test]
fn ezra_receives_the_tier_three_bonus_once_on_the_noncritical_round_start_heal() {
    let db = crate::test_support::game_data();
    let fight = encounter(10, &[30740253, ROUND_START]);
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    let key = bloodtithe::rule::key(1);
    seed_pool(&mut managers, key, 15);
    for (stage, priority) in [
        (SetupStage::EnterFight, 0),
        (SetupStage::RoundStartCondition, 101),
    ] {
        run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::with_seed(421),
            TargetContext::default(),
            stage,
            priority,
        )
        .unwrap();
    }
    assert!(managers.buff.has_buff_id(10, 6270502));
    assert_eq!(hp(&managers, [10, 11, 12, 13]), [7720, 6000, 3600, 0]);
    assert_eq!(managers.gauge.get(key).unwrap().current, 14);
}
