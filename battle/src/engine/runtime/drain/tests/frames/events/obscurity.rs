use super::*;
use crate::engine::{
    event::payload::HitEvent,
    manager::{eureka::EurekaChanges, hp::HurtDamageFromType},
};

#[test]
fn one_obscurity_cast_settles_the_attacked_deductions() {
    crate::test_support::init_config();
    let attacker = 10;
    let defender = -1;
    let mass_attack = 31450111;
    let obscurity = 116330030;
    let power_id = 10;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(attacker),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(defender),
                team_type: Some(2),
                current_hp: Some(100),
                passive_skill: vec![obscurity],
                power_infos: vec![PowerInfo {
                    power_id: Some(power_id),
                    num: Some(100),
                    max: Some(100),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [mass_attack, obscurity], []);
    let result = run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::Hit(HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(mass_attack, "SkillDamage"),
            },
            source_uid: attacker,
            target_uid: defender,
            skill_id: mass_attack,
            amount: 10,
            resolved_damage: 10,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: true,
            damage_from: HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 0,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        }),
    )
    .unwrap();

    assert_eq!(managers.eureka.get(defender, power_id).current, 93);
    let casts: Vec<Vec<_>> = result
        .frames
        .iter()
        .filter(|frame| matches!(
            frame.owner,
            FrameOwner::Skill { source_uid, skill_id, target_uid, .. }
                if source_uid == defender && skill_id == obscurity && target_uid == Some(attacker)
        ))
        .map(|frame| {
            frame
                .items
                .iter()
                .filter_map(|item| {
                    let FrameItem::Change(change) = item else {
                        return None;
                    };
                    match change.as_ref() {
                        BattleChange::Eureka(EurekaChanges::Changed { change, .. }) => {
                            Some(change.applied_delta)
                        }
                        _ => None,
                    }
                })
                .collect()
        })
        .filter(|deductions: &Vec<_>| !deductions.is_empty())
        .collect();
    assert_eq!(casts, [vec![-3, -2, -2]]);
}
