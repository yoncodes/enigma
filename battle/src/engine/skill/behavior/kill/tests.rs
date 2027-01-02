use crate::engine::fight::versions::FightVersion;
use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::manager::BattleManagers;
use crate::engine::runtime::determinism::RoundDeterminism;
use crate::engine::skill::target::TargetPool;

#[test]
fn kill_emits_a_semantic_kill_command() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(50),
                shield_value: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(60015, "Kill", Vec::new());

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 1,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    assert!(matches!(
        ops.as_slice(),
        [RuleOp::Command(BattleCommand::Hp(
            HpCommand::AttributedKill {
                kill: HpKill {
                    source_uid: 10,
                    target_uid: -1,
                    ..
                },
                ..
            }
        ))]
    ));
}

#[test]
fn selector_kills_commit_to_hp() {
    let entity = |uid, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(hp),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 100),
                entity(11, 100),
                entity(12, 100),
                entity(13, 0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60019, "KillTargets"),
        vec![0, 102],
        vec!["0".into(), "102".into()],
    );

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 1,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert_eq!(
        ops.iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::Kill(kill))) => {
                    Some(kill.target_uid)
                }
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![11, 12]
    );
    for op in ops {
        let RuleOp::Command(BattleCommand::Hp(command)) = op else {
            panic!("selector kill must use the HP manager");
        };
        let changes = managers.hp.execute_command(command).unwrap();
        assert!(changes.death.is_some());
        assert!(changes.kill.is_some());
    }
    assert_eq!(managers.hp.current(10), 100);
    assert_eq!(managers.hp.current(11), 0);
    assert_eq!(managers.hp.current(12), 0);

    let behavior = ParsedBehavior::new(60019, "KillTargets", vec![0, 103]);
    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 1,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Hp(command))] = ops.as_slice() else {
        panic!("self selector must emit exactly one kill");
    };
    let changes = managers.hp.execute_command(*command).unwrap();
    assert!(changes.death.is_some());
    assert!(changes.kill.is_some());
    assert_eq!(managers.hp.current(10), 0);
}

#[test]
fn killing_a_dead_target_is_a_valid_empty_operation() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        crate::engine::skill::behavior::classify::BehaviorSpec::new(60015, "Kill"),
        Vec::new(),
        Vec::new(),
    );

    assert_eq!(
        super::super::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 0,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &TargetPool::from_fight(&fight),
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        ),
        Some(Vec::new())
    );
}

#[test]
fn lethal_hp_loss_keeps_hurt_attribution_and_bypasses_shield() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-4),
                current_hp: Some(12_893),
                shield_value: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(60018, "Kill", Vec::new());

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 0,
            source_team: 1,
            target_uid: -4,
            active_skill_id: 530_000_157,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Hp(command))] = ops.as_slice() else {
        panic!("lethal HP loss must emit one HP command");
    };
    let HpCommand::Lose(loss) = *command else {
        panic!("lethal HP loss must use the loss path");
    };
    let changes = managers.hp.execute_command(HpCommand::Lose(loss)).unwrap();
    let hp = changes.hp.unwrap();
    let hurt = hp.hurt.unwrap();

    assert_eq!(behavior.spec.kind, BehaviorKind::LethalHpLoss);
    assert_eq!(hp.delta, -12_893);
    assert_eq!(hurt.reduce_hp, -12_893);
    assert_eq!(hurt.effect_id, 530_000_157);
    assert_eq!(hurt.skill_id, 530_000_157);
    assert_eq!(hurt.damage_from, HurtDamageFromType::SkillEffect);
    assert_eq!(hurt.hurt_effect_type, EffectType::Kill as i32);
    assert_eq!(managers.hp.current(-4), 0);
    assert_eq!(managers.hp.shield(-4), 100);
    assert!(changes.death.is_some());
    assert!(changes.kill.is_none());

    let frame = crate::engine::runtime::record::SemanticFrame {
        owner: crate::engine::runtime::record::FrameOwner::Skill {
            source_uid: 0,
            skill_id: 530_000_157,
            card_index: 0,
            target_uid: Some(-4),
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![crate::engine::runtime::record::FrameItem::Change(Box::new(
            crate::engine::runtime::change::BattleChange::Hp(Box::new(changes)),
        ))],
    };
    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&[frame], FightVersion::V7).unwrap();
    let effects = &steps[0].act_effect;
    let projected_hurt = effects[0].hurt_info.as_ref().unwrap();

    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0].effect_type, Some(EffectType::Kill as i32));
    assert_eq!(effects[0].effect_num, Some(12_893));
    assert_eq!(effects[0].config_effect, Some(60018));
    assert_eq!(projected_hurt.damage, Some(12_893));
    assert_eq!(projected_hurt.reduce_hp, Some(-12_893));
    assert_eq!(projected_hurt.effect_id, Some(530_000_157));
    assert_eq!(projected_hurt.skill_id, Some(530_000_157));
    assert_eq!(effects[1].effect_type, Some(EffectType::Dead as i32));
}

