use sonettobuf::effect_type_enum::EffectType;

use super::*;
use crate::engine::{
    event::bus::EventBus,
    packet::timeline::project_change_for_test,
    runtime::determinism::SkillTargetChoice,
    runtime::{change::BattleChange, executor::execute_rule_op},
};

#[test]
fn scylla_ultimate_moves_its_configured_random_target_after_hit() {
    crate::test_support::init_config();
    let combatant = |uid, team_type, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(position),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            defense: Some(500),
            mdefense: Some(500),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                combatant(10, 1, 1),
                combatant(11, 1, 2),
                combatant(12, 1, 3),
                combatant(13, 1, 4),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![combatant(-1, 2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([SkillTargetChoice {
        skill_id: 119_391_046,
        source_uid: -1,
        target_code: 206,
        targets: vec![13],
        additional_targets: Vec::new(),
        crit_targets: Vec::new(),
        additional_crit_targets: Vec::new(),
    }]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -1,
        skill_id: 119_391_046,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    let mut execution = SkillExecution::new(TargetContext::default());

    let command = loop {
        let phase = invocation.phase.unwrap_or(SkillPhase::Immediate);
        let emission = emit_ops(
            invocation,
            &managers,
            &pool,
            &catalog,
            &mut determinism,
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .unwrap();
        if let Some(command) = emission
            .ops
            .into_iter()
            .find_map(|emission| match emission.op {
                RuleOp::Command(BattleCommand::MoveFront(command)) => Some(command),
                _ => None,
            })
        {
            assert_eq!(phase, SkillPhase::AfterHit);
            break command;
        }
        invocation = emission
            .continuation
            .expect("configured ultimate reaches its after-hit movement");
    };

    assert_eq!(command.target_uid, 13);
    assert_eq!(command.distance, 2);
    let outcome = execute_rule_op(
        &mut managers,
        &mut EventBus::default(),
        &mut determinism,
        RuleOp::Command(BattleCommand::MoveFront(command)),
    )
    .unwrap();
    let committed = outcome.changes();
    let [change] = committed.as_slice() else {
        panic!("movement produces one committed change")
    };
    let BattleChange::MoveFront(changes) = change else {
        panic!("movement keeps its semantic change")
    };

    assert_eq!(managers.entity.snapshot(10).unwrap().position, Some(1));
    assert_eq!(managers.entity.snapshot(11).unwrap().position, Some(3));
    assert_eq!(managers.entity.snapshot(12).unwrap().position, Some(4));
    assert_eq!(managers.entity.snapshot(13).unwrap().position, Some(2));
    let effects = project_change_for_test(change).unwrap();
    assert_eq!(effects[0].target_id, Some(13));
    assert_eq!(effects[0].effect_type, Some(EffectType::Movefront as i32));
    assert_eq!(effects[0].effect_num, Some(2));
    assert_eq!(effects[0].config_effect, Some(0));
    assert_eq!(effects[0].reserve_str.as_deref(), Some("12#4|11#3"));
    assert_eq!(changes.target.before, 4);
}

#[test]
fn move_back_swaps_living_neighbors_across_an_empty_position() {
    use crate::engine::{
        manager::entity::position::MoveBackCommand,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let combatant = |uid, position, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![
                combatant(-3, 1, 1000),
                combatant(-5, 2, 1000),
                combatant(-6, 3, 0),
                combatant(-4, 4, 1000),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let command = MoveBackCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60062, "MoveBack"),
        },
        target_uid: -5,
        distance: 1,
    };
    let mut events = EventBus::default();
    let mut determinism = RoundDeterminism::default();
    let mut execute = |managers: &mut BattleManagers| {
        execute_rule_op(
            managers,
            &mut events,
            &mut determinism,
            RuleOp::Command(BattleCommand::MoveBack(command)),
        )
        .unwrap()
        .changes()
    };
    let changes = execute(&mut managers);
    let [change @ BattleChange::MoveBack(swap)] = changes.as_slice() else {
        panic!("expected a single committed swap");
    };
    assert_eq!(swap.origin, command.origin);
    assert_eq!(swap.target.before, 2);
    assert_eq!(managers.entity.snapshot(-3).unwrap().position, Some(1));
    assert_eq!(managers.entity.snapshot(-5).unwrap().position, Some(4));
    assert_eq!(managers.entity.snapshot(-6).unwrap().position, Some(3));
    assert_eq!(managers.entity.snapshot(-4).unwrap().position, Some(2));
    let effects = project_change_for_test(change).unwrap();
    assert_eq!(effects[0].target_id, Some(-5));
    assert_eq!(effects[0].effect_type, Some(EffectType::Moveback as i32));
    assert_eq!(effects[0].effect_num, Some(4));
    assert_eq!(effects[0].config_effect, Some(0));
    assert_eq!(effects[0].reserve_str.as_deref(), Some("-4#2"));
    assert!(execute(&mut managers).is_empty());
}

#[test]
fn move_front_skips_emission_when_target_is_already_at_front_position() {
    use crate::engine::{
        manager::entity::position::MoveFrontCommand,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let combatant = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        position: Some(position),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![combatant(10, 1), combatant(11, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let mut determinism = RoundDeterminism::default();
    let outcome = execute_rule_op(
        &mut managers,
        &mut events,
        &mut determinism,
        RuleOp::Command(BattleCommand::MoveFront(MoveFrontCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60061, "MoveFront"),
            },
            target_uid: 10,
            distance: 1,
        })),
    )
    .unwrap();

    assert!(outcome.changes().is_empty());
    assert!(events.is_empty());
    assert_eq!(managers.entity.snapshot(10).unwrap().position, Some(1));
    assert_eq!(managers.entity.snapshot(11).unwrap().position, Some(2));
}

#[test]
fn move_back_distance_two_shifts_two_positions_and_clamps_at_back() {
    use crate::engine::{
        manager::entity::position::MoveBackCommand,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let combatant = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        position: Some(position),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                combatant(10, 1),
                combatant(20, 2),
                combatant(30, 3),
                combatant(40, 4),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut events = EventBus::default();
    let mut determinism = RoundDeterminism::default();
    let command = |target_uid| MoveBackCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60062, "MoveBack"),
        },
        target_uid,
        distance: 2,
    };

    // Full 2-position shift (1 -> 3): 20 moves 2->1 and 30 moves 3->2.
    let changes = execute_rule_op(
        &mut managers,
        &mut events,
        &mut determinism,
        RuleOp::Command(BattleCommand::MoveBack(command(10))),
    )
    .unwrap()
    .changes();
    assert_eq!(changes.len(), 1);
    assert_eq!(managers.entity.snapshot(20).unwrap().position, Some(1));
    assert_eq!(managers.entity.snapshot(30).unwrap().position, Some(2));
    assert_eq!(managers.entity.snapshot(10).unwrap().position, Some(3));
    assert_eq!(managers.entity.snapshot(40).unwrap().position, Some(4));
    let effects = project_change_for_test(&changes[0]).unwrap();
    assert_eq!(effects[0].target_id, Some(10));
    assert_eq!(effects[0].effect_type, Some(EffectType::Moveback as i32));
    assert_eq!(effects[0].effect_num, Some(3));
    assert_eq!(effects[0].reserve_str.as_deref(), Some("20#1|30#2"));

    // Clamped 2-position shift from pos 3 -> pos 4: 40 moves 4->3.
    let clamped = execute_rule_op(
        &mut managers,
        &mut events,
        &mut determinism,
        RuleOp::Command(BattleCommand::MoveBack(command(10))),
    )
    .unwrap()
    .changes();
    assert_eq!(clamped.len(), 1);
    assert_eq!(managers.entity.snapshot(40).unwrap().position, Some(3));
    assert_eq!(managers.entity.snapshot(10).unwrap().position, Some(4));
    let effects = project_change_for_test(&clamped[0]).unwrap();
    assert_eq!(effects[0].effect_num, Some(4));
    assert_eq!(effects[0].reserve_str.as_deref(), Some("40#3"));

    // Already at back (pos 4): clean no-op.
    assert!(
        execute_rule_op(
            &mut managers,
            &mut events,
            &mut determinism,
            RuleOp::Command(BattleCommand::MoveBack(command(10))),
        )
        .unwrap()
        .changes()
        .is_empty()
    );
}
