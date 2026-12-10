use sonettobuf::{
    BuffInfo, CardInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute,
    effect_type_enum::EffectType,
};

use super::super::super::{
    BattleAccess, BattleCommand, BattleManagers, DefenderCardCleanupOwner, FrameOwner,
    FrameTrigger, QueuedOp, RoundDeterminism, RuleOp, SkillEffectCatalog, SkillOpTrigger,
    TargetContext, TargetPool, drain_queue, push_root, run,
};
use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffGrantChild, array::ArrayBuffOwner},
        card::{CardCommand, CardSetup},
        field::{FieldCommand, FieldDefinition, FieldOperation},
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    runtime::{change::BattleChange, record::FrameItem},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

#[test]
fn active_shared_defeats_follow_the_agreed_roster_order() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    for (version, outer_positions, expected, restores_hp) in [
        (7, [1, 3], [10, 30, 20], false),
        (7, [3, 1], [10, 20, 30], false),
        (6, [1, 3], [10, 20, 30], false),
        (7, [1, 3], [10, 30, 20], true),
    ] {
        let entity = |uid, position| FightEntityInfo {
            uid: Some(uid),
            position: Some(position),
            team_type: Some(1),
            current_hp: Some(if restores_hp { 100 } else { 9 }),
            attr: restores_hp.then(|| HeroAttribute {
                hp: Some(1_000),
                ..Default::default()
            }),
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
        let hand = [10, 20, 30]
            .into_iter()
            .map(|uid| CardInfo {
                uid: Some(uid),
                skill_id: Some(1),
                ..Default::default()
            })
            .collect();
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand,
                draw_pile: Vec::new(),
                deck_num: 0,
            }))
            .unwrap();
        if restores_hp {
            let origin = CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(50019, "AddMagicCircle"),
            };
            let definition = FieldDefinition {
                field_id: 10006,
                duration: 3,
            };
            managers
                .execute_field(FieldCommand {
                    origin,
                    team: 1,
                    operation: FieldOperation::DeployReplacement {
                        definition,
                        owner_uid: 10,
                        create_uid: 10,
                        level: 1,
                    },
                })
                .unwrap();
            run(
                &mut managers,
                &TargetPool::from_fight(&fight),
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
                [RuleOp::Command(BattleCommand::Buff(
                    BuffCommand::GrantArray {
                        grant: BuffGrantChild {
                            origin,
                            source_uid: 10,
                            target_uid: 10,
                            buff_id: 22301643,
                            amount: None,
                            params: None,
                            act_info: None,
                        },
                        owner: ArrayBuffOwner {
                            team: 1,
                            field_id: definition.field_id,
                            caster_uid: 10,
                        },
                    },
                ))],
            )
            .unwrap();
            assert_eq!(managers.hp.max_without_capacity(10), 950);
        }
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
            amount: if restores_hp { 300 } else { 30 },
            config_effect: -1,
            effect_kind: DamageEffectKind::Normal,
            typed_attack: None,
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
            leech: None,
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
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            &mut queue,
            frames,
            DefenderCardCleanupOwner::DeathAction,
        )
        .unwrap();
        let changes = result.frames[0]
            .items
            .iter()
            .filter_map(|item| match item {
                FrameItem::Change(change) => match change.as_ref() {
                    BattleChange::Death(death) => Some((false, death.target_uid)),
                    _ => None,
                },
                FrameItem::Child(frame) => frame.items.iter().find_map(|item| {
                    let FrameItem::Change(change) = item else {
                        return None;
                    };
                    let BattleChange::Card(cards) = change.as_ref() else {
                        return None;
                    };
                    cards
                        .owner_removal
                        .as_ref()
                        .map(|removal| (true, removal.owner_uid))
                }),
                FrameItem::Cue(_) => None,
            })
            .collect::<Vec<_>>();
        if restores_hp {
            assert_eq!(managers.hp.current(10), 50);
            assert_eq!(
                managers
                    .card
                    .hand()
                    .iter()
                    .map(|card| card.uid)
                    .collect::<Vec<_>>(),
                [Some(10)]
            );
        }
        let mut expected = if version == 7 && outer_positions == [1, 3] {
            expected
                .into_iter()
                .flat_map(|uid| [(false, uid), (true, uid)])
                .collect::<Vec<_>>()
        } else {
            expected
                .into_iter()
                .map(|uid| (false, uid))
                .chain(expected.into_iter().map(|uid| (true, uid)))
                .collect()
        };
        if restores_hp {
            expected.retain(|change| *change != (true, 10));
        } else {
            assert!(managers.card.hand().is_empty());
        }
        assert_eq!(
            changes, expected,
            "version {version}, positions {outer_positions:?}"
        );
    }
}
