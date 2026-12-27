use super::*;
use crate::engine::skill::{
    action::{ActionEvent, SkillActionEvent, SkillExecutionMode, SkillPhase},
    condition::registry::find_key,
};

#[test]
fn delegated_self_ultimate_reaction_keeps_the_action_anchor() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10), entity(11), entity(12)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let ally_route = find_key(720212, "TeammateUseExSkill")
        .unwrap()
        .reaction_frame_target;
    for (mode, target_uid, aim, expected) in [
        (SkillExecutionMode::DirectBig, 11, Some(10), 10),
        (SkillExecutionMode::DirectBig, 11, None, 11),
        (SkillExecutionMode::Active, 11, Some(10), 11),
        (SkillExecutionMode::DirectBig, 10, Some(11), 10),
    ] {
        let event = BattleEvent::AllyAction(ActionEvent {
            source_uid: 11,
            target_uid,
            mode,
            ..Default::default()
        });
        assert_eq!(
            reaction_skill_target(&pool, &event, 12, ally_route, aim),
            Some(expected)
        );
    }

    for (opcode, name, phase) in [
        (208, "None", SkillPhase::AfterDamage),
        (25210, "UseExSkill", SkillPhase::AfterHit),
    ] {
        let route = find_key(opcode, name).unwrap().reaction_frame_target;
        let event = BattleEvent::SkillAction(SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: Default::default(),
            source_uid: 11,
            card_index: 0,
            skill_id: 100,
            target_uid: 11,
            target_uids: vec![11],
            attacked_target_uids: Vec::new(),
            phase,
            skill_slot: 3,
            is_attack: false,
            rank: 1,
            skill_type: 0,
            effect_tag: 0,
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 0,
            kill_count: 0,
            crit_count: 0,
            guard_break_count: 0,
            additional_moxie: 0,
            extra_skill_kind: 0,
            mode: SkillExecutionMode::DirectBig,
            teammate_injury_count: 0,
            teammate_injury_count_not_reset: 0,
            team_injury_count_round: 0,
            card_enchants: Vec::new(),
            buff_additions: Default::default(),
        });
        assert_eq!(
            reaction_skill_target(&pool, &event, 11, route, Some(10)),
            Some(10)
        );
    }
}

#[test]
fn is_effect_entity_reaction_targets_causing_frame() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(37, 1), entity(3117, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(201, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let route = find_key(737212, "IsEffectEntity")
        .unwrap()
        .reaction_frame_target;
    let self_buff_event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 3117,
        target_uid: 37,
        ..Default::default()
    });
    assert_eq!(
        reaction_skill_target(&pool, &self_buff_event, 37, route, Some(37)),
        Some(37)
    );

    let attack_event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 3117,
        target_uid: 201,
        ..Default::default()
    });
    assert_eq!(
        reaction_skill_target(&pool, &attack_event, 37, route, Some(201)),
        Some(201)
    );
}

#[test]
fn power_compare_ally_action_targets_causing_frame() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(37, 1), entity(3117, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(201, 2)],
            ..Default::default()
        }),
        ..Default::default()
    });
    let route = find_key(180212999, "PowerCompare")
        .unwrap()
        .reaction_frame_target;
    let ally_buff_event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 3117,
        target_uid: 37,
        ..Default::default()
    });
    assert_eq!(
        reaction_skill_target(&pool, &ally_buff_event, 37, route, Some(37)),
        Some(37)
    );

    let attack_event = BattleEvent::AllyAction(ActionEvent {
        source_uid: 3117,
        target_uid: 201,
        ..Default::default()
    });
    assert_eq!(
        reaction_skill_target(&pool, &attack_event, 37, route, Some(201)),
        Some(201)
    );
}
