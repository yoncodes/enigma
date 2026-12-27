use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        hp::{HpHeal, HpHealKind, HpLoss},
    },
    skill::rule::{CommandOrigin, RuleDomain},
};
use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

fn defeated(target_uid: i64) -> (BattleManagers, PendingDeath) {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(target_uid),
                current_hp: Some(50),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let death = managers
        .hp
        .execute_command(HpCommand::Lose(HpLoss {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(30014, "OriginDamage"),
            },
            source_uid: 1,
            target_uid,
            amount: 50,
            config_effect: 0,
            hurt: None,
        }))
        .unwrap()
        .death
        .expect("the loss defeats the subject");
    (managers, death)
}

fn heal(source_uid: i64, target_uid: i64) -> RuleOp {
    RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(20001, "Heal"),
        },
        source_uid,
        target_uid,
        amount: 30,
        config_effect: 0,
        kind: HpHealKind::Normal,
    })))
}

#[test]
fn a_heal_on_the_dying_subject_recovers_its_defeat_whatever_rule_cast_it() {
    let (managers, death) = defeated(10);
    let mut settlements = Settlements::default();
    settlements.enter(&[death]);
    let trigger = SkillOpTrigger::Event(BattleEvent::EntityDied(EntityDiedEvent {
        source_uid: 1,
        target_uid: 10,
    }));

    assert!(
        settlements
            .recovery(&managers.hp, &trigger, &heal(11, 10))
            .is_some()
    );
    assert!(
        settlements
            .recovery(&managers.hp, &trigger, &heal(10, 11))
            .is_none()
    );
}

#[test]
fn published_deaths_are_recorded_once_and_consumed_once() {
    let (_, death) = defeated(10);
    let mut settlements = Settlements::default();

    settlements.record_published_death(death);
    settlements.record_published_death(death);

    assert!(settlements.take_published_death(death));
    assert!(!settlements.take_published_death(death));
}
