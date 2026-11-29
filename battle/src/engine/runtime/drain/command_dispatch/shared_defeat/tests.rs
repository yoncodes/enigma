use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

use super::super::super::{
    BattleAccess, BattleCommand, BattleManagers, DefenderCardCleanupOwner, FrameOwner,
    FrameTrigger, QueuedOp, RoundDeterminism, RuleOp, SkillEffectCatalog, SkillOpTrigger,
    TargetContext, TargetPool, drain_queue, push_root,
};
use crate::engine::{
    manager::hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    runtime::{change::BattleChange, record::FrameItem},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

#[test]
fn active_shared_defeats_follow_the_agreed_roster_order() {
    crate::test_support::init_config();
    for (version, outer_positions, expected) in [
        (7, [1, 3], [10, 30, 20]),
        (7, [3, 1], [10, 20, 30]),
        (6, [1, 3], [10, 20, 30]),
    ] {
        let entity = |uid, position| FightEntityInfo {
            uid: Some(uid),
            position: Some(position),
            team_type: Some(1),
            current_hp: Some(9),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![
                    entity(10, outer_positions[0]),
                    FightEntityInfo {
                        buffs: vec![BuffInfo {
                            uid: Some(50),
                            buff_id: Some(31090121),
                            from_uid: Some(10),
                            layer: Some(1),
                            ..Default::default()
                        }],
                        ..entity(30, 2)
                    },
                    entity(20, outer_positions[1]),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let source_uid = -1;
        let target_uid = 30;
        let skill_id = 1;
        let damage = HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(skill_id, "SkillDamage"),
            },
            source_uid,
            target_uid,
            amount: 30,
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            assassinate: false,
            ignore_riposte: false,
            hurt: HurtInfoData {
                from_uid: source_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: EffectType::Damage as i32,
                display_amount: None,
            },
        });
        let mut frames = Vec::new();
        let path = push_root(
            &mut frames,
            FrameOwner::Skill {
                source_uid,
                skill_id,
                card_index: 1,
                target_uid: Some(target_uid),
            },
            FrameTrigger::Active,
        );
        let mut queue = [QueuedOp {
            op: RuleOp::Command(BattleCommand::Hp(damage)),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: Some(path),
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        }]
        .into();
        let result = drain_queue(
            BattleAccess::new(
                &mut managers,
                &TargetPool::from_fight(&fight),
                &SkillEffectCatalog::default(),
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            &mut queue,
            frames,
            DefenderCardCleanupOwner::DeathAction,
        )
        .unwrap();
        let deaths = result.frames[0]
            .items
            .iter()
            .filter_map(|item| {
                let FrameItem::Change(change) = item else {
                    return None;
                };
                let BattleChange::Death(death) = change.as_ref() else {
                    return None;
                };
                Some(death.target_uid)
            })
            .collect::<Vec<_>>();
        assert_eq!(
            deaths, expected,
            "version {version}, positions {outer_positions:?}"
        );
    }
}
