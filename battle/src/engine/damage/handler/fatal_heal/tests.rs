use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::payload::BattleEvent,
    manager::{BattleManagers, hp::HpLoss},
    runtime::{determinism::RoundDeterminism, drain, executor::RuleOutcome},
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        effect::SkillEffectCatalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

fn lethal_hit(passives: Vec<i32>, buffs: Vec<BuffInfo>) -> (BattleManagers, drain::DrainResult) {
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
    settle_hit(passives, buffs, loss)
}

fn settle_hit(
    passives: Vec<i32>,
    buffs: Vec<BuffInfo>,
    hit: RuleOp,
) -> (BattleManagers, drain::DrainResult) {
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
            entitys: vec![FightEntityInfo {
                skill_group1: vec![31050111],
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    attack: Some(1000),
                    ..Default::default()
                }),
                ..entity(10)
            }],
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
    let result = drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [hit],
    )
    .unwrap();

    (managers, result)
}

#[test]
fn fatal_heal_commits_before_the_pending_defeat() {
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31050111,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);
    let (managers, result) = settle_hit(vec![312001261], Vec::new(), RuleOp::Skill(attack));
    assert_eq!(managers.hp.current(-1), 100);
    let healing = result
        .events
        .iter()
        .position(|event| {
            matches!(
                event,
                BattleEvent::HpHealed {
                    source_uid: -1,
                    target_uid: -1,
                    ..
                }
            )
        })
        .unwrap();
    let counter = result
        .events
        .iter()
        .position(|event| {
            matches!(event, BattleEvent::Hit(hit)
            if hit.source_uid == -1 && hit.target_uid == 10 && hit.skill_id == 312001262)
        })
        .unwrap();
    let immunity = result
        .events
        .iter()
        .position(|event| {
            matches!(event, BattleEvent::BuffAdded(change)
            if change.target_uid == -1 && change.buff_id == 3120006)
        })
        .unwrap();
    assert!(healing < counter && counter < immunity);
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
