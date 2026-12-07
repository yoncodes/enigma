use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::payload::BattleEvent,
    manager::{BattleManagers, hp::HpLoss},
    runtime::{
        change::BattleChange,
        determinism::RoundDeterminism,
        drain,
        executor::RuleOutcome,
        record::{FrameItem, SemanticFrame},
    },
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        effect::SkillEffectCatalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

fn lethal_hit(passives: Vec<i32>, buffs: Vec<BuffInfo>) -> (BattleManagers, drain::DrainResult) {
    settle_hit(passives, buffs, lethal_loss())
}

fn lethal_loss() -> RuleOp {
    RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30005, "LostLife"),
        },
        source_uid: 10,
        target_uid: -1,
        amount: 100,
        config_effect: 30005,
        hurt: None,
    })))
}

fn settle_hit(
    passives: Vec<i32>,
    buffs: Vec<BuffInfo>,
    hit: RuleOp,
) -> (BattleManagers, drain::DrainResult) {
    settle_hit_with(Vec::new(), passives, buffs, hit)
}

fn settle_hit_with(
    attacker_buffs: Vec<BuffInfo>,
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
                buffs: attacker_buffs,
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

#[test]
fn a_redefeat_during_the_recovery_settles_with_the_original_defeat() {
    let riposte = BuffInfo {
        uid: Some(30),
        buff_id: Some(2292031),
        from_uid: Some(10),
        ..Default::default()
    };
    let (managers, result) =
        settle_hit_with(vec![riposte], vec![312001261], Vec::new(), lethal_loss());
    assert_eq!(managers.hp.current(-1), 0);
    let position = |found: &dyn Fn(&BattleEvent) -> bool| {
        result
            .events
            .iter()
            .position(found)
            .expect("event published")
    };
    let counter = position(&|event| {
        matches!(event, BattleEvent::Hit(hit)
        if hit.source_uid == -1 && hit.skill_id == 312001262)
    });
    let immunity = position(&|event| {
        matches!(event, BattleEvent::BuffAdded(change)
        if change.target_uid == -1 && change.buff_id == 3120006)
    });
    let count =
        |found: &dyn Fn(&BattleEvent) -> bool| result.events.iter().filter(|e| found(e)).count();
    assert_eq!(
        count(&|event| matches!(event, BattleEvent::EntityDied(death) if death.target_uid == -1)),
        1
    );
    assert_eq!(
        count(&|event| matches!(event, BattleEvent::BuffAdded(change)
        if change.target_uid == -1 && change.buff_id == 3120006)),
        1
    );
    assert!(counter < immunity);
    fn deaths_of(frame: &SemanticFrame, uid: i64) -> usize {
        frame
            .items
            .iter()
            .map(|item| match item {
                FrameItem::Change(change) => {
                    usize::from(matches!(change.as_ref(), BattleChange::Death(death) if death.target_uid == uid))
                }
                FrameItem::Child(child) => deaths_of(child, uid),
                FrameItem::Cue(_) => 0,
            })
            .sum()
    }
    assert_eq!(
        result
            .frames
            .iter()
            .map(|frame| deaths_of(frame, -1))
            .sum::<usize>(),
        1
    );
}
