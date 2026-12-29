use super::*;
use crate::engine::{
    manager::BattleManagers,
    skill::buff_act::registry::{self, BuffActKind},
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn skill_rate_fix_supports_exact_all_attack_and_extra_action_modes() {
    let definition = registry::find(857, "SkillRateFix").expect("857 SkillRateFix registered");
    assert_eq!(definition.kind, BuffActKind::SkillRateFix);
    assert!(supports(&[1, 50]));
    assert!(supports(&[1, 500]));
    assert!(supports(&[3, 250]));
    assert!(!supports(&[]));
    assert!(!supports(&[1]));
    assert!(!supports(&[2, 250]));
    assert!(!supports(&[3, 250, 1]));
}

#[test]
fn target_rate_bonus_filters_extra_action_and_scales_by_stack_amount() {
    crate::test_support::init_config();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1),
                        buff_id: Some(1239002011), // 857#3#250 Weak Spot
                        from_uid: Some(10),
                        layer: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(2),
                        buff_id: Some(12330071), // 857#1#50 Faltering Metal
                        from_uid: Some(10),
                        layer: Some(3),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let features = managers.buff.active_features(&managers.hp);

    // Non-extra action: only mode 1 (Faltering Metal 50 * 3 = 150) applies.
    assert_eq!(target_rate_bonus(&features, -1, false), 150);
    // Extra action: mode 1 (150) + mode 3 (Weak Spot 250 * 1 = 250) = 400.
    assert_eq!(target_rate_bonus(&features, -1, true), 400);
    // Other entity receives no bonus.
    assert_eq!(target_rate_bonus(&features, -2, true), 0);
}
