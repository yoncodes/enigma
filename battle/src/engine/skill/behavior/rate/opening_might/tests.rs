use super::*;
use crate::engine::skill::{condition::parse_conditions, effect::SkillEffectCatalog};

#[test]
fn opening_might_requires_authored_self_selectors_and_positive_condition() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_game_db(db);
    let configured = &catalog.get(31470152).unwrap().slots[0];
    assert!(is_self_opening(configured));

    let mut inherited = configured.clone();
    inherited.target_from_condition = true;
    assert!(!is_self_opening(&inherited));

    let mut negated = configured.clone();
    negated.conditions = parse_conditions(db, "201!");
    assert!(matches!(
        negated.conditions[0].kind,
        ParsedConditionKind::Not(_)
    ));
    assert!(!is_self_opening(&negated));
}

#[test]
fn opening_might_emits_self_opening_attack_and_might_modifiers_for_109400122() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_game_db(db);
    let effect = catalog.get(109400122).unwrap();
    let managers = crate::engine::manager::BattleManagers::default();
    let pool = crate::engine::skill::target::TargetPool::default();
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 30530167,
        target_uid: -3,
        target_uids: vec![-3],
        attacked_target_uids: Vec::new(),
        phase: SkillPhase::SourceOpening,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 0,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: crate::engine::skill::action::SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });
    let context = BehaviorOpContext {
        source_uid: 10,
        source_team: 1,
        target_uid: 10,
        active_skill_id: 30530167,
        transfer_count: 1,
        event: Some(&event),
        managers: &managers,
        pool: &pool,
        determinism: &mut determinism,
        modifiers: &mut modifiers,
        target: &mut target,
    };

    let actual = effect.slots[..3]
        .iter()
        .map(|slot| operation(&context, slot).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        actual,
        vec![
            RuleOp::ApplyOpeningMight {
                action: SkillRequest {
                    source_uid: 10,
                    skill_id: 30530167,
                },
                attribute: AttrId::Attack,
                delta: 50,
            },
            RuleOp::ApplyOpeningMight {
                action: SkillRequest {
                    source_uid: 10,
                    skill_id: 30530167,
                },
                attribute: AttrId::IncantationMight,
                delta: -150,
            },
            RuleOp::ApplyOpeningMight {
                action: SkillRequest {
                    source_uid: 10,
                    skill_id: 30530167,
                },
                attribute: AttrId::UltimateMight,
                delta: -150,
            },
        ]
    );
}
