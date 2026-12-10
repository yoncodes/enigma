use super::*;
use crate::engine::skill::action::SkillExecutionMode;

#[test]
fn incoming_ultimate_matches_only_the_conduit_ultimate_cast_or_a_card_ultimate() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3149),
                    position: Some(1),
                    current_hp: Some(1_000),
                    ex_skill: Some(0),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3006),
                    position: Some(2),
                    current_hp: Some(1_000),
                    ex_skill: Some(30060133),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(25204, "UseExSkill", &[]);

    for (source_uid, mode, skill_id, hit_source_uid, expected) in [
        (10, SkillExecutionMode::Device, 31490151, 0, true),
        (10, SkillExecutionMode::Device, 31490151, 10, true),
        (10, SkillExecutionMode::Device, 31490121, 0, false),
        (10, SkillExecutionMode::DeviceCard, 31490151, 0, false),
        (11, SkillExecutionMode::Active, 30060133, 0, true),
        (11, SkillExecutionMode::Active, 30060111, 0, false),
    ] {
        assert_eq!(
            conditions_match(
                std::slice::from_ref(&condition),
                -1,
                &[-1],
                Some(&managers),
                &pool,
                TargetContext {
                    active_skill_source_uid: source_uid,
                    active_skill_is_attack: true,
                    hit_source_uid,
                    active_skill_mode: mode,
                    active_skill_id: skill_id,
                    ..Default::default()
                },
            ),
            expected,
            "source={source_uid} mode={mode:?} skill={skill_id}"
        );
    }
}
