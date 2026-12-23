use sonettobuf::{
    BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute, effect_type_enum::EffectType,
};

use crate::engine::{
    event::{bus::EventBus, payload::BattleEvent},
    fight::versions::FightVersion,
    manager::{
        BattleManagers,
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData, LinkedHit},
    },
    runtime::{
        determinism::RoundDeterminism,
        drain,
        executor::{RuleOutcome, execute_test_rule_op},
    },
    skill::{
        effect::SkillEffectCatalog,
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        target::{TargetContext, TargetPool},
    },
};

fn bank_fight(current_hp: i32, stored: i32) -> Fight {
    crate::test_support::init_config();
    let entity = |uid, team_type, current_hp, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let buff = |uid, buff_id, params| BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(11),
        act_common_params: params,
        ..Default::default()
    };
    Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, 1_000, Vec::new()),
                entity(
                    11,
                    1,
                    current_hp,
                    vec![
                        buff(20, 30800131, None),
                        buff(21, 30800141, Some(format!("770#{stored}#200"))),
                    ],
                ),
                entity(12, 1, 1_000, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1_000, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn hit(target_uid: i64, amount: i32) -> HpCommand {
    HpCommand::Damage(HpDamage {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(1, "SkillDamage"),
        },
        source_uid: -1,
        target_uid,
        amount,
        config_effect: -1,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: None,
        assassinate: false,
        ignore_riposte: false,
        hurt: HurtInfoData {
            from_uid: -1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 1,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Damage as i32,
            display_amount: None,
        },
        leech: None,
    })
}

#[test]
fn capped_bank_heals_before_the_absorbed_hit_and_stops_redirecting() {
    let fight = bank_fight(1_000, 175);
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let ops = [RuleOp::Command(BattleCommand::HpBatch(vec![
        hit(10, 500),
        hit(12, 500),
    ]))];
    let result = drain::run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        ops,
    )
    .unwrap();

    let batches = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::HpBatch(batch) => Some(batch),
            _ => None,
        })
        .collect::<Vec<_>>();
    let [batch] = batches.as_slice() else {
        panic!("the hit sequence must commit as one HP batch");
    };
    assert_eq!(batch.len(), 3);
    assert_eq!(
        batch.iter().map(|hit| hit.injury_bank.len()).sum::<usize>(),
        1
    );
    let losses = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::HpLost {
                target_uid, amount, ..
            } => Some((*target_uid, *amount)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(losses, [(11, 250), (10, 250), (12, 500)]);
    assert_eq!(super::super::state(&managers, 11).unwrap().current, 200);
    assert_eq!(managers.hp.current(11), 750);
    assert_eq!(managers.hp.current(10), 750);
    assert_eq!(managers.hp.current(12), 500);
}

#[test]
fn a_redirected_single_hit_keeps_single_command_semantics() {
    let mut managers = BattleManagers::seeded(&bank_fight(1_000, 175));
    let outcome = execute_test_rule_op(
        &mut managers,
        &mut EventBus::default(),
        RuleOp::Command(BattleCommand::Hp(hit(10, 500))),
    )
    .unwrap();
    let RuleOutcome::Hp(hit) = &outcome else {
        panic!("a redirect does not make a single hit an attack batch");
    };
    assert_eq!(hit.redirected.as_ref().unwrap().changes.target_uid, 11);
    assert_eq!(hit.changes.target_uid, 10);
    assert_eq!(outcome.injured_targets(), [11, 10]);
    assert_eq!(managers.hp.current(11), 750);
    assert_eq!(managers.hp.current(10), 750);
}

