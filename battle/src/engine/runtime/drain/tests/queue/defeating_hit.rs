use super::*;
use sonettobuf::effect_type_enum::EffectType;

const ATTACK: i32 = 31050112;

fn defeat_charged_target(
    another_enemy: bool,
) -> (DrainResult, BattleManagers, TargetPool, SkillEffectCatalog) {
    crate::test_support::init_config();
    let entity = |uid, position, hp, atk| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(atk),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut fight = Fight {
        battle_id: Some(1),
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 1_000, 1_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![
                    BuffInfo {
                        uid: Some(40),
                        buff_id: Some(312451011),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(41),
                        buff_id: Some(302),
                        from_uid: Some(-1),
                        count: Some(2),
                        ..Default::default()
                    },
                ],
                ..entity(-1, 1, 100, 0)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    if another_enemy {
        fight
            .defender
            .as_mut()
            .unwrap()
            .entitys
            .push(entity(-2, 2, 10_000, 0));
    }
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ATTACK], []);
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: ATTACK,
            }
            .into()
        },
    )
    .unwrap();
    (result, managers, pool, catalog)
}

#[test]
fn gash_reports_the_hit_that_defeats_the_last_enemy() {
    let (result, mut managers, pool, catalog) = defeat_charged_target(false);
    assert!(managers.terminal_outcome().is_some());
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let action = steps
        .iter()
        .find(|step| step.act_id == Some(ATTACK))
        .unwrap();
    let defeat = action
        .act_effect
        .iter()
        .position(|effect| effect.effect_type == Some(EffectType::Dead as i32))
        .unwrap();
    assert_one_sturdiness_charge_before_defeat(action);
    let mut receipts = action
        .act_effect
        .iter()
        .enumerate()
        .filter_map(|(index, effect)| {
            let child = effect.fight_step.as_ref()?;
            (child.act_id == Some(312451011)).then_some((index, child))
        });
    let (receipt, gash) = receipts.next().expect("the settled hit reports Gash");
    assert!(receipts.next().is_none());
    assert!(defeat < receipt);
    assert_eq!(gash.from_id, Some(10));
    assert_eq!(gash.to_id, Some(-1));
    let [marker] = gash.act_effect.as_slice() else {
        panic!("Gash emitted more than its receipt");
    };
    assert_eq!(marker.effect_type, Some(EffectType::Dot as i32));
    assert_eq!(marker.buff_act_id, Some(721));

    let hit = result
        .events
        .iter()
        .find_map(|event| match event {
            BattleEvent::Hit(hit) if hit.target_uid == -1 => Some(*hit),
            _ => None,
        })
        .unwrap();
    assert!(hit.defeat.is_some());
    assert_terminal_receipt_scope(&mut managers, &pool, &catalog, hit);
}

#[test]
fn a_lethal_hit_spends_one_sturdiness_charge_when_another_enemy_survives() {
    let (result, managers, _, _) = defeat_charged_target(true);
    assert!(managers.hp.current(-2) > 0);
    assert!(managers.terminal_outcome().is_none());
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let action = steps
        .iter()
        .find(|step| step.act_id == Some(ATTACK))
        .unwrap();
    assert_one_sturdiness_charge_before_defeat(action);
}

fn assert_one_sturdiness_charge_before_defeat(action: &sonettobuf::FightStep) {
    let defeat = action
        .act_effect
        .iter()
        .position(|effect| effect.effect_type == Some(EffectType::Dead as i32))
        .unwrap();
    let mut charges = action
        .act_effect
        .iter()
        .enumerate()
        .filter_map(|(index, effect)| {
            let child = effect.fight_step.as_ref()?;
            (child.act_id == Some(302)).then_some((index, child))
        });
    let (charge, sturdiness) = charges.next().expect("the lethal hit consumes Sturdiness");
    let duplicate = charges.next();
    assert!(
        duplicate.is_none(),
        "unexpected second charge: {duplicate:?}"
    );
    assert!(charge < defeat);
    let [update] = sturdiness.act_effect.as_slice() else {
        panic!("the lethal hit must spend exactly one charge");
    };
    assert_eq!(update.effect_type, Some(EffectType::Buffupdate as i32));
    assert_eq!(update.buff.as_ref().and_then(|buff| buff.count), Some(1));
}

fn assert_terminal_receipt_scope(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    hit: crate::engine::event::payload::HitEvent,
) {
    use crate::engine::{
        event::payload::HitEvent,
        manager::hp::{HpCommand, HpLoss},
    };
    use sonettobuf::effect_type_enum::EffectType;
    use std::{cell::RefCell, collections::VecDeque, rc::Rc};

    let key = DefinitionKey::new(721, "DotNoLimit");
    let owner = FrameOwner::BuffAct {
        owner_uid: -1,
        source_uid: 10,
        buff_uid: 40,
        buff_id: 312451011,
        key,
    };
    let marker = RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult::new(
        -1,
        EffectType::Dot as i32,
        312451011,
        721,
    ));
    let sibling = RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key,
        },
        source_uid: 10,
        target_uid: 10,
        amount: 20,
        config_effect: 0,
        hurt: None,
    })));
    for (candidate, expected_receipt) in [
        (
            HitEvent {
                defeat: None,
                ..hit
            },
            false,
        ),
        (hit, true),
    ] {
        let frame_group = Rc::new(RefCell::new(None));
        let mut queue: VecDeque<_> = [marker.clone(), sibling.clone()]
            .into_iter()
            .map(|op| QueuedOp {
                op,
                trigger: SkillOpTrigger::Event(BattleEvent::Hit(candidate)),
                skill_execution: None,
                frame_path: None,
                parent_path: None,
                frame_group: Some(frame_group.clone()),
                independent_parent_group: None,
                frame_owner: Some(owner.clone()),
                subscriber: Some(SubscriberContext::new(-1)),
                caster_frame: None,
            })
            .collect();
        let result = drain_queue(
            BattleAccess::new(
                managers,
                pool,
                catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            &mut queue,
            Vec::new(),
            DefenderCardCleanupOwner::DeathAction,
        )
        .unwrap();
        assert_eq!(
            result
                .outcomes
                .iter()
                .any(|outcome| matches!(outcome, RuleOutcome::BuffFeatureMarker(_))),
            expected_receipt
        );
        assert_eq!(managers.hp.current(10), 1_000);
    }
}