#[test]
fn kill_60015_emits_attributed_kill_and_projects_v7_hurt_info_while_keeping_v6_wire() {
    use crate::engine::fight::versions::{AbsorbHurtMapLayout, FightWireSchema, WireProfile};
    use sonettobuf::fight_hurt_info::{DamageFromType, ImmunityFromType};

    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-5),
                current_hp: Some(104_379),
                shield_value: Some(500),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();
    let behavior = ParsedBehavior::new(60015, "Kill", Vec::new());

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: -3,
            source_team: 2,
            target_uid: -5,
            active_skill_id: 7_253_203,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Hp(command))] = ops.as_slice() else {
        panic!("60015 Kill must emit one HP command");
    };
    assert!(matches!(command, HpCommand::AttributedKill { .. }));

    let changes = managers.hp.execute_command(*command).unwrap();
    assert_eq!(changes.kill, Some(60015));
    assert!(changes.death.is_some());
    assert_eq!(managers.hp.current(-5), 0);
    assert_eq!(managers.hp.shield(-5), 500);

    let frame = crate::engine::runtime::record::SemanticFrame {
        owner: crate::engine::runtime::record::FrameOwner::Skill {
            source_uid: -3,
            skill_id: 7_253_203,
            card_index: 0,
            target_uid: Some(-3),
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![crate::engine::runtime::record::FrameItem::Change(Box::new(
            crate::engine::runtime::change::BattleChange::Hp(Box::new(changes)),
        ))],
    };

    let v7_steps = crate::engine::packet::timeline::project(
        std::slice::from_ref(&frame),
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::ThreeMaps,
            schema: FightWireSchema::V3_9,
        },
    )
    .unwrap();
    let v7_effects = &v7_steps[0].act_effect;
    assert_eq!(v7_effects.len(), 1);
    assert_eq!(v7_effects[0].effect_type, Some(EffectType::Kill as i32));
    assert_eq!(v7_effects[0].effect_num, Some(104_379));
    assert_eq!(v7_effects[0].config_effect, Some(60015));
    let hurt = v7_effects[0].hurt_info.as_ref().expect("V7 Kill hurtInfo");
    assert_eq!(hurt.from_uid, Some(-3));
    assert_eq!(hurt.damage, Some(104_379));
    assert_eq!(hurt.reduce_hp, Some(-104_379));
    assert_eq!(hurt.config_effect, Some(60015));
    assert_eq!(hurt.effect_id, Some(7_253_203));
    assert_eq!(hurt.skill_id, Some(7_253_203));
    assert_eq!(
        hurt.damage_from_type,
        Some(DamageFromType::SkillEffect as i32)
    );
    assert_eq!(hurt.hurt_effect, Some(EffectType::Kill as i32));
    assert_eq!(hurt.immunity_from_type, Some(ImmunityFromType::None as i32));

    let v6_steps =
        crate::engine::packet::timeline::project_wire_fixture(&[frame], FightVersion::V6).unwrap();
    let v6_effects = &v6_steps[0].act_effect;
    assert_eq!(v6_effects.len(), 1);
    assert_eq!(v6_effects[0].effect_type, Some(EffectType::Kill as i32));
    assert_eq!(v6_effects[0].effect_num, Some(0));
    assert_eq!(v6_effects[0].config_effect, Some(60015));
    assert!(v6_effects[0].hurt_info.is_none());
}

#[test]
fn explicit_full_kill_uses_the_same_command_and_never_accepts_partial_amounts() {
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(500),
                shield_value: Some(800),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    for args in [
        vec![0],
        vec![1],
        vec![-1],
        vec![999],
        vec![1001],
        vec![1000, 1],
    ] {
        let b = ParsedBehavior::new(60015, "Kill", args);
        assert!(!supports(&b));
    }
    let b = ParsedBehavior::new(60015, "Kill", vec![1000]);
    assert!(supports(&b));
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = crate::engine::skill::target::TargetContext::default();

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 1,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &b,
    )
    .unwrap();
    let [RuleOp::Command(BattleCommand::Hp(command))] = ops.as_slice() else {
        panic!("expected a kill")
    };
    let result = managers.hp.execute_command(command.clone()).unwrap();
    assert!(result.kill.is_some());
    assert!(result.death.is_some());
    assert_eq!(managers.hp.current(-1), 0);
}

#[test]
fn lethal_hp_loss_only_accepts_the_argument_free_form() {
    assert!(supports(&ParsedBehavior::new(60018, "Kill", vec![])));
    assert!(!supports(&ParsedBehavior::new(60018, "Kill", vec![1000])));
}
