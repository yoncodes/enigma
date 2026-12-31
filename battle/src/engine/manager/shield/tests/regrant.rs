use crate::engine::skill::{
    behavior::{BehaviorOpContext, rule_ops},
    effect::ParsedBehavior,
    rule::output::{BattleCommand, RuleOp},
    target::TargetPool,
};

use super::*;

#[test]
fn authored_grant_replaces_its_own_permanent_carrier() {
    crate::test_support::init_config();
    const SCULPTURE_SHIELD: i32 = 11710021;
    let unit = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(16_897),
        attr: Some(HeroAttribute {
            hp: Some(16_897),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![unit(-3), unit(-4)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let grant = |managers: &mut BattleManagers, source_uid| {
        let ops = rule_ops(
            BehaviorOpContext {
                source_uid,
                source_team: 2,
                target_uid: -3,
                active_skill_id: 1171002,
                transfer_count: 1,
                event: None,
                managers,
                pool: &pool,
                determinism: &mut Default::default(),
                modifiers: &mut Default::default(),
                target: &mut Default::default(),
            },
            &ParsedBehavior::new(1, "AddBuff", vec![SCULPTURE_SHIELD]),
        );
        let Some([RuleOp::Command(BattleCommand::Shield(command))]) = ops.as_deref() else {
            panic!("expected a configured shield grant");
        };
        execute(managers, *command).unwrap()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let first = grant(&mut managers, -3);
    assert_eq!(first.hp.unwrap().shield_granted.unwrap().after, 1_689);
    let first_uid = managers.buff.shield_carrier_uid(-3).unwrap();
    let other_source = grant(&mut managers, -4);
    assert!(other_source.retired.is_none());
    assert_eq!(managers.buff.shield_carrier_uid(-3), Some(first_uid));

    let renewal = grant(&mut managers, -3);
    let retired = renewal.retired.unwrap();
    assert_eq!(
        (retired.target_uid, retired.buff_uid, retired.value),
        (-3, first_uid, 1_689)
    );
    assert!(managers.buff.snapshot(-3, first_uid).is_none());
    let new_uid = managers.buff.shield_carrier_uid(-3).unwrap();
    assert_ne!(new_uid, first_uid);
    assert_eq!(managers.hp.original_shield_cap(-3, new_uid), Some(1_689));
    let replacement = renewal.buff.unwrap();
    assert_eq!(replacement.change.removed[0].buff.uid, Some(first_uid));
    assert_eq!(replacement.change.added.unwrap().buff.uid, Some(new_uid));
    assert_eq!(managers.hp.shield(-3), 1_689);
}

#[test]
fn weaker_authored_shield_grant_preserves_stronger_carrier_and_consumes_normal_uid() {
    crate::test_support::init_config();
    const STRONGER_SHIELD: i32 = 31270501;
    const WEAKER_SHIELD: i32 = 1239003051;
    const SUPPLY_SHIELD: i32 = 30941121;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(1),
                    current_hp: Some(10_000),
                    shield_value: Some(2_485),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(1_031),
                        buff_id: Some(STRONGER_SHIELD),
                        from_uid: Some(1),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    // Authored AddBuff of a weaker different-ID Shield (15% of 10,000 = 1,500 < 2,485)
    // discards the grant while advancing the normal buff UID lane by +2 (1033).
    let ops = rule_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 1,
            target_uid: 1,
            active_skill_id: 123900305,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut Default::default(),
            modifiers: &mut Default::default(),
            target: &mut Default::default(),
        },
        &ParsedBehavior::new(1, "AddBuff", vec![WEAKER_SHIELD]),
    );
    let Some([RuleOp::Command(BattleCommand::Shield(weaker))]) = ops.as_deref() else {
        panic!("expected a configured shield grant");
    };
    let discarded = execute(&mut managers, *weaker).unwrap();
    assert!(discarded.buff.is_none());
    assert!(discarded.hp.is_none());
    assert!(discarded.retired.is_none());
    assert_eq!(managers.hp.shield(1), 2_485);
    assert_eq!(managers.buff.shield_carrier_uid(1), Some(1_031));
    assert_eq!(
        managers
            .buff
            .snapshot(1, 1_031)
            .and_then(|buff| buff.duration),
        Some(3)
    );

    // The next normal buff grant on an unshielded ally receives 1035 (+4 from 1031),
    // proving the discarded weaker shield grant consumed 1033.
    let next_ops = rule_ops(
        BehaviorOpContext {
            source_uid: -1,
            source_team: 1,
            target_uid: 2,
            active_skill_id: 123900305,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut Default::default(),
            modifiers: &mut Default::default(),
            target: &mut Default::default(),
        },
        &ParsedBehavior::new(1, "AddBuff", vec![WEAKER_SHIELD]),
    );
    let Some([RuleOp::Command(BattleCommand::Shield(granted))]) = next_ops.as_deref() else {
        panic!("expected a configured shield grant");
    };
    let added = execute(&mut managers, *granted).unwrap();
    assert_eq!(
        added.buff.unwrap().change.added.unwrap().buff.uid,
        Some(1_035)
    );
    assert_eq!(managers.hp.shield(2), 1_500);

    // Contrasting control: SupplyShield2 preserves the existing carrier without consuming a UID.
    let supply = ShieldCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60183, "SupplyShield2"),
        },
        source_uid: 1,
        target_uid: 1,
        buff_id: SUPPLY_SHIELD,
        attribute_owner: crate::engine::manager::shield::ShieldAttributeOwner::Source,
        amount_attr: AttrId::Attack,
        amount_rate: 1_000,
        multiplier_bonus: None,
        cap: ShieldCap::Attribute {
            attr: AttrId::Attack,
            rate: 1_000,
        },
        scope: ShieldScope::Entity,
        carrier_uid: ShieldCarrierUid::Definition,
        carrier_duration: ShieldCarrierDuration::Preserve,
    };
    let supplied = execute(&mut managers, supply).unwrap();
    assert!(supplied.buff.is_none());
    assert_eq!(managers.hp.shield(1), 2_485);

    let follow_up = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 1,
            target_uid: 2,
            buff_id: 30880151,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    assert_eq!(follow_up.change.added.unwrap().buff.uid, Some(1_037));
}

