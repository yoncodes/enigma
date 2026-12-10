use super::*;
use crate::engine::skill::action::SkillTrigger;

#[test]
fn ultimate_repeat_rolls_for_destinations_once_per_independent_cast() {
    crate::test_support::init_config();
    let ultimate = 31460131;
    let echo = 108280075;
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(1_000),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    ex_skill: Some(ultimate),
                    ..entity(10, 1)
                },
                entity(11, 2),
                entity(12, 3),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ultimate, echo], []);
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: echo,
    });
    invocation.condition_key = Some(DefinitionKey::new(25210, "UseExSkill"));
    invocation.condition_slots = Some(0).into();
    invocation.phase = Some(SkillPhase::AfterHit);
    let BattleEvent::SkillAction(mut action) = super::skill_action_event(0, 0) else {
        unreachable!();
    };
    action.skill_id = ultimate;
    action.skill_slot = 3;
    action.phase = SkillPhase::AfterHit;
    action.target_uid = -1;
    let mut rng = RoundDeterminism::default();
    rng.enqueue_permille_rolls([0, 999, 0]);
    let emit = |action, rng: &mut RoundDeterminism| {
        child_skills(
            emit_all_ops(
                invocation.clone(),
                &managers,
                &pool,
                &catalog,
                rng,
                TargetContext::default(),
                &SkillOpTrigger::Event(BattleEvent::SkillAction(action)),
            )
            .unwrap(),
        )
    };

    action.trigger = SkillTrigger::UltimateRepeat;
    assert!(emit(action.clone(), &mut rng).is_empty());

    action.trigger = SkillTrigger::None;
    let children = emit(action, &mut rng);
    assert_eq!(
        children
            .iter()
            .map(|child| (child.target, child.trigger))
            .collect::<Vec<_>>(),
        vec![
            (SkillTarget::Explicit(10), SkillTrigger::UltimateRepeat),
            (SkillTarget::Explicit(12), SkillTrigger::UltimateRepeat)
        ]
    );
}
