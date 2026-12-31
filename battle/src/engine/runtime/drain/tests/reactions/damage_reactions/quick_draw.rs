use super::*;
use crate::engine::manager::hp::HurtDamageFromType;

const ACID: i32 = 31030122;
const SHRAPNEL: i32 = 31030123;
const DEFENSE_DOWN: i32 = 31030124;
const QUICK_DRAW: i32 = 31030125;
const COUNTER: i32 = 31030124;
const ENHANCED_DRAW: i32 = 31030126;
const ENHANCED_COUNTER: i32 = 31030125;
const SINGLE: i32 = 30610111;
const GROUP: i32 = 30290131;
const SUPPORT: i32 = 30730241;

fn unit(uid: i64, team: i32, position: i32) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(50_000),
        attr: Some(HeroAttribute {
            hp: Some(50_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn duncan(uid: i64, team: i32) -> FightEntityInfo {
    FightEntityInfo {
        model_id: Some(3103),
        passive_skill: vec![31030140],
        ..unit(uid, team, 1)
    }
}

fn battle(
    holder: FightEntityInfo,
    enemy: FightEntityInfo,
) -> (BattleManagers, TargetPool, SkillEffectCatalog) {
    let db = crate::test_support::game_data();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![holder, unit(11, 1, 2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy, unit(-2, 2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    (
        BattleManagers::seeded(&fight),
        TargetPool::from_fight(&fight),
        SkillEffectCatalog::from_fight(db, &fight),
    )
}

fn cast(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    source_uid: i64,
    skill_id: i32,
    target: i64,
) -> DrainResult {
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid,
        skill_id,
    });
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(target);
    let mut rng = RoundDeterminism::with_seed(421);
    rng.enqueue_hidden_crits(skill_id, source_uid, [false; 2]);
    let result = run_action(
        BattleAccess::new(managers, pool, catalog, &mut rng, TargetContext::default()),
        [],
        None,
        invocation,
    )
    .unwrap();
    crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    result
}

#[test]
fn quick_draw_loads_the_veteran_rounds_then_counters_once_before_damage() {
    for (first, stance, counter, damage) in [
        (31030121, QUICK_DRAW, COUNTER, 2000),
        (31030126, ENHANCED_DRAW, ENHANCED_COUNTER, 3000),
    ] {
        for (rank, rounds) in [(0, 2), (1, 3), (2, 5)] {
            let mut holder = duncan(10, 1);
            holder.skill_group2 = vec![first, first + 1, first + 2];
            let mut enemy = unit(-1, 2, 1);
            enemy.skill_group1 = vec![SINGLE];
            let (mut managers, pool, catalog) = battle(holder, enemy);
            cast(&mut managers, &pool, &catalog, 10, first + rank, 10);
            assert!(
                managers
                    .buff
                    .active_for(10)
                    .any(|buff| buff.buff_id == Some(stance) && buff.duration == Some(2))
            );
            let acid = managers.buff.buff_id_amount(10, ACID);
            let shrapnel = managers.buff.buff_id_amount(10, SHRAPNEL);
            assert_eq!(
                acid + shrapnel,
                rounds,
                "rank {rank}, acid {acid}, shrapnel {shrapnel}"
            );
            assert!(acid > 0 && shrapnel > 0);
            let result = cast(&mut managers, &pool, &catalog, -1, SINGLE, 10);
            let hits = result
                .events
                .iter()
                .filter_map(|event| match event {
                    BattleEvent::Hit(hit) if hit.damage_from == HurtDamageFromType::Skill => {
                        Some((hit.source_uid, hit.target_uid, hit.skill_id, hit.amount))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(hits, [(10, -1, counter, damage), (-1, 10, SINGLE, 2000)]);
            assert_eq!(50_000 - managers.hp.current(-1), damage + 500);
            assert_eq!(managers.hp.current(-2), 50_000);
            assert!(
                managers
                    .buff
                    .active_for(-1)
                    .any(|buff| buff.buff_id == Some(DEFENSE_DOWN) && buff.duration == Some(2))
            );
            assert_eq!(managers.buff.buff_id_amount(10, ACID), acid - 1);
            assert_eq!(managers.buff.buff_id_amount(10, SHRAPNEL), shrapnel - 1);
        }
    }
}

#[test]
fn quick_draw_needs_ammunition_and_an_attack_targeting_the_holder() {
    for (armed, ready, incoming, target, expected) in [
        (true, true, SINGLE, 10, true),
        (true, true, GROUP, 11, true),
        (false, true, SINGLE, 10, false),
        (true, false, SINGLE, 10, false),
        (true, true, SINGLE, 11, false),
        (true, true, SUPPORT, -1, false),
        (true, true, COUNTER, 10, false),
    ] {
        for (stance, counter, base) in [
            (QUICK_DRAW, COUNTER, 2000),
            (ENHANCED_DRAW, ENHANCED_COUNTER, 3000),
        ] {
            for ammo in [ACID, SHRAPNEL] {
                let mut holder = duncan(10, 1);
                if ready {
                    holder.buffs.push(BuffInfo {
                        uid: Some(101),
                        from_uid: Some(10),
                        buff_id: Some(stance),
                        duration: Some(2),
                        ..Default::default()
                    });
                }
                if armed {
                    holder.buffs.push(BuffInfo {
                        uid: Some(102),
                        from_uid: Some(10),
                        buff_id: Some(ammo),
                        count: Some(1),
                        ..Default::default()
                    });
                }
                let mut enemy = unit(-1, 2, 1);
                enemy.skill_group1 = vec![incoming];
                let (mut managers, pool, catalog) = battle(holder, enemy);
                let result = cast(&mut managers, &pool, &catalog, -1, incoming, target);
                let shots = result
                    .events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            BattleEvent::SkillAction(action)
                                if action.phase == SkillPhase::HitPassives
                                    && action.source_uid == 10
                                    && action.skill_id == counter
                                    && action.target_uid == -1
                        )
                    })
                    .count();
                assert_eq!(
                    shots,
                    usize::from(expected),
                    "incoming {incoming}, target {target}, ammo {ammo}"
                );
                assert_eq!(managers.buff.has_buff_id(10, ammo), armed && !expected);
                assert_eq!(
                    managers.buff.has_buff_id(-1, DEFENSE_DOWN),
                    expected && ammo == ACID
                );
                let bonus = if ammo == SHRAPNEL { 500 } else { 0 };
                let damage = if expected { base + bonus } else { 0 };
                assert_eq!(50_000 - managers.hp.current(-1), damage);
            }
        }
    }
}

#[test]
fn quick_draw_does_not_chain_between_two_armed_holders() {
    let mut holder = duncan(10, 1);
    let mut enemy = duncan(-1, 2);
    for fighter in [&mut holder, &mut enemy] {
        fighter.skill_group1 = vec![31030111];
        fighter.skill_group2 = vec![31030123];
    }
    let (mut managers, pool, catalog) = battle(holder, enemy);
    for uid in [10, -1] {
        cast(&mut managers, &pool, &catalog, uid, 31030123, uid);
    }
    let result = cast(&mut managers, &pool, &catalog, -1, 31030111, 10);
    let counters = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::SkillAction(action)
                if action.phase == SkillPhase::HitPassives && action.skill_id == COUNTER =>
            {
                Some((action.source_uid, action.target_uid))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(counters, [(10, -1)]);
    for uid in [10, -1] {
        assert_eq!(
            managers.buff.buff_id_amount(uid, ACID) + managers.buff.buff_id_amount(uid, SHRAPNEL),
            3
        );
    }
}

#[test]
fn quick_draw_shrapnel_follows_each_hit_but_spends_once() {
    for (buff, count, layers, bonus) in [
        (SHRAPNEL, 1, 1, 500),
        (SHRAPNEL, 3, 1, 500),
        (109350212, 0, 3, 1500),
    ] {
        let mut holder = duncan(10, 1);
        holder.skill_group1 = vec![31030111];
        holder.skill_group2 = vec![SUPPORT];
        holder.buffs.push(BuffInfo {
            uid: Some(101),
            from_uid: Some(11),
            buff_id: Some(buff),
            count: Some(count),
            layer: Some(layers),
            duration: Some(if count > 0 { -1 } else { 2 }),
            ..Default::default()
        });
        let (mut managers, pool, catalog) = battle(holder, unit(-1, 2, 1));
        cast(&mut managers, &pool, &catalog, 10, SUPPORT, 10);
        let before = if count > 0 { count } else { layers };
        assert_eq!(managers.buff.buff_id_amount(10, buff), before);
        let result = cast(&mut managers, &pool, &catalog, 10, 31030111, -1);
        for target in [-1, -2] {
            assert_eq!(50_000 - managers.hp.current(target), 700 + bonus);
        }
        assert_eq!(
            managers.buff.buff_id_amount(10, buff),
            before - i32::from(count > 0)
        );
        let packets = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        let mut effects = Vec::new();
        crate::test_support::effects(&packets, &mut effects);
        assert_eq!(
            effects
                .iter()
                .filter_map(|effect| effect.hurt_info.as_ref())
                .filter(|hurt| hurt.buff_act_id == Some(828))
                .count(),
            2
        );
    }
}