#[test]
fn linked_damage_uses_the_live_absorber() {
    let mut managers = BattleManagers::seeded(&bank_fight(1_000, 175));
    let HpCommand::Damage(mut damage) = hit(10, 500) else {
        panic!("expected a damage command");
    };
    damage.hurt.damage_from = HurtDamageFromType::Additional;
    let outcome = execute_test_rule_op(
        &mut managers,
        &mut EventBus::default(),
        RuleOp::Command(BattleCommand::LinkedDamage(vec![LinkedHit {
            target_uid: 10,
            commands: vec![HpCommand::Damage(damage)],
        }])),
    )
    .unwrap();
    let RuleOutcome::HpBatch(hits) = outcome else {
        panic!("expected the redirect and the remainder in the existing batch");
    };
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].changes.target_uid, 11);
    assert_eq!(hits[1].changes.target_uid, 10);
    assert_eq!(managers.hp.current(11), 750);
    assert_eq!(managers.hp.current(10), 750);
}

#[test]
fn buff_damage_is_not_redirected() {
    let mut managers = BattleManagers::seeded(&bank_fight(1_000, 175));
    let HpCommand::Damage(mut damage) = hit(10, 500) else {
        panic!("expected a damage command");
    };
    damage.hurt.damage_from = HurtDamageFromType::Buff;
    let outcome = execute_test_rule_op(
        &mut managers,
        &mut EventBus::default(),
        RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))),
    )
    .unwrap();
    let RuleOutcome::Hp(hit) = outcome else {
        panic!("expected the original single hit");
    };
    assert!(hit.redirected.is_none());
    assert_eq!(managers.hp.current(11), 1_000);
    assert_eq!(managers.hp.current(10), 500);
}

#[test]
fn bank_stores_the_loss_applied_after_the_threshold_heal() {
    let mut managers = BattleManagers::seeded(&bank_fight(100, 25));
    let mut events = EventBus::default();
    let outcome = execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Hp(hit(11, 190))),
    )
    .unwrap();
    let RuleOutcome::Hp(hit) = outcome else {
        panic!("expected one hit without a redirect");
    };
    assert_eq!(hit.injury_bank.len(), 1);
    assert_eq!(hit.changes.applied_damage(), 190);
    assert_eq!(managers.hp.current(11), 10);
    assert_eq!(super::super::state(&managers, 11).unwrap().current, 44);
}

#[test]
fn lethal_hit_stores_pre_clamp_damage_and_triggers_threshold_heal() {
    // 1_000 Max HP, threshold = 30 (3%), heal = 100 (10%), store = 10%.
    // Remaining HP = 40, stored = 20 (next crossing at 30).
    // A lethal hit of 200 stores 20 -> 40 (crossing 30), heals 100 (HP 40 -> 140),
    // and then the lethal 200 hit deals reduce_hp = -140 (HP -> 0).
    let mut managers = BattleManagers::seeded(&bank_fight(40, 20));
    let mut events = EventBus::default();
    let outcome = execute_test_rule_op(
        &mut managers,
        &mut events,
        RuleOp::Command(BattleCommand::Hp(hit(11, 200))),
    )
    .unwrap();
    let RuleOutcome::Hp(hit) = outcome else {
        panic!("expected one hit without a redirect");
    };
    assert_eq!(hit.injury_bank.len(), 1);
    assert_eq!(hit.injury_bank[0].heals.len(), 3);
    assert_eq!(super::super::state(&managers, 11).unwrap().current, 40);
    assert_eq!(managers.hp.current(11), 0);
    assert_eq!(hit.changes.hp.unwrap().delta, -140);
    assert_eq!(hit.changes.hp.unwrap().hurt.unwrap().reduce_hp, -140);
    assert!(hit.changes.caused_death());
}

#[test]
fn a_raw_hp_commit_cannot_discard_the_injury_bank_result() {
    let mut managers = BattleManagers::seeded(&bank_fight(100, 25));
    assert_eq!(
        managers.execute_hp(hit(11, 190)),
        Err(crate::engine::manager::hp::HpCommandError::MissingInjuryBankOutcome)
    );
    assert_eq!(managers.hp.current(11), 100);
    assert_eq!(super::super::state(&managers, 11).unwrap().current, 25);
}
