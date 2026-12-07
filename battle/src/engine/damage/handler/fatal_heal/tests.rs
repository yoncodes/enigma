use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::payload::BattleEvent,
    manager::{BattleManagers, hp::HpLoss},
    runtime::{determinism::RoundDeterminism, drain, executor::RuleOutcome},
    skill::{
        effect::SkillEffectCatalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

fn lethal_hit(passives: Vec<i32>, buffs: Vec<BuffInfo>) -> (BattleManagers, drain::DrainResult) {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            attack: Some(10),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                passive_skill: passives,
                buffs,
                ..entity(-1)
            }],
            sub_entitys: vec![FightEntityInfo {
                position: Some(-1),
                ..entity(-3)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let loss = RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30005, "LostLife"),
        },
        source_uid: 10,
        target_uid: -1,
        amount: 100,
        config_effect: 30005,
        hurt: None,
    })));
    let result = drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [loss],
    )
    .unwrap();

    (managers, result)
}

#[test]
fn fatal_heal_commits_before_the_pending_defeat() {
    let (managers, result) = lethal_hit(vec![312001261], Vec::new());
    assert_eq!(managers.hp.current(-1), 100);
    assert!(result.events.iter().any(|event| matches!(
        event,
        BattleEvent::HpHealed {
            source_uid: -1,
            target_uid: -1,
            ..
        }
    )));
    assert!(managers.hp.current(10) < 100);
}

#[test]
fn a_canceled_defeat_does_not_clear_reserves() {
    let (managers, result) = lethal_hit(vec![312001261, 9260002], Vec::new());
    assert_eq!(managers.hp.current(-1), 100);
    assert!(
        !result
            .outcomes
            .iter()
            .any(|outcome| matches!(outcome, RuleOutcome::ReservesCleared(_)))
    );
}

#[test]
fn a_revive_buff_preserves_queued_dead_reactions() {
    let (managers, result) = lethal_hit(
        vec![9260002],
        vec![BuffInfo {
            uid: Some(20),
            buff_id: Some(31250181),
            from_uid: Some(-1),
            ..Default::default()
        }],
    );
    assert!(managers.hp.current(-1) > 0);
    assert!(
        result
            .outcomes
            .iter()
            .any(|outcome| matches!(outcome, RuleOutcome::ReservesCleared(_)))
    );
}
