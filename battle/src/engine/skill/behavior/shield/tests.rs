use super::*;
use crate::engine::{
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillModifiers,
        target::{TargetContext, TargetPool},
    },
};

fn registered_carrier_uid(behavior: &ParsedBehavior) -> ShieldCarrierUid {
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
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
        behavior,
    )
    .unwrap();
    match ops.as_slice() {
        [RuleOp::Command(BattleCommand::Shield(command))] => command.carrier_uid,
        _ => panic!("expected one shield command"),
    }
}

#[test]
fn exact_supply_shield_routes_keep_distinct_carrier_uid_policies() {
    let kiperina = ParsedBehavior::new(
        60183,
        "SupplyShield2",
        vec![31170002, 102, 1500, 0, 102, 6500],
    );
    let marsha = ParsedBehavior::new(
        60259,
        "SupplyShield2",
        vec![31270012, 102, 1800, 0, 102, 6500, 201, 900],
    );

    assert_eq!(registered_carrier_uid(&kiperina), ShieldCarrierUid::Child);
    assert_eq!(
        registered_carrier_uid(&marsha),
        ShieldCarrierUid::SharedChild
    );
}

#[test]
fn supply_shield_uses_its_configured_buff_stack_rate() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![
                sonettobuf::FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(2_028),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(20),
                        buff_id: Some(4_150_001),
                        from_uid: Some(10),
                        layer: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                sonettobuf::FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::new(
        60183,
        "SupplyShield2",
        vec![
            30_941_121, 102, 1_500, 0, 102, 6_000, 102, 0, 4_150_001, 50, -1,
        ],
    );

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 30_941_124,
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
        [RuleOp::Command(BattleCommand::Shield(command))]
            if command.amount_rate == 1_650
                && command.cap == ShieldCap::Attribute { attr: AttrId::Attack, rate: 6_000 }
                && command.multiplier_bonus == Some((AttrId::Attack, 0))
    ));
    assert_eq!(
        ChildUidHandler::references(&behavior).buffs,
        [30_941_121, 4_150_001]
    );
    assert!(ChildUidHandler::supports(&behavior));
    assert!(!Handler::supports(&behavior));
    assert!(!ChildUidHandler::supports(&ParsedBehavior::new(
        60183,
        "SupplyShield2",
        vec![
            30_941_121, 102, 1_500, 1, 102, 6_000, 102, 0, 4_150_001, 50, -1,
        ],
    )));
    assert!(!ChildUidHandler::supports(&ParsedBehavior::new(
        60183,
        "SupplyShield2",
        vec![
            30_941_121, 102, 1_500, 0, 102, 6_000, 102, 0, 4_150_001, 50, 1,
        ],
    )));
}

#[test]
fn marsha_shield_emits_its_critical_rate_bonus() {
    let behavior = ParsedBehavior::new(
        60259,
        "SupplyShield2",
        vec![31270012, 102, 1800, 0, 102, 6500, 201, 900],
    );
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 11,
            active_skill_id: 31270124,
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

    assert!(
        matches!(ops.as_slice(), [RuleOp::Command(BattleCommand::Shield(command))]
        if command.multiplier_bonus == Some((AttrId::CriticalRate, 900)))
    );
}

#[test]
fn team_share_behavior_keeps_its_exact_shield_scope() {
    let behavior = ParsedBehavior::new(
        60290,
        "SupplyTeamShareShield",
        vec![31430144, 102, 2800, 0, 102, 12500],
    );
    let managers = BattleManagers::default();
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31430144,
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

    assert!(
        matches!(ops.as_slice(), [RuleOp::Command(BattleCommand::Shield(command))]
            if command.scope == ShieldScope::TeamShared)
    );
    assert_eq!(
        super::super::registry::find(&behavior)
            .unwrap()
            .output_owner,
        super::super::registry::OutputOwner::SetupParent
    );
}

#[test]
fn supply_shield_60183_preserves_existing_carrier_duration() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::new(
        60183,
        "SupplyShield2",
        vec![31170002, 102, 1500, 0, 102, 6500],
    );
    let mut managers = BattleManagers::seeded(&sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                shield_value: Some(1_500),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(50),
                    buff_id: Some(31170002),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31170121,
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

    let [RuleOp::Command(BattleCommand::Shield(command))] = ops.as_slice() else {
        panic!("expected one shield command");
    };
    assert_eq!(command.carrier_duration, ShieldCarrierDuration::Preserve);

    let changes = crate::engine::manager::shield::execute(&mut managers, *command).unwrap();
    assert!(changes.buff.is_none());
    assert_eq!(managers.buff.snapshot(10, 50).unwrap().duration, Some(1));
    assert_eq!(managers.hp.shield(10), 3_000);
}

#[test]
fn supply_shield_60118_scales_from_current_hp_and_stacks_on_existing_shield() {
    crate::test_support::init_config();
    let behavior = ParsedBehavior::new(60118, "SupplyShield", vec![6305008, 100, 500, 2000]);
    let mut managers = BattleManagers::seeded(&sonettobuf::Fight {
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(-5),
                team_type: Some(2),
                current_hp: Some(218_589),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_002_573),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let initial = ShieldCommand {
        origin: CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Behavior,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: -5,
        target_uid: -5,
        buff_id: 6305008,
        attribute_owner: crate::engine::manager::shield::ShieldAttributeOwner::Source,
        amount_attr: AttrId::Hp,
        amount_rate: 1_000,
        multiplier_bonus: None,
        cap: ShieldCap::Attribute {
            attr: AttrId::Hp,
            rate: 1_000,
        },
        scope: ShieldScope::Entity,
        carrier_uid: ShieldCarrierUid::Definition,
        carrier_duration: ShieldCarrierDuration::Preserve,
    };
    let seeded = crate::engine::manager::shield::execute(&mut managers, initial).unwrap();
    assert!(seeded.buff.is_some());
    assert_eq!(managers.hp.shield(-5), 1_002_573);

    let pool = TargetPool::default();
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let ops = super::super::rule_ops(
        BehaviorOpContext {
            source_uid: -5,
            source_team: 2,
            target_uid: -5,
            active_skill_id: 6302142,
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

    let [RuleOp::Command(BattleCommand::Shield(command))] = ops.as_slice() else {
        panic!("expected one shield command");
    };
    assert_eq!(command.amount_attr, AttrId::CurrentHp);

    let changes = crate::engine::manager::shield::execute(&mut managers, *command).unwrap();
    assert!(changes.buff.is_none());
    assert_eq!(changes.hp.unwrap().shield_granted.unwrap().added, 109_294);
    assert_eq!(managers.hp.shield(-5), 1_111_867);
}
