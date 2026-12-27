use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    manager::BattleManagers,
    mechanic::nuo_di_ka::NuoDiKaCommand,
    runtime::determinism::RoundDeterminism,
    skill::{
        behavior::classify::BehaviorSpec,
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn configured_channel_points_drive_random_mass_damage_and_heal() {
    crate::test_support::init_config();
    let entity = |uid, team_type, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        team_type: Some(team_type),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            defense: Some(0),
            mdefense: Some(0),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 20_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 20_000), entity(-2, 2, 20_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .nuo_di_ka
        .execute(NuoDiKaCommand::Set {
            owner_uid: 10,
            points: 3,
            bloodtithe_consumed: 6,
            max_points: 30,
        })
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60209, "NuoDiKaDamage"),
        vec![31200135, 1000, 31200132, 1000, 100],
        Vec::new(),
    );

    let ops = emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31200173,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
        Some(crate::engine::skill::effect::catalog::global()),
    )
    .unwrap();

    assert_eq!(ops.len(), 12);
    assert_eq!(
        ops.iter()
            .filter(|op| matches!(op, RuleOp::NuoDiKaHit(_)))
            .count(),
        5
    );
    assert!(matches!(
        &ops[1],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            buff_id: 31200135,
            ..
        })))
    ));
    assert!(matches!(
        &ops[5],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
            selector: BuffRemoveSelector::ExactId(31200135),
            ..
        })))
    ));
    assert!(matches!(
        &ops[6],
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            buff_id: 31200132,
            ..
        })))
    ));
    let RuleOp::Command(BattleCommand::HpBatch(commands)) = &ops[10] else {
        panic!("expected one aggregated HP batch");
    };
    assert_eq!(commands.len(), 2);
    assert_eq!(
        commands
            .iter()
            .map(|command| match command {
                HpCommand::PreCappedMultiHitDamage(damage) => damage.amount,
                _ => 0,
            })
            .sum::<i32>(),
        41_000
    );
    assert!(matches!(
        ops.last(),
        Some(RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
            HpHeal { amount: 6_000, .. }
        ))))
    ));
}

#[test]
fn descriptor_reports_single_and_mass_buffs() {
    let behavior = ParsedBehavior::new(60209, "NuoDiKaDamage", vec![101, 100, 102, 200, 50]);

    assert_eq!(references(&behavior).buffs, vec![101, 102]);
}

#[test]
fn seeded_skill_target_choice_drives_random_hit_sequence() {
    crate::test_support::init_config();
    let entity = |uid, team_type, hp| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        team_type: Some(team_type),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1_000),
            defense: Some(0),
            mdefense: Some(0),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 20_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 20_000), entity(-2, 2, 20_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .nuo_di_ka
        .execute(NuoDiKaCommand::Set {
            owner_uid: 10,
            points: 3,
            bloodtithe_consumed: 6,
            max_points: 30,
        })
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_skill_target_choices([
        crate::engine::runtime::determinism::SkillTargetChoice {
            skill_id: 31200173,
            source_uid: 10,
            target_code: 0,
            targets: vec![-2, -1, -2],
            additional_targets: Vec::new(),
            crit_targets: Vec::new(),
            additional_crit_targets: Vec::new(),
        },
    ]);
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60209, "NuoDiKaDamage"),
        vec![31200135, 1000, 31200132, 1000, 100],
        Vec::new(),
    );

    let ops = emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31200173,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
        Some(crate::engine::skill::effect::catalog::global()),
    )
    .unwrap();

    let random_targets = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::NuoDiKaHit(hit) if !hit.mass => Some(hit.target_uid),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(random_targets, vec![-2, -1, -2]);
}

#[test]
fn damage_not_more_than_caps_each_nuo_di_ka_hit_not_the_aggregate() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    defense: Some(0),
                    mdefense: Some(0),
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
                current_hp: Some(30_000),
                attr: Some(HeroAttribute {
                    hp: Some(30_000),
                    defense: Some(0),
                    mdefense: Some(0),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(50),
                    buff_id: Some(5230193),
                    from_uid: Some(-1),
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
        .nuo_di_ka
        .execute(NuoDiKaCommand::Set {
            owner_uid: 10,
            points: 4,
            bloodtithe_consumed: 8,
            max_points: 30,
        })
        .unwrap();
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60209, "NuoDiKaDamage"),
        vec![31200135, 1000, 31200132, 1000, 100],
        Vec::new(),
    );
    let ops = emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 31200173,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
        Some(crate::engine::skill::effect::catalog::global()),
    )
    .unwrap();

    // 5230193 caps each single damage instance at 10% of 30,000 = 3,000.
    // Raw hits are 3,500 (random x4) and 5,000 (mass x1), each clamped to 3,000 -> 15,000 total.
    let per_hit_amounts: Vec<i32> = ops
        .iter()
        .filter_map(|op| match op {
            RuleOp::NuoDiKaHit(hit) => Some(hit.amount),
            _ => None,
        })
        .collect();
    assert_eq!(per_hit_amounts, vec![3_000, 3_000, 3_000, 3_000, 3_000]);

    let batch = ops
        .into_iter()
        .find_map(|op| match op {
            RuleOp::Command(BattleCommand::HpBatch(commands)) => Some(commands),
            _ => None,
        })
        .expect("expected aggregated HP batch");
    assert_eq!(batch.len(), 1);
    assert!(matches!(
        batch[0],
        HpCommand::PreCappedMultiHitDamage(HpDamage { amount: 15_000, .. })
    ));
    let changes = managers.execute_hp_batch(batch).unwrap();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].hp.map(|hp| hp.delta), Some(-15_000));
    assert_eq!(managers.hp.current(-1), 15_000);
}
