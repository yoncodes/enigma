use super::*;
use crate::engine::event::payload::{HitEvent, ShareRecipient};

#[test]
fn shared_damage_reaction_counts_only_the_recipients_own_shares() {
    crate::test_support::init_config();
    let entity = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, vec![434111]), entity(11, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::DamageShared {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(872, "ShareHurt"),
            },
            source_uid: -1,
            target_uid: 11,
            recipients: [10, 12, 13].map(ShareRecipient::new).to_vec(),
            action_receipts: Vec::new(),
            amount: 300,
            share_count: 3,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        },
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 434121), 1);
    assert_eq!(managers.buff.buff_id_amount(11, 434121), 1);

    let mut attacked_managers = BattleManagers::seeded(&fight);
    run_event(
        &mut attacked_managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::Hit(crate::engine::event::payload::HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(1, "SkillDamage"),
            },
            source_uid: -1,
            target_uid: 10,
            skill_id: 1,
            amount: 100,
            resolved_damage: 100,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 3,
            received_share_count: 0,
            action_receipts: Vec::new(),
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        }),
    )
    .unwrap();
    assert_eq!(attacked_managers.buff.buff_id_amount(10, 434121), 1);
    assert_eq!(attacked_managers.buff.buff_id_amount(11, 434121), 1);

    let mut genesis_managers = BattleManagers::seeded(&fight);
    run_event(
        &mut genesis_managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::DamageShared {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(30014, "OriginDamage"),
            },
            source_uid: -1,
            target_uid: 11,
            recipients: [10, 12, 13].map(ShareRecipient::new).to_vec(),
            action_receipts: Vec::new(),
            amount: 300,
            share_count: 3,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::SkillEffect,
        },
    )
    .unwrap();
    assert_eq!(genesis_managers.buff.buff_id_amount(10, 434121), 0);
    assert_eq!(genesis_managers.buff.buff_id_amount(11, 434121), 0);
}

#[test]
fn an_action_counts_each_committed_share_for_the_actual_recipient() {
    use crate::engine::manager::hp::HurtDamageFromType::{Skill, SkillEffect};

    let event = |damage_from, uids: &[i64]| BattleEvent::DamageShared {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(872, "ShareHurt"),
        },
        source_uid: -1,
        target_uid: 10,
        recipients: uids.iter().copied().map(ShareRecipient::new).collect(),
        action_receipts: Vec::new(),
        amount: 300,
        share_count: uids.len() as i32,
        damage_from,
    };
    let mut state = DrainState::default();
    let mut first = [event(Skill, &[10, 11, 12])];
    state.record_action_shared_damage(&[1], &first);
    state.record_action_shared_damage(&[1], &[event(Skill, &[10, 12])]);
    state.record_action_shared_damage(&[1], &[event(SkillEffect, &[10])]);
    for _ in 0..2 {
        state.bind_shared_damage(Some(&[1]), &mut first);
        let BattleEvent::DamageShared {
            recipients,
            action_receipts,
            ..
        } = &first[0]
        else {
            panic!("expected a split event");
        };
        assert_eq!(
            recipients
                .iter()
                .map(|recipient| recipient.action_count)
                .collect::<Vec<_>>(),
            [3, 1, 2]
        );
        let mut tally = action_receipts
            .iter()
            .map(|receipt| (receipt.uid, receipt.action_count))
            .collect::<Vec<_>>();
        tally.sort_unstable();
        assert_eq!(tally, [(10, 3), (11, 1), (12, 2)]);
    }
}

#[test]
fn each_ally_gains_a_layer_per_share_it_received_in_the_action() {
    crate::test_support::init_config();
    let entity = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, vec![434111]),
                entity(11, Vec::new()),
                entity(12, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let receipt = |uid, action_count| ShareRecipient { uid, action_count };

    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::DamageShared {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(872, "ShareHurt"),
            },
            source_uid: -1,
            target_uid: 12,
            recipients: vec![receipt(10, 2), receipt(11, 1)],
            action_receipts: vec![receipt(10, 2), receipt(11, 1)],
            amount: 300,
            share_count: 2,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        },
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 434121), 2);
    assert_eq!(managers.buff.buff_id_amount(11, 434121), 1);
    assert_eq!(managers.buff.buff_id_amount(12, 434121), 1);
}

#[test]
fn hit_with_shared_damage_grants_each_ally_its_action_share_count() {
    crate::test_support::init_config();
    let entity = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, vec![434111]),
                entity(11, Vec::new()),
                entity(12, Vec::new()),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let receipt = |uid, action_count| ShareRecipient { uid, action_count };

    // Carrier (10) was directly hit AND also received 1 share in the same mass attack;
    // ally 11 received 2 shares and ally 12 received 1 share.
    run_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::Hit(HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(0, "Damage"),
            },
            source_uid: -1,
            target_uid: 10,
            skill_id: 119401034,
            amount: 200,
            resolved_damage: 200,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 2,
            received_share_count: 1,
            action_receipts: vec![receipt(10, 1), receipt(11, 2), receipt(12, 1)],
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        }),
    )
    .unwrap();

    assert_eq!(managers.buff.buff_id_amount(10, 434121), 1);
    assert_eq!(managers.buff.buff_id_amount(11, 434121), 2);
    assert_eq!(managers.buff.buff_id_amount(12, 434121), 1);

    // Contrasting control: carrier (10) was directly hit without receiving shared damage
    // (received_share_count == 0), so only BeAttacked (22209) matches and every ally gains 1.
    let mut single_hit_managers = BattleManagers::seeded(&fight);
    run_event(
        &mut single_hit_managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        BattleEvent::Hit(HitEvent {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(0, "Damage"),
            },
            source_uid: -1,
            target_uid: 10,
            skill_id: 119401034,
            amount: 200,
            resolved_damage: 200,
            shield_absorbed: 0,
            is_crit: false,
            career_restraint: false,
            damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
            typed_attack: None,
            share_count: 2,
            received_share_count: 0,
            action_receipts: vec![receipt(11, 2), receipt(12, 1)],
            defeat: None,
            assassinate: false,
            ignore_riposte: false,
        }),
    )
    .unwrap();

    assert_eq!(single_hit_managers.buff.buff_id_amount(10, 434121), 1);
    assert_eq!(single_hit_managers.buff.buff_id_amount(11, 434121), 1);
    assert_eq!(single_hit_managers.buff.buff_id_amount(12, 434121), 1);
}
