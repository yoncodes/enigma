use sonettobuf::effect_type_enum::EffectType;

use super::*;
use crate::engine::{fight::rules::DEFENDER_SIDE_UID, runtime::record::FrameItem};

#[test]
fn reactive_get_buff_trigger_emits_sibling_trigger_frame_before_after_hit_buffs() {
    crate::test_support::init_config();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31270111, 117371013], [117371014]);
    let fight = Fight {
        version: Some(7),
        battle_id: Some(117_371_010),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                model_id: Some(3127),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                model_id: Some(117_371_010),
                current_hp: Some(100_000),
                passive_skill: vec![117_371_013],
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31270111,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);
    invocation.card_index = 1;

    let result = run(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 117_371_010,
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let attack = steps
        .iter()
        .find(|step| step.act_id == Some(31270111))
        .expect("attack step 31270111");
    let reaction_idx = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|step| step.act_id == Some(117_371_013))
        })
        .expect("reactive skill 117371013 child step");
    let trigger_idx = attack
        .act_effect
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|step| {
                step.act_id == Some(0)
                    && step.act_effect.iter().any(|child| {
                        child.effect_type == Some(EffectType::Trigger as i32)
                            && child.target_id == Some(DEFENDER_SIDE_UID)
                            && child.effect_num == Some(117_370_001)
                    })
            })
        })
        .expect("sibling EFFECT 0 -> TRIGGER @-99999 effectNum=117370001");
    let after_hit_buff_idx = attack
        .act_effect
        .iter()
        .position(|effect| effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(31270101))
        .expect("AfterHit Pain's Recompense buff");

    assert!(
        reaction_idx < trigger_idx && trigger_idx < after_hit_buff_idx,
        "expected reaction ({reaction_idx}) < trigger ({trigger_idx}) < after-hit buff ({after_hit_buff_idx})"
    );
}

#[test]
fn non_reactive_environment_get_buff_trigger_emits_inline_child_frame() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(301_005),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    catalog.insert(ParsedSkillEffect {
        skill_id: 900_001,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![110_500_111]),
            TargetRequest::self_only(),
        )],
    });
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 0,
        skill_id: 900_001,
    }
    .into();
    invocation.mode = SkillExecutionMode::Nested;

    let result = run(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 301_005,
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let skill_frame = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::Skill {
                    skill_id: 900_001,
                    ..
                }
            )
        })
        .expect("environment skill frame");
    let trigger_child = skill_frame.items.iter().find_map(|item| match item {
        FrameItem::Child(child) if child.owner == FrameOwner::EventRule => Some(child),
        _ => None,
    });
    let trigger_child = trigger_child.expect("inline EventRule child frame for param1=0 trigger");
    assert!(trigger_child.items.iter().any(|item| matches!(
        item,
        FrameItem::Change(change) if matches!(
            change.as_ref(),
            BattleChange::EffectMarker(marker)
                if marker.target_uid == DEFENDER_SIDE_UID
                    && marker.effect_type == EffectType::Trigger as i32
                    && marker.effect_num == 280_050
        )
    )));
}

#[test]
fn get_buff_trigger_follows_live_monster_change_model_id() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        battle_id: Some(117_371_010),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                model_id: Some(117_371_010),
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let mut transformed = managers.entity.snapshot(-1).unwrap();
    transformed.model_id = Some(117_371_020);
    managers.entity.update(transformed);

    let grant = BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: -1,
        target_uid: -1,
        buff_id: 117_371_041,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    };
    let result = run(
        &mut managers,
        &TargetPool::from_fight(&fight),
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 117_371_010,
            current_round: 2,
            ..Default::default()
        },
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            grant,
        )))],
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let fired = steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.fight_step.as_ref().is_some_and(|child| {
                child.act_effect.iter().any(|inner| {
                    inner.effect_type == Some(EffectType::Trigger as i32)
                        && inner.target_id == Some(DEFENDER_SIDE_UID)
                        && inner.effect_num == Some(117_370_002)
                })
            })
        })
    });
    assert!(
        fired,
        "transformed model_id 117371020 must fire trigger 370002 (action 117370002)"
    );
}
