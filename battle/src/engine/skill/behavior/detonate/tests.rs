use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::skill::{
    behavior::classify::BehaviorSpec,
    target::{TargetContext, TargetPool},
};
use crate::engine::{manager::BattleManagers, runtime::determinism::RoundDeterminism};

#[test]
fn detonate_resolves_and_removes_the_hags_bane_instance() {
    use crate::engine::manager::buff::BuffAccumulateActValue;
    use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(820),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-7),
                team_type: Some(2),
                current_hp: Some(10_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31_040_001),
                    from_uid: Some(10),
                    layer: Some(3),
                    duration: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_buff(BuffCommand::AccumulateActValue(BuffAccumulateActValue {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(844, "DeadlyPoison"),
            },
            target_uid: -7,
            buff_uid: 20,
            act_id: 844,
            delta: 2,
        }))
        .unwrap();
    let behavior = ParsedBehavior::new(20009, "Detonate2", vec![0, 1, 1, 1000]);
    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 11,
            source_team: 1,
            target_uid: -7,
            active_skill_id: 30_980_152,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &TargetPool::from_fight(&fight),
            determinism: &mut RoundDeterminism::default(),
            modifiers: &mut Default::default(),
            target: &mut TargetContext::default(),
        },
        &behavior,
    )
    .unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                selector: BuffRemoveSelector::Uid(20),
                ..
            })))
        ] if loss.amount == 1926
            && loss.source_uid == 10
            && loss.config_effect == 20009
            && loss.hurt.is_some_and(|hit| hit.hurt_effect_type == EffectType::Origindamage as i32)
    ));
}

#[test]
fn detonate_resolves_selected_cure_then_consumes_its_instance() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(600101),
                    from_uid: Some(10),
                    duration: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(20009, "Detonate2"),
        vec![5003, 0, 1, 1000],
        vec!["5003".into(), "0".into(), "1".into(), "1000".into()],
    );
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = Default::default();
    let mut target = TargetContext::default();

    let ops = Handler::emit_ops(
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

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(heal))),
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                selector: BuffRemoveSelector::Uid(20),
                ..
            })))
        ] if heal.amount == 1_000 && heal.config_effect == 20009
    ));
}
