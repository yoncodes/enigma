use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::{kind::EventKind, payload::EntityDiedEvent, subscription::SubscriptionKey},
    skill::rule::DefinitionKey,
};

#[test]
fn source_scaled_revive_emits_one_atomic_transaction() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31250181),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 31250181,
        team_type: 1,
        owner_alive: false,
        amount: 1,
        key: SubscriptionKey::new(EventKind::EntityDied, DefinitionKey::new(1043, "Revive")),
        act_type: "Revive".to_owned(),
        effect_time: 12,
        effect_condition: 0,
        args: vec![0, AttrId::Hp as i32, 300],
        raw: "1043#0#101#300".to_owned(),
    };

    assert!(matches!(
        rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::EntityDied(EntityDiedEvent {
                source_uid: -1,
                target_uid: 10,
            }),
        )
        .unwrap()
        .as_slice(),
        [RuleOp::Command(BattleCommand::Revive(ReviveCommand {
            amount: 6_000,
            ..
        }))]
    ));
}

#[test]
fn lethal_cure_recovers_configured_max_hp_and_consumes_its_buff() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(433021),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 433021,
        team_type: 1,
        owner_alive: false,
        amount: 1,
        key: SubscriptionKey::new(EventKind::EntityDied, DefinitionKey::new(512, "Cure")),
        act_type: "Cure".to_owned(),
        effect_time: 12,
        effect_condition: 0,
        args: vec![1, AttrId::Hp as i32, 330],
        raw: "512#1#101#330".to_owned(),
    };

    assert!(matches!(
        rule_ops(
            &managers,
            &subscriber,
            &BattleEvent::EntityDied(EntityDiedEvent {
                source_uid: -1,
                target_uid: 10,
            }),
        )
        .unwrap()
        .as_slice(),
        [RuleOp::Command(BattleCommand::Revive(ReviveCommand {
            amount: 6_600,
            buff_uid: 20,
            activation_buff_id: None,
            ..
        }))]
    ));
}

#[test]
fn v7_lethal_cure_emits_parent_cure_and_heal_before_owner_effect_step() {
    use crate::engine::{
        fight::versions::FightVersion,
        packet::timeline::project_wire_fixture,
        runtime::{determinism::RoundDeterminism, drain},
        skill::{
            action::{SkillExecutionMode, SkillInvocation, SkillRequest},
            effect::SkillEffectCatalog,
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let run_lethal_hit = |version: FightVersion| {
        let fight = Fight {
            version: Some(match version {
                FightVersion::V6 => 6,
                FightVersion::V7 => 7,
            }),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(100_000),
                        ..Default::default()
                    }),
                    skill_group1: vec![31340111],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-5),
                    team_type: Some(2),
                    current_hp: Some(1),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(22301843),
                        from_uid: Some(-5),
                        count: Some(2),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut determinism = RoundDeterminism::default();
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id: 31340111,
        });
        invocation.mode = SkillExecutionMode::Active;
        let result = drain::run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            invocation,
            crate::engine::skill::action::SkillModifiers::default(),
        )
        .unwrap();
        assert_eq!(managers.hp.current(-5), 3_000);
        project_wire_fixture(&result.frames, version).unwrap()
    };

    // Version 7: parent CURE (buffActId=512, effectNum=22301843) -> parent HEAL (3000) ->
    // child EFFECT -5->-5 22301843 { BUFFUPDATE }.
    let v7_steps = run_lethal_hit(FightVersion::V7);
    let skill_step = v7_steps
        .iter()
        .find(|step| step.act_id == Some(31340111))
        .expect("v7 skill step exists");
    let cure_pos = skill_step
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == Some(EffectType::Cure as i32)
                && effect.target_id == Some(-5)
                && effect.buff_act_id == Some(512)
                && effect.effect_num == Some(22301843)
                && effect.config_effect == Some(0)
        })
        .expect("parent step contains CURE activation marker");
    let heal_pos = skill_step
        .act_effect
        .iter()
        .position(|effect| {
            effect.effect_type == Some(EffectType::Heal as i32)
                && effect.target_id == Some(-5)
                && effect.effect_num == Some(3_000)
                && effect.config_effect == Some(0)
        })
        .expect("parent step contains HEAL recovery");
    let effect_pos = skill_step
        .act_effect
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|child| {
                child.act_type == Some(sonettobuf::fight_step::ActType::Effect as i32)
                    && child.from_id == Some(-5)
                    && child.to_id == Some(-5)
                    && child.act_id == Some(22301843)
                    && child.act_effect.iter().any(|inner| {
                        inner.effect_type == Some(EffectType::Buffupdate as i32)
                            && inner.target_id == Some(-5)
                    })
            })
        })
        .expect("parent step contains owner EFFECT buff consumption child step");
    assert!(cure_pos < heal_pos && heal_pos < effect_pos);

    // Version 6: legacy EFFECT child wraps CURE (amount=3000) and BUFFUPDATE together.
    let v6_steps = run_lethal_hit(FightVersion::V6);
    let v6_skill = v6_steps
        .iter()
        .find(|step| step.act_id == Some(31340111))
        .expect("v6 skill step exists");
    assert!(v6_skill.act_effect.iter().any(|effect| {
        effect.fight_step.as_ref().is_some_and(|child| {
            child.act_type == Some(sonettobuf::fight_step::ActType::Effect as i32)
                && child.act_id == Some(22301843)
                && child.act_effect.iter().any(|inner| {
                    inner.effect_type == Some(EffectType::Cure as i32)
                        && inner.effect_num == Some(3_000)
                })
                && child
                    .act_effect
                    .iter()
                    .any(|inner| inner.effect_type == Some(EffectType::Buffupdate as i32))
        })
    }));
}
