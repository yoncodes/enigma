use super::*;
use crate::engine::skill::{
    action::{ActionEvent, SkillExecutionMode},
    condition::active_skill::include_assist_caster,
    target::{
        TargetRequest,
        request::{MAIN_ALLIES_TARGET_CODE, SOURCE_TARGET_CODE},
    },
};

#[test]
fn active_ally_attack_reads_the_group_on_its_attacked_target_at_completion() {
    init_config();
    let actor = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![actor(10), actor(11)],
            assist_boss: Some(actor(12)),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![actor(-1), actor(-2)],
            assist_boss: Some(actor(-3)),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let condition = exact_condition(691212, "HasBuffGroupAndActiveUseHurtSkill", &["7"]);
    let matches = |managers: &BattleManagers, action: &ActionEvent, selector| {
        let mut casters = vec![10, 11];
        include_assist_caster(
            &mut casters,
            &TargetRequest {
                code: selector,
                raw: Vec::new(),
            },
            std::slice::from_ref(&condition),
            &pool,
            10,
        );
        let mut context = TargetContext::default();
        action.apply_context(&mut context);
        condition_matches(&condition, 10, &casters, Some(managers), &pool, context)
    };
    let mut action = ActionEvent {
        source_uid: 11,
        target_uid: -1,
        primary_target_uid: Some(-1),
        attack_target_uid: Some(-2),
        target_uids: vec![-1, -2],
        is_attack: true,
        mode: SkillExecutionMode::Active,
        ..Default::default()
    };

    assert!(
        managers
            .buff
            .add(&managers.hp, 11, -2, 30980111, 0)
            .is_some()
    );
    assert!(!matches(&managers, &action, MAIN_ALLIES_TARGET_CODE));
    action.attack_target_uid = Some(-1);
    assert!(
        managers
            .buff
            .add(&managers.hp, 11, -1, 30980111, 0)
            .is_some()
    );
    assert!(matches(&managers, &action, MAIN_ALLIES_TARGET_CODE));
    action.source_uid = 10;
    assert!(matches(&managers, &action, MAIN_ALLIES_TARGET_CODE));
    action.source_uid = 12;
    assert!(matches(&managers, &action, MAIN_ALLIES_TARGET_CODE));
    assert!(!matches(&managers, &action, SOURCE_TARGET_CODE));
    action.source_uid = -3;
    assert!(!matches(&managers, &action, MAIN_ALLIES_TARGET_CODE));
    action.source_uid = 11;
    action.mode = SkillExecutionMode::NestedExtra;
    assert!(!matches(&managers, &action, MAIN_ALLIES_TARGET_CODE));
    action.mode = SkillExecutionMode::Active;
    action.is_attack = false;
    assert!(!matches(&managers, &action, MAIN_ALLIES_TARGET_CODE));
}