#[test]
fn authored_grant_replaces_its_own_timed_carrier_when_not_weaker() {
    crate::test_support::init_config();
    const BOUQUET_SHIELD: i32 = 601001;
    let unit = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_660),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![unit(-3), unit(-4), unit(-6)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let grant = |managers: &mut BattleManagers, source_uid| {
        let ops = rule_ops(
            BehaviorOpContext {
                source_uid,
                source_team: 2,
                target_uid: -3,
                active_skill_id: 801750221,
                transfer_count: 1,
                event: None,
                managers,
                pool: &pool,
                determinism: &mut Default::default(),
                modifiers: &mut Default::default(),
                target: &mut Default::default(),
            },
            &ParsedBehavior::new(1, "AddBuff", vec![BOUQUET_SHIELD]),
        );
        let Some([RuleOp::Command(BattleCommand::Shield(command))]) = ops.as_deref() else {
            panic!("expected a configured shield grant");
        };
        execute(managers, *command).unwrap()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let first = grant(&mut managers, -6);
    assert_eq!(first.hp.unwrap().shield_granted.unwrap().after, 1_328);
    let first_uid = managers.buff.shield_carrier_uid(-3).unwrap();

    // Another source's timed grant does not retire the existing carrier.
    let other_source = grant(&mut managers, -4);
    assert!(other_source.retired.is_none());
    assert_eq!(managers.buff.shield_carrier_uid(-3), Some(first_uid));

    // Same-source timed re-grant with equal or stronger cap replaces the carrier.
    let renewal = grant(&mut managers, -6);
    let retired = renewal.retired.unwrap();
    assert_eq!(
        (retired.target_uid, retired.buff_uid, retired.value),
        (-3, first_uid, 1_328)
    );
    assert!(managers.buff.snapshot(-3, first_uid).is_none());
    let new_uid = managers.buff.shield_carrier_uid(-3).unwrap();
    assert_ne!(new_uid, first_uid);
    assert_eq!(managers.hp.shield(-3), 1_328);
    let replacement = renewal.buff.unwrap();
    assert_eq!(replacement.change.removed[0].buff.uid, Some(first_uid));
    assert_eq!(replacement.change.added.unwrap().buff.uid, Some(new_uid));

    // Same-source timed re-grant when current shield exceeds the new cap preserves the carrier.
    let stronger_fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-3),
                    current_hp: Some(10_000),
                    shield_value: Some(2_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_660),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(1_099),
                        buff_id: Some(BOUQUET_SHIELD),
                        from_uid: Some(-6),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                unit(-6),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let stronger_pool = TargetPool::from_fight(&stronger_fight);
    let mut stronger_managers = BattleManagers::seeded(&stronger_fight);
    let ops = rule_ops(
        BehaviorOpContext {
            source_uid: -6,
            source_team: 2,
            target_uid: -3,
            active_skill_id: 801750221,
            transfer_count: 1,
            event: None,
            managers: &stronger_managers,
            pool: &stronger_pool,
            determinism: &mut Default::default(),
            modifiers: &mut Default::default(),
            target: &mut Default::default(),
        },
        &ParsedBehavior::new(1, "AddBuff", vec![BOUQUET_SHIELD]),
    );
    let Some([RuleOp::Command(BattleCommand::Shield(command))]) = ops.as_deref() else {
        panic!("expected a configured shield grant");
    };
    let weaker_renewal = execute(&mut stronger_managers, *command).unwrap();
    assert!(weaker_renewal.retired.is_none());
    assert_eq!(stronger_managers.buff.shield_carrier_uid(-3), Some(1_099));
    assert_eq!(stronger_managers.hp.shield(-3), 2_000);
}
