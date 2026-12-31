use sonettobuf::{Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

use crate::engine::{
    event::{
        kind::EventKind,
        payload::{BattleEvent, HitEvent},
    },
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
        hp::HurtDamageFromType,
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{
            SubscriptionKey,
            registry::{self, BuffActKind},
        },
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
    },
};

fn spotlight_subscriber(args: Vec<i32>) -> BuffActSubscriber {
    BuffActSubscriber {
        owner_uid: -5,
        source_uid: 10,
        team_type: 2,
        owner_alive: true,
        amount: 1,
        buff_uid: 1064,
        buff_id: 31110141,
        key: SubscriptionKey::new(
            EventKind::BeAttacked,
            DefinitionKey::new(900, "RandomBuffByCasterDamage"),
        ),
        act_type: "RandomBuffByCasterDamage".to_owned(),
        effect_time: 209,
        effect_condition: 0,
        args,
        raw: "900#4081,31110143,4150001#1,1,5".to_owned(),
    }
}

fn hit(source_uid: i64, target_uid: i64) -> BattleEvent {
    BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "Damage"),
        },
        source_uid,
        target_uid,
        skill_id: 311101814,
        amount: 100,
        resolved_damage: 100,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: false,
        damage_from: HurtDamageFromType::Skill,
        typed_attack: None,
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    })
}

#[test]
fn parses_and_validates_spotlight_csv_pairs() {
    let parsed = super::parse(&["4081,31110143,4150001".into(), "1,1,5".into()]).unwrap();
    assert_eq!(parsed, vec![4081, 1, 31110143, 1, 4150001, 5]);
    assert!(super::supports(&parsed));
    assert_eq!(
        registry::kind(900, "RandomBuffByCasterDamage"),
        Some(BuffActKind::RandomBuffByCasterDamage)
    );
    assert!(super::parse(&["4081,31110143".into(), "1".into()]).is_none());
    assert!(super::parse(&["".into(), "".into()]).is_none());
    assert!(!super::supports(&[]));
    assert!(!super::supports(&[4081]));
}

#[test]
fn grants_selected_debuff_only_when_hit_by_buff_caster_while_alive() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-5),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let subscriber = spotlight_subscriber(vec![4081, 1, 31110143, 1, 4150001, 5]);

    // Hit by another attacker (11 != 10) must not trigger.
    let other_hit = hit(11, -5);
    let mut determinism = RoundDeterminism::default();
    assert_eq!(
        super::rule_ops(&managers, &mut determinism, &subscriber, &other_hit),
        Some(Vec::new())
    );

    // Hit by Spotlight caster (10) emits NONE marker + selected debuff with paired amount.
    let caster_hit = hit(10, -5);
    determinism.enqueue_random_buffs([4150001]);
    let ops = super::rule_ops(&managers, &mut determinism, &subscriber, &caster_hit).unwrap();
    assert_eq!(ops.len(), 2);
    assert!(matches!(
        &ops[0],
        RuleOp::BuffFeatureMarker(marker)
            if marker.target_uid == -5
                && marker.effect_type == EffectType::None as i32
                && marker.effect_num == 31110141
                && marker.buff_act_id == 900
    ));
    assert!(matches!(
        &ops[1],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            source_uid: 10,
            target_uid: -5,
            buff_id: 4150001,
            amount: Some(5),
            occurrences: 1,
            ..
        })))
    ));

    // Dead owner (hp == 0) must not trigger.
    let dead_fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-5),
                current_hp: Some(0),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..fight
    };
    let dead_managers = BattleManagers::seeded(&dead_fight);
    assert_eq!(
        super::rule_ops(&dead_managers, &mut determinism, &subscriber, &caster_hit),
        Some(Vec::new())
    );
}
