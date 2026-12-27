use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::BattleManagers,
    runtime::determinism::{CatapultChoice, RoundDeterminism},
    skill::{
        action::SkillModifiers,
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn captured_hops_preserve_legal_grants_and_the_natural_draw_count() {
    crate::test_support::init_config();
    let skill_id = 30980111;
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
    let behavior = &catalog.get(skill_id).unwrap().slots[0].behavior;
    let spec = CatapultSpec::parse(behavior).unwrap();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2, -3, -4].map(|uid| entity(uid, 2)).to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let run = |determinism: &mut RoundDeterminism| {
        emit(
            &mut BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: skill_id,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism,
                modifiers: &mut SkillModifiers::default(),
                target: &mut TargetContext::default(),
            },
            behavior,
        )
        .unwrap()
        .into_iter()
        .filter_map(|op| match op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(grant))) => {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    let choice = |hops| CatapultChoice {
        rule: spec.rule,
        source_uid: 10,
        initial_target: -1,
        hops,
    };
    let mut natural = RoundDeterminism::default();
    let natural_recipients = run(&mut natural);
    let mut replay = RoundDeterminism::default();
    replay.replace_catapult_choices(vec![choice(vec![-3, -4])]);
    assert_eq!(run(&mut replay), [-1, -1, -3, -4]);
    let mut invalid = RoundDeterminism::default();
    invalid.replace_catapult_choices(vec![choice(vec![-3, -3])]);
    assert_eq!(run(&mut invalid), natural_recipients);
    let next_draw = natural.lua_random_index(1000);
    assert_eq!(replay.lua_random_index(1000), next_draw);
    assert_eq!(invalid.lua_random_index(1000), next_draw);
}

#[test]
fn emits_trailing_catapult_buff_markers_for_each_delivery() {
    crate::test_support::init_config();
    let skill_id = 30980111;
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
    let behavior = &catalog.get(skill_id).unwrap().slots[0].behavior;
    let spec = CatapultSpec::parse(behavior).unwrap();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-1, -2, -3].map(|uid| entity(uid, 2)).to_vec(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    determinism.replace_catapult_choices(vec![CatapultChoice {
        rule: spec.rule,
        source_uid: 10,
        initial_target: -1,
        hops: vec![-2, -3],
    }]);

    let ops = emit(
        &mut BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: skill_id,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut SkillModifiers::default(),
            target: &mut TargetContext::default(),
        },
        behavior,
    )
    .unwrap();

    let markers = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::EffectMarker(marker) => Some(marker),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        markers,
        vec![
            &crate::engine::skill::rule::output::EffectMarker::new(
                -1,
                sonettobuf::effect_type_enum::EffectType::Catapultbuff as i32,
                1,
                0,
            )
            .with_reserve_id(2),
            &crate::engine::skill::rule::output::EffectMarker::new(
                -2,
                sonettobuf::effect_type_enum::EffectType::Catapultbuff as i32,
                2,
                0,
            )
            .with_reserve_id(1),
            &crate::engine::skill::rule::output::EffectMarker::new(
                -3,
                sonettobuf::effect_type_enum::EffectType::Catapultbuff as i32,
                3,
                0,
            )
            .with_reserve_id(1),
        ]
    );
    assert!(
        ops[ops.len() - 3..]
            .iter()
            .all(|op| matches!(op, RuleOp::EffectMarker(_)))
    );
}
