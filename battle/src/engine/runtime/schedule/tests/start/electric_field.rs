use super::*;
use crate::engine::{
    event::payload::BattleEvent,
    manager::field::FieldChangeKind,
    skill::effect::slot::{ParsedBehavior, ParsedSkillEffect},
};

#[test]
fn electric_field_precedes_both_sides_early_opening_rules() {
    check_opening_field_order(true);
}

#[test]
fn incomplete_electric_field_absence_uses_the_regular_setup_pass() {
    check_opening_field_order(false);
}

fn check_opening_field_order(full_absence: bool) {
    init_config();
    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            cloth_id: Some(6),
            entitys: vec![entity(10, 1, vec![116331900, 31350161])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, vec![103374116])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    if !full_absence {
        let mut effect = catalog.get(31350161).unwrap().clone();
        effect.slots[1].conditions.truncate(1);
        let compiled_route =
            crate::engine::skill::rule::route::ConditionRoute::compile_for_behavior(
                &effect.slots[1].conditions,
                &effect.slots[1].behavior.spec,
            );
        assert!(compiled_route.is_ok());
        effect.slots[1].compiled_route = compiled_route;
        catalog.insert(effect);
    }
    let mut early_ally_rule = catalog.get(116331900).unwrap().clone();
    early_ally_rule.slots[0].condition_target = TargetRequest::self_only();
    early_ally_rule.slots[0].target = TargetRequest::self_only();
    early_ally_rule.slots[0].target_from_condition = false;
    catalog.insert(early_ally_rule);
    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let receipts = opening
        .outcomes
        .iter()
        .enumerate()
        .filter_map(|(index, outcome)| match outcome {
            RuleOutcome::Card(change) if change.hand_limit == Some((0, 5)) => Some(index),
            _ => None,
        })
        .collect::<Vec<_>>();
    let field = opening.outcomes.iter().position(|outcome| matches!(
        outcome, RuleOutcome::Field(change) if change.kind == FieldChangeKind::Deployed && change.after.is_some_and(|state| state.definition.field_id == 30001)
    )).expect("missing committed opening electric field");
    assert_eq!(receipts.len(), 1);
    assert_eq!(managers.card.tuning_hand_limit_bonus(), 1);
    assert!(
        receipts[0] < field,
        "tuning limit committed after the opening field"
    );

    let deployment = opening
        .events
        .iter()
        .enumerate()
        .filter_map(|(i, event)| match event {
            BattleEvent::FieldChanged(change)
                if change.kind == FieldChangeKind::Deployed && change.field_id == 30001 =>
            {
                Some(i)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(deployment.len(), 1);
    assert_eq!(managers.field.get(1).unwrap().create_uid, 10);
    let ally_grant = opening
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 116331900),
        )
        .unwrap_or_else(|| panic!("no opening grant for 116331900"));
    if full_absence {
        assert!(
            deployment[0] < ally_grant,
            "116331900 was granted before the field"
        );
        let side_grant = opening
            .events
            .iter()
            .position(|event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 103374118))
            .unwrap_or_else(|| panic!("no opening grant for 103374118"));
        assert!(
            deployment[0] < side_grant,
            "103374118 was granted before the field"
        );
    } else {
        assert!(
            ally_grant < deployment[0],
            "incomplete absence field was moved before ordinary setup"
        );
    }
}

#[test]
fn opening_electric_field_admission_uses_exact_absence_keys() {
    init_config();
    let managers = BattleManagers::seeded(&Fight::default());
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut slot = catalog.get(31350161).unwrap().slots[1].clone();
    let key = crate::engine::skill::condition::registry::ROUND_START_ELECTRIC_FIELD_ABSENCE_KEY;
    assert!(slot.admits_opening_electric_field(key, managers.catalog()));
    slot.conditions.reverse();
    assert!(slot.admits_opening_electric_field(key, managers.catalog()));
    for opcode in [544005, 544203, 544402] {
        let mut other = slot.clone();
        for condition in &mut other.conditions {
            condition.opcode = opcode;
        }
        assert!(
            !other.admits_opening_electric_field(key, managers.catalog()),
            "same-kind condition {opcode} must stay outside the opening field pass"
        );
    }
}

#[test]
fn electric_field_attached_after_the_early_pass_still_runs() {
    use crate::engine::fight::rules::{ATTACKER_SIDE_UID, OwnedBattleSkill};

    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.battle_rule.extend_owned_skills([OwnedBattleSkill {
        owner_uid: ATTACKER_SIDE_UID,
        skill_id: 8,
    }]);
    let source = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut grant = source.get(103374116).unwrap().slots[2].clone();
    grant.behavior = ParsedBehavior::new(1, "AddBuff", vec![423611]);
    grant.target = TargetRequest {
        code: 101,
        raw: Vec::new(),
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 8,
        slots: vec![grant],
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 423621,
        slots: vec![source.get(31350161).unwrap().slots[1].clone()],
    });
    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    let grant = opening
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 423611),
        )
        .unwrap();
    let deployment = opening
        .events
        .iter()
        .position(|event| {
            matches!(event, BattleEvent::FieldChanged(change) if change.kind == FieldChangeKind::Deployed)
        })
        .unwrap();
    assert!(grant < deployment);
    assert_eq!(managers.field.get(1).unwrap().create_uid, 10);
}

#[test]
fn electric_field_redeployment_precedes_early_round_start_rules_on_later_rounds() {
    init_config();
    let entity = |uid, team_type, passive_skill| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, vec![31320140])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, vec![103374116])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());

    let settled = crate::engine::runtime::schedule::start::settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 4,
            ..Default::default()
        },
        &[],
    )
    .unwrap();

    let deployments = settled
        .steps
        .events
        .iter()
        .enumerate()
        .filter_map(|(index, event)| match event {
            BattleEvent::FieldChanged(change)
                if change.kind == FieldChangeKind::Deployed && change.field_id == 30001 =>
            {
                Some(index)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(deployments.len(), 1);
    let early_grant = settled
        .steps
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::BuffAdded(change) if change.buff_id == 103374118),
        )
        .expect("missing early round-start marker 103374118");
    assert!(
        deployments[0] < early_grant,
        "initial electric field redeployment must precede early round-start rules on later rounds"
    );
}
