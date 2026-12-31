use crate::engine::event::{kind::EventKind, subscription::SubscriptionKey};

use super::*;

#[test]
fn skill_cast_publishes_the_feature_without_owning_carrier_consumption() {
    let mut subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillCast,
            crate::engine::skill::rule::DefinitionKey::new(827, "Bullet"),
        ),
        act_type: "Bullet".to_owned(),
        effect_time: 208,
        effect_condition: 3,
        args: Vec::new(),
        raw: "827".to_owned(),
    };

    let definition = super::super::registry::find(827, "Bullet").unwrap();
    assert_eq!(
        definition.runtime.frame.frame_scope,
        super::super::registry::RuntimeFrameScope::SubscriberFrame
    );
    assert_eq!(
        definition.runtime.frame.frame_source,
        super::super::registry::RuntimeFrameSource::Applier
    );
    let event = BattleEvent::SkillAction(attack());
    assert!(matches!(
        rule_ops(&subscriber, &event).as_deref(),
        Some([RuleOp::Publish(BattleEvent::BuffFeatureTriggered(trigger))])
            if trigger.owner_uid == 10
                && trigger.target_uid == -1
                && trigger.buff_uid == 20
                && trigger.act_id == 827
    ));
    subscriber.owner_alive = false;
    assert_eq!(rule_ops(&subscriber, &event), Some(Vec::new()));
}

fn attack() -> crate::engine::skill::action::SkillActionEvent {
    crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        target_uid: -1,
        skill_id: 100,
        is_attack: true,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: crate::engine::skill::action::SkillPhase::HitPassives,
        skill_slot: 0,
        rank: 1,
        skill_type: 0,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: crate::engine::skill::action::SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    }
}

#[test]
fn a_counted_target_bullet_spends_when_no_target_receives_the_grant() {
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{effect::SkillEffectCatalog, subscriber::for_active_buffs, target::TargetPool},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30920151),
                    from_uid: Some(10),
                    count: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let grant = for_active_buffs(&managers, EventKind::SkillCast)
        .into_iter()
        .find(|buff| buff.act_type == "AddToTarget")
        .unwrap();
    assert!(matches!(
        recipients(&managers, &grant, true),
        RecipientScope::Primary
    ));
    for (buff_id, debuff_id) in [(722501, 722503), (8112651, 4011)] {
        let compound = BuffActSubscriber {
            buff_id,
            args: vec![1, debuff_id],
            ..grant.clone()
        };
        assert!(matches!(
            recipients(&managers, &compound, true),
            RecipientScope::Action
        ));
    }
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        target_uid: 0,
        target_uids: Vec::new(),
        ..attack()
    });
    let ops = add_to_target(&mut RuntimeContext {
        paid_assist_grants: &[],
        managers: &managers,
        catalog: &catalog,
        pool: &pool,
        determinism: &mut determinism,
        subscriber: &grant,
        event: Some(&event),
    })
    .unwrap();
    assert!(ops.is_empty());

    let settlements = counted_attack_charge_settlements(
        &managers,
        &crate::engine::skill::action::SkillActionEvent {
            target_uid: 0,
            target_uids: Vec::new(),
            ..attack()
        },
    );
    assert!(matches!(
        settlements.as_slice(),
        [AttackChargeSettlement {
            owner_uid: 10,
            source_uid: 10,
            buff_uid: 20,
            buff_id: 30920151,
            command: BuffCommand::ConsumeAttackCharge(BuffConsume {
                selector: BuffSelector::Uid(20),
                amount: 1,
                ..
            }),
            ..
        }]
    ));
}

#[test]
fn before_attack_target_bullet_518_uses_primary_target_spends_charge_and_emits_add_wire_marker() {
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{effect::SkillEffectCatalog, subscriber::for_active_buffs, target::TargetPool},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let wire = super::super::wire::find(518, "AddToTarget").unwrap();
    assert_eq!(
        wire.markers(super::super::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::Addtotarget as i32]
    );
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(91130035),
                        from_uid: Some(99),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(91130034),
                        from_uid: Some(99),
                        count: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let grant = for_active_buffs(&managers, EventKind::SkillAction)
        .into_iter()
        .find(|buff| buff.key.definition.opcode == 518)
        .unwrap();
    assert!(matches!(
        recipients(&managers, &grant, true),
        RecipientScope::Primary
    ));
    let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        target_uid: 0,
        target_uids: Vec::new(),
        ..attack()
    });
    let ops = before_attack_add_to_target(&mut RuntimeContext {
        paid_assist_grants: &[],
        managers: &managers,
        catalog: &catalog,
        pool: &pool,
        determinism: &mut determinism,
        subscriber: &grant,
        event: Some(&event),
    })
    .unwrap();
    assert!(ops.is_empty());

    let settlements = counted_attack_charge_settlements(&managers, &attack());
    assert!(matches!(
        settlements.as_slice(),
        [AttackChargeSettlement {
            owner_uid: 10,
            source_uid: 99,
            buff_uid: 20,
            buff_id: 91130035,
            command: BuffCommand::ConsumeAttackCharge(BuffConsume {
                selector: BuffSelector::Uid(20),
                amount: 1,
                ..
            }),
            ..
        }]
    ));
    let non_attack = crate::engine::skill::action::SkillActionEvent {
        is_attack: false,
        ..attack()
    };
    assert!(counted_attack_charge_settlements(&managers, &non_attack).is_empty());
}

