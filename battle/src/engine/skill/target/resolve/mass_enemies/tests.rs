use super::super::TargetResolver;
use super::*;
use crate::engine::{
    fight::versions::FightVersion,
    manager::BattleManagers,
    skill::{effect::catalog::SkillEffectTag, target::TargetContext},
};
use crate::engine::{
    runtime::determinism::RoundDeterminism,
    skill::target::request::{ALL_ENEMIES_TARGET_CODE, TargetRequest},
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn mass_action_admits_only_living_aimable_special_enemies() {
    crate::test_support::init_config();
    let entity = |uid, position, hp| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        ..Default::default()
    };
    let mut fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 100), entity(-2, 2, 100)],
            sp_entitys: vec![
                entity(-3, 3, 100),
                entity(-4, 4, 0),
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        uid: Some(25),
                        buff_id: Some(11410101),
                        from_uid: Some(-6),
                        ..Default::default()
                    }],
                    ..entity(-6, 6, 100)
                },
            ],
            sub_entitys: vec![entity(-5, -1, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let resolve = |fight: &Fight, effect_tag| {
        let mut managers = BattleManagers::seeded(fight);
        let protected = fight.defender.as_ref().unwrap().sp_entitys.last().unwrap();
        managers.buff.register_entity(protected, 2);
        let pool = TargetPool::from_fight(fight).runtime_view(&managers);
        TargetResolver::resolve_action_targets(
            &TargetRequest {
                code: ALL_ENEMIES_TARGET_CODE,
                raw: Vec::new(),
            },
            309801211,
            10,
            &pool,
            &mut RoundDeterminism::default(),
            Some(&managers),
            TargetContext {
                active_skill_effect_tag: effect_tag,
                card_selected_target_uid: -1,
                ..Default::default()
            },
        )
    };
    assert_eq!(resolve(&fight, SkillEffectTag::Debuff as i32), [-1, -2, -3]);
    assert_eq!(
        resolve(&fight, SkillEffectTag::RealityDamage as i32),
        [-1, -2, -3]
    );
    let defenders = fight.defender.as_mut().unwrap();
    defenders
        .entitys
        .iter_mut()
        .for_each(|enemy| enemy.current_hp = Some(0));
    assert_eq!(resolve(&fight, SkillEffectTag::RealityDamage as i32), [-3]);
    let defenders = fight.defender.as_mut().unwrap();
    defenders
        .entitys
        .iter_mut()
        .for_each(|enemy| enemy.current_hp = Some(100));
    fight.version = Some(FightVersion::V6.as_i32());
    assert_eq!(resolve(&fight, SkillEffectTag::Debuff as i32), [-1, -2]);
}
