use crate::engine::runtime::determinism::{ConditionRandomChoice, PreviousCardRepeatRoll};

use super::*;

#[test]
fn ranked_active_repeat_uses_only_its_observed_roll_after_drawing() {
    crate::test_support::init_config();
    let skill = SkillRequest {
        source_uid: 10,
        skill_id: 30_800_112,
    };
    let reaction = SkillRequest {
        skill_id: 370_002_100,
        ..skill
    };
    let unit = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![unit(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [reaction.skill_id], []);
    let mut invocation = SkillInvocation::from(reaction);
    invocation.condition_slots = Some(0).into();
    invocation.condition_key = Some(DefinitionKey::new(552402, "Random"));
    invocation.phase = Some(SkillPhase::AfterHit);
    let BattleEvent::SkillAction(mut cast) = super::skill_action_event(0, 0) else {
        unreachable!();
    };
    cast.skill_id = skill.skill_id;
    cast.rank = 2;
    cast.phase = SkillPhase::AfterHit;
    cast.target_uid = -1;
    cast.target_uids = vec![-1];
    cast.attacked_target_uids = vec![-1];
    cast.card_index = 2;
    let emit = |cast, rng: &mut RoundDeterminism| {
        child_skills(
            emit_all_ops(
                invocation.clone(),
                &managers,
                &pool,
                &catalog,
                rng,
                TargetContext::default(),
                &SkillOpTrigger::Event(BattleEvent::SkillAction(cast)),
            )
            .unwrap(),
        )
        .iter()
        .any(|child| child.plan == skill)
    };
    let mut initial = RoundDeterminism::default();
    for _ in 0..3 {
        initial.lua_random_index(1_000);
    }
    let observed = PreviousCardRepeatRoll {
        action: skill,
        card_index: 2,
        reaction: ConditionRandomChoice {
            skill_id: reaction.skill_id,
            source_uid: reaction.source_uid,
            opcode: 552402,
            roll: 999,
        },
    };
    for (mode, card_index, matched) in [
        (SkillExecutionMode::Active, 2, true),
        (SkillExecutionMode::Active, 0, false),
        (SkillExecutionMode::Active, 3, false),
        (SkillExecutionMode::Device, 2, false),
    ] {
        let candidate = crate::engine::skill::action::SkillActionEvent {
            mode,
            card_index,
            ..cast.clone()
        };
        let mut natural = initial.clone();
        let mut replay = initial.clone();
        replay.replace_previous_card_repeat_rolls([observed]);
        let naturally_repeats = emit(candidate.clone(), &mut natural);
        if matched {
            assert!(naturally_repeats, "the natural roll must select the repeat");
        }
        assert_eq!(
            emit(candidate, &mut replay),
            naturally_repeats && !matched,
            "{mode:?}, {card_index}",
        );
        assert_eq!(
            replay.lua_random_index(1_000),
            natural.lua_random_index(1_000)
        );
        assert_eq!(
            replay.take_previous_card_repeat_roll(&cast, reaction, 552402),
            (!matched).then_some(999),
        );
    }

    let direct_recast = crate::engine::skill::action::SkillActionEvent {
        mode: SkillExecutionMode::Direct,
        card_index: 0,
        ..cast
    };
    assert!(
        !emit(direct_recast, &mut initial.clone()),
        "Direct recast from DirectUseSkillPrev must not recursively re-trigger 552402/620402"
    );
}