#[test]
fn before_attack_target_bullet_518_skips_no_op_exclusion_grant_unless_target_has_removable_status()
{
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{effect::SkillEffectCatalog, subscriber::for_active_buffs, target::TargetPool},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let run_with_enemy_buffs = |enemy_buffs: Vec<BuffInfo>| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(91130035),
                        from_uid: Some(99),
                        count: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(1_000),
                    buffs: enemy_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let pool = TargetPool::from_fight(&fight);
        let mut determinism = RoundDeterminism::default();
        let grant = for_active_buffs(&managers, EventKind::SkillAction)
            .into_iter()
            .find(|buff| buff.key.definition.opcode == 518)
            .unwrap();
        let event = BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
            phase: crate::engine::skill::action::SkillPhase::Immediate,
            ..attack()
        });
        before_attack_add_to_target(&mut RuntimeContext {
            paid_assist_grants: &[],
            managers: &managers,
            catalog: &catalog,
            pool: &pool,
            determinism: &mut determinism,
            subscriber: &grant,
            event: Some(&event),
        })
        .unwrap()
    };

    // Undispellable Regen (90031, type=5 cannotRemove=true) and Moribund (22301843, type=8)
    // do not match 8112652's removable exclusion set (1#1,3,5): skip ADDTOTARGET and Grant.
    let no_op_ops = run_with_enemy_buffs(vec![
        BuffInfo {
            uid: Some(30),
            buff_id: Some(90031),
            from_uid: Some(-1),
            layer: Some(2),
            ..Default::default()
        },
        BuffInfo {
            uid: Some(31),
            buff_id: Some(22301843),
            from_uid: Some(-1),
            count: Some(1),
            ..Default::default()
        },
    ]);
    assert!(no_op_ops.is_empty(), "{no_op_ops:#?}");

    // Removable Pos Status (22301631 Feral Instinct, type=5 cannotRemove=false) matches:
    // emit ADDTOTARGET marker and Grant 8112652.
    let dispel_ops = run_with_enemy_buffs(vec![BuffInfo {
        uid: Some(32),
        buff_id: Some(22301631),
        from_uid: Some(-1),
        duration: Some(3),
        ..Default::default()
    }]);
    assert!(
        dispel_ops.iter().any(|wrapped| matches!(
            &wrapped.op,
            RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Buff(
                BuffCommand::Grant(grant)
            )) if grant.target_uid == -1 && grant.buff_id == 8112652
        )),
        "{dispel_ops:#?}"
    );
}

#[test]
fn counted_extra_action_bullet_settles_at_hit_passives_in_buff_uid_order() {
    use crate::engine::manager::BattleManagers;
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                buffs: vec![
                    BuffInfo {
                        uid: Some(1550),
                        buff_id: Some(91130035),
                        from_uid: Some(99),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(1552),
                        buff_id: Some(91130038),
                        from_uid: Some(99),
                        count: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(1554),
                        buff_id: Some(91130034),
                        from_uid: Some(99),
                        count: Some(1),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    let settlements = counted_attack_charge_settlements(&managers, &attack());
    assert_eq!(
        settlements
            .iter()
            .map(|entry| (entry.buff_uid, entry.buff_id, entry.source_uid))
            .collect::<Vec<_>>(),
        vec![(1550, 91130035, 99), (1552, 91130038, 99)]
    );
    let non_attack = crate::engine::skill::action::SkillActionEvent {
        is_attack: false,
        ..attack()
    };
    assert!(counted_attack_charge_settlements(&managers, &non_attack).is_empty());
}

#[test]
fn diamond_bullet_874_registers_exact_add_marker_and_arg_validation() {
    let def = super::super::registry::find(874, "DiamondBullet")
        .expect("buff_act 874 DiamondBullet must be registered");
    assert_eq!(def.kind, BuffActKind::DiamondBullet);
    let supports = def.supports.expect("DiamondBullet arg validator");
    assert!(supports(&[1]));
    assert!(!supports(&[]));
    assert!(!supports(&[2]));
    let wire = super::super::wire::find(874, "DiamondBullet")
        .expect("buff_act 874 DiamondBullet wire definition must exist");
    assert_eq!(
        wire.markers(super::super::wire::WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::None as i32]
    );
    assert!(
        wire.markers(super::super::wire::WirePhase::Refresh)
            .is_empty()
    );
}
