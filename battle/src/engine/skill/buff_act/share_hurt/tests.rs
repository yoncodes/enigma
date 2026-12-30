use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use crate::engine::{
    event::payload::{BattleEvent, HitEvent},
    manager::{
        BattleManagers,
        hp::{
            DamageEffectKind, HpChanges, HpCommand, HpDamage, HpLoss, HurtDamageFromType,
            HurtInfoData,
        },
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

fn managers(dead: &[i64], stacks: i32) -> BattleManagers {
    crate::test_support::init_config();
    let entity = |(position, uid): (i32, i64)| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(1),
        current_hp: Some(if dead.contains(&uid) {
            0
        } else if uid == 11 && stacks < 0 {
            100
        } else {
            10_000
        }),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        buffs: (uid == 10)
            .then(|| BuffInfo {
                uid: Some(50),
                buff_id: Some(31090121),
                from_uid: Some(13),
                layer: Some(stacks.abs()),
                ..Default::default()
            })
            .into_iter()
            .collect(),
        ..Default::default()
    };
    BattleManagers::seeded(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: [(1, 10), (2, 11), (3, 12), (4, 13)]
                .into_iter()
                .map(entity)
                .collect(),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(10_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    })
}

fn hit(target_uid: i64, damage_from: HurtDamageFromType) -> HpDamage {
    HpDamage {
        origin: CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(1, "SkillDamage"),
        },
        source_uid: -1,
        target_uid,
        amount: 2102,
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
            damage_from,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Damage as i32,
            display_amount: None,
        },
        leech: None,
    }
}

fn shares(changes: &HpChanges) -> Vec<(i64, i32)> {
    changes
        .shared_hurt
        .as_ref()
        .map(|shared| {
            shared
                .shares
                .iter()
                .map(|share| {
                    (
                        share.target_uid,
                        share.hp.map(|hp| -hp.delta).unwrap_or_default(),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_hit_on_the_holder_is_split_before_it_lands() {
    let mut managers = managers(&[], 3);

    let changes = managers
        .execute_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Skill)))
        .unwrap();

    assert_eq!(shares(&changes), vec![(11, 525), (12, 525), (13, 525)]);
    assert!(managers.buff.has_buff_id(10, 31090121));
    for uid in [10, 11, 12, 13] {
        assert_eq!(managers.hp.current(uid), 10_000 - 525);
    }
}

#[test]
fn a_lethal_split_credits_only_the_damage_applied() {
    let mut managers = managers(&[], 3);
    managers.hp.lose(10, 9_900, 0, None).unwrap();

    let changes = managers
        .execute_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Skill)))
        .unwrap();

    assert!(changes.caused_death());
    assert_eq!(shares(&changes), vec![(11, 525), (12, 525), (13, 525)]);
    assert_eq!(managers.hp.total_damage_dealt(-1), 1_675);
}

#[test]
fn a_split_publishes_the_attacker_and_the_holder_once() {
    let mut managers = managers(&[], 3);

    let changes = managers
        .execute_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Skill)))
        .unwrap();

    let shared = changes
        .events()
        .into_iter()
        .filter_map(|event| match event {
            BattleEvent::DamageShared {
                source_uid,
                target_uid,
                recipients,
                amount,
                share_count,
                ..
            } => Some((
                source_uid,
                target_uid,
                recipients
                    .into_iter()
                    .map(|recipient| recipient.uid)
                    .collect::<Vec<_>>(),
                amount,
                share_count,
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(shared, vec![(-1, 10, vec![11, 12, 13], 1_575, 3)]);
    assert!(changes.events().iter().any(|event| {
        matches!(
            event,
            BattleEvent::Hit(HitEvent {
                target_uid: 10,
                damage_from: HurtDamageFromType::Skill,
                typed_attack: None,
                share_count: 3,
                ..
            })
        )
    }));
}

#[test]
fn dead_allies_are_left_out_of_the_split() {
    let mut managers = managers(&[13], 3);

    let changes = managers
        .execute_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Skill)))
        .unwrap();

    assert_eq!(shares(&changes), vec![(11, 700), (12, 700)]);
    assert_eq!(managers.hp.current(10), 10_000 - 700);
}

#[test]
fn a_holder_spent_mid_batch_takes_the_next_hit_unsplit() {
    let mut managers = managers(&[], 1);

    let batch = managers
        .execute_hp_batch(vec![
            HpCommand::Damage(hit(10, HurtDamageFromType::Skill)),
            HpCommand::Damage(hit(10, HurtDamageFromType::Skill)),
        ])
        .unwrap();

    assert_eq!(batch.len(), 2);
    assert_eq!(shares(&batch[0]).len(), 3);
    assert!(batch[1].shared_hurt.is_none());
    assert!(!managers.buff.has_buff_id(10, 31090121));
    assert_eq!(managers.hp.current(10), 10_000 - 525 - 2102);
    assert_eq!(managers.hp.current(11), 10_000 - 525);
}

#[test]
fn a_mixed_batch_stays_one_attack() {
    let mut managers = managers(&[], 3);

    let batch = managers
        .execute_hp_batch(vec![
            HpCommand::Damage(hit(11, HurtDamageFromType::Skill)),
            HpCommand::Damage(hit(10, HurtDamageFromType::Skill)),
        ])
        .unwrap();

    assert_eq!(batch.len(), 2);
    assert!(batch[0].shared_hurt.is_none());
    assert_eq!(shares(&batch[1]), vec![(11, 525), (12, 525), (13, 525)]);
    assert_eq!(managers.hp.current(11), 10_000 - 2102 - 525);
}

#[test]
fn skill_effect_shares_keep_their_config_effect_and_ids() {
    let mut managers = managers(&[], 3);
    let mut genesis = hit(10, HurtDamageFromType::SkillEffect);
    genesis.config_effect = 30014;
    genesis.hurt.effect_id = 109380001;
    genesis.hurt.skill_id = 109380001;

    let changes = managers.execute_hp(HpCommand::Damage(genesis)).unwrap();

    let share = &changes.shared_hurt.as_ref().unwrap().shares[0];
    let hurt = share.hp.and_then(|hp| hp.hurt).unwrap();
    assert_eq!(
        (hurt.damage_from, hurt.effect_id, hurt.skill_id),
        (HurtDamageFromType::ShareHurt, 109380001, 109380001)
    );
}

#[test]
fn hp_losses_and_non_attack_damage_are_not_split() {
    let mut managers = managers(&[], 3);
    let damage = hit(10, HurtDamageFromType::Skill);

    let lost = managers
        .execute_hp(HpCommand::Lose(HpLoss {
            origin: damage.origin,
            source_uid: damage.source_uid,
            target_uid: 10,
            amount: 100,
            config_effect: -1,
            hurt: Some(damage.hurt),
        }))
        .unwrap();
    let burned = managers
        .execute_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Buff)))
        .unwrap();

    assert!(lost.shared_hurt.is_none() && burned.shared_hurt.is_none());
    assert_eq!(managers.hp.current(11), 10_000);
}

#[test]
fn two_hits_in_one_batch_spend_two_stacks() {
    let mut managers = managers(&[], 2);

    let batch = managers
        .execute_hp_batch(vec![
            HpCommand::Damage(hit(10, HurtDamageFromType::Skill)),
            HpCommand::Damage(hit(10, HurtDamageFromType::Skill)),
        ])
        .unwrap();

    assert!(batch.iter().all(|changes| changes.shared_hurt.is_some()));
    assert_eq!(
        batch[1]
            .shared_hurt
            .as_ref()
            .unwrap()
            .consumed
            .change
            .removed[0]
            .buff
            .layer,
        Some(0)
    );
    assert!(!managers.buff.has_buff_id(10, 31090121));
    assert_eq!(managers.hp.current(11), 10_000 - 525 - 525);
}

#[test]
fn an_ally_killed_by_a_share_reaches_death_settlement() {
    // A negative stack count marks ally 11 as nearly dead in this fixture.
    let mut managers = managers(&[], -3);

    let execution = managers
        .execute_rule_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Skill)))
        .unwrap();
    let mut outcome = crate::engine::runtime::executor::RuleOutcome::Hp(Box::new(execution));

    assert_eq!(outcome.death_count(), 1);
    assert!(outcome.injured_targets().contains(&11));
    let deaths = outcome.take_deaths();
    assert_eq!(
        deaths
            .iter()
            .map(|death| death.transition().target_uid)
            .collect::<Vec<_>>(),
        vec![11]
    );
}

#[test]
fn a_leeching_hit_heals_the_attacker_after_every_piece() {
    use sonettobuf::effect_type_enum::EffectType;

    let mut managers = managers(&[], 3);
    managers.hp.lose(-1, 5_000, 0, None).unwrap();
    let damage = HpDamage {
        leech: Some(crate::engine::manager::hp::HpLeech {
            rate: 300,
            efficacy: 1000,
            hit_amount: 2102,
        }),
        ..hit(10, HurtDamageFromType::Skill)
    };

    let changes = managers.execute_hp(HpCommand::Damage(damage)).unwrap();

    assert_eq!(managers.hp.current(-1), 5_000 + 4 * 157);
    assert_eq!(
        changes
            .leech
            .as_ref()
            .and_then(|leech| leech.hp)
            .map(|hp| hp.delta),
        Some(157)
    );
    let effects = crate::engine::packet::timeline::project_change_for_test(
        &crate::engine::runtime::change::BattleChange::Hp(Box::new(changes)),
    )
    .unwrap()
    .into_iter()
    .filter(|effect| effect.effect_type != Some(EffectType::Buffupdate as i32))
    .map(|effect| (effect.effect_type.unwrap_or_default(), effect.target_id))
    .collect::<Vec<_>>();
    let piece = |kind: EffectType, uid: i64| {
        [
            (kind as i32, Some(uid)),
            (EffectType::Bloodlust as i32, Some(-1)),
        ]
    };
    assert_eq!(
        effects,
        [
            piece(EffectType::Sharehurt, 11),
            piece(EffectType::Sharehurt, 12),
            piece(EffectType::Sharehurt, 13),
        ]
        .concat()
        .into_iter()
        .chain([(EffectType::Damage as i32, Some(10))])
        .collect::<Vec<_>>()
    );
}

#[test]
fn skill_effect_origin_damage_loss_splits_and_keeps_config_effect_and_ids() {
    use sonettobuf::effect_type_enum::EffectType;

    let mut managers = managers(&[13], 3);
    let genesis_hit = HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30015, "OriginDamageCanCrit"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 14_754,
        config_effect: 30015,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: true,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 306601841,
            skill_id: 306601841,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Origincrit as i32,
            display_amount: None,
        }),
    };

    let changes = managers.execute_hp(HpCommand::Lose(genesis_hit)).unwrap();
    assert!(changes.events().into_iter().any(|event| {
        matches!(
            event,
            BattleEvent::DamageShared {
                source_uid: -1,
                target_uid: 10,
                amount: 9_836,
                share_count: 2,
                damage_from: HurtDamageFromType::SkillEffect,
                ..
            }
        )
    }));
    assert_eq!(shares(&changes), vec![(11, 4_918), (12, 4_918)]);
    assert_eq!(changes.hp.map(|hp| hp.delta), Some(-4_918));
    assert_eq!(managers.hp.current(10), 10_000 - 4_918);
    assert_eq!(managers.hp.current(11), 10_000 - 4_918);
    assert_eq!(managers.hp.current(12), 10_000 - 4_918);
    let share = &changes.shared_hurt.as_ref().unwrap().shares[0];
    let share_hurt = share.hp.and_then(|hp| hp.hurt).unwrap();
    assert_eq!(
        (
            share.hp.map(|hp| hp.config_effect),
            share_hurt.damage_from,
            share_hurt.effect_id,
            share_hurt.skill_id,
        ),
        (
            Some(30015),
            HurtDamageFromType::ShareHurt,
            306601841,
            306601841
        )
    );
    assert_eq!(
        changes
            .shared_hurt
            .as_ref()
            .unwrap()
            .consumed
            .change
            .refreshed[0]
            .after
            .layer,
        Some(2)
    );

    // Non-Genesis SkillEffect HpLoss (e.g., hurt_effect_type = 0) stays unsplit.
    let plain_loss = HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30015, "OriginDamageCanCrit"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 300,
        config_effect: 30015,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 306601841,
            skill_id: 306601841,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        }),
    };
    let unsplit = managers.execute_hp(HpCommand::Lose(plain_loss)).unwrap();
    assert!(unsplit.shared_hurt.is_none());

    // Pre-populated display_amount on a split Origindamage HpLoss is scaled to holder_amount.
    let display_loss = HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60146, "OriginDamageByTeamAttr"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 14_754,
        config_effect: 60146,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 306601841,
            skill_id: 306601841,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Origindamage as i32,
            display_amount: Some(14_754),
        }),
    };
    let scaled = managers.execute_hp(HpCommand::Lose(display_loss)).unwrap();
    assert_eq!(
        scaled
            .hp
            .and_then(|hp| hp.hurt)
            .and_then(|hurt| hurt.display_amount),
        Some(4_918)
    );
}

#[test]
fn shared_genesis_loss_at_lock_hp_floor_emits_damage_shared_without_panicking() {
    use crate::engine::manager::buff::{BuffCommand, BuffGrant};
    use sonettobuf::effect_type_enum::EffectType;

    let mut managers = managers(&[13], 2);
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 4200995,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    managers.hp.lose(10, 5_000, 0, None).unwrap();

    let genesis_hit = HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30015, "OriginDamageCanCrit"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 14_754,
        config_effect: 30015,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: true,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 306601841,
            skill_id: 306601841,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Origincrit as i32,
            display_amount: None,
        }),
    };

    let changes = managers.execute_hp(HpCommand::Lose(genesis_hit)).unwrap();
    assert!(changes.hp.is_none());
    assert!(changes.damage.is_none());
    assert_eq!(shares(&changes), vec![(11, 4_918), (12, 4_918)]);
    assert!(changes.events().into_iter().any(|event| {
        matches!(
            event,
            BattleEvent::DamageShared {
                source_uid: -1,
                target_uid: 10,
                amount: 9_836,
                share_count: 2,
                damage_from: HurtDamageFromType::SkillEffect,
                ..
            }
        )
    }));
}

#[test]
fn shared_damage_preserves_primary_career_restraint() {
    let managers = managers(&[11, 12], 3);
    let spent = std::collections::HashMap::new();

    let mut restrained_hit = hit(10, HurtDamageFromType::Skill);
    restrained_hit.hurt.career_restraint = true;
    let restrained_plan = super::plan(
        &managers.buff,
        &managers.hp,
        &managers.entity,
        &restrained_hit,
        &spent,
    )
    .unwrap();
    assert!(
        restrained_plan
            .shares
            .iter()
            .all(|share| share.hurt.is_some_and(|hurt| hurt.career_restraint))
    );

    let unrestrained_hit = hit(10, HurtDamageFromType::Skill);
    let unrestrained_plan = super::plan(
        &managers.buff,
        &managers.hp,
        &managers.entity,
        &unrestrained_hit,
        &spent,
    )
    .unwrap();
    assert!(
        unrestrained_plan
            .shares
            .iter()
            .all(|share| share.hurt.is_some_and(|hurt| !hurt.career_restraint))
    );

    let genesis_loss = HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30015, "OriginDamageCanCrit"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 3_000,
        config_effect: 30015,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: true,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 306601121,
            skill_id: 306601121,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Origincrit as i32,
            display_amount: None,
        }),
    };
    let genesis_plan = super::plan_loss(
        &managers.buff,
        &managers.hp,
        &managers.entity,
        &genesis_loss,
        &spent,
    )
    .unwrap();
    assert!(
        genesis_plan
            .shares
            .iter()
            .all(|share| share.hurt.is_some_and(|hurt| !hurt.career_restraint))
    );
}

#[test]
fn a_solo_holder_still_consumes_a_stack_without_emitting_shares() {
    use sonettobuf::effect_type_enum::EffectType;

    let mut managers = managers(&[11, 12, 13], 2);

    let first = managers
        .execute_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Skill)))
        .unwrap();
    assert_eq!(shares(&first), vec![]);
    assert_eq!(managers.hp.current(10), 10_000 - 2_102);
    assert_eq!(managers.buff.buff_id_amount(10, 31090121), 1);
    assert!(
        !first
            .events()
            .iter()
            .any(|event| matches!(event, BattleEvent::DamageShared { .. }))
    );
    let first_effects = crate::engine::packet::timeline::project_change_for_test(
        &crate::engine::runtime::change::BattleChange::Hp(Box::new(first)),
    )
    .unwrap();
    assert_eq!(
        first_effects
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![EffectType::Buffupdate as i32, EffectType::Damage as i32]
    );

    let second = managers
        .execute_hp(HpCommand::Damage(hit(10, HurtDamageFromType::Skill)))
        .unwrap();
    assert_eq!(shares(&second), vec![]);
    assert_eq!(managers.hp.current(10), 10_000 - 2_102 - 2_102);
    assert!(!managers.buff.has_buff_id(10, 31090121));
    assert_eq!(
        second.shared_hurt.as_ref().unwrap().consumed.change.removed[0]
            .buff
            .layer,
        Some(0)
    );
    let second_effects = crate::engine::packet::timeline::project_change_for_test(
        &crate::engine::runtime::change::BattleChange::Hp(Box::new(second)),
    )
    .unwrap();
    assert_eq!(
        second_effects
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![EffectType::Buffdel as i32, EffectType::Damage as i32]
    );
}

#[test]
fn non_attack_passive_genesis_loss_does_not_split_share_hurt() {
    use sonettobuf::effect_type_enum::EffectType;

    let mut managers = managers(&[13], 2);
    let passive_loss = HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60052, "OriginDamageFromInjuryBankBuff"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 3_629,
        config_effect: 60052,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 30800161,
            skill_id: 30800161,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Origindamage as i32,
            display_amount: None,
        }),
    };

    let unsplit = managers.execute_hp(HpCommand::Lose(passive_loss)).unwrap();
    assert!(unsplit.shared_hurt.is_none());
    assert_eq!(managers.hp.current(10), 10_000 - 3_629);
    assert_eq!(managers.hp.current(11), 10_000);
    assert_eq!(managers.hp.current(12), 10_000);
    assert_eq!(managers.buff.buff_id_amount(10, 31090121), 2);

    let attack_genesis = HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60040, "ClearInjuryBankBuffOriginDamage"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 3_000,
        config_effect: 60040,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 30800131,
            skill_id: 30800131,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Origindamage as i32,
            display_amount: None,
        }),
    };

    let split = managers
        .execute_hp(HpCommand::Lose(attack_genesis))
        .unwrap();
    assert_eq!(shares(&split), vec![(11, 1_000), (12, 1_000)]);
    assert_eq!(managers.buff.buff_id_amount(10, 31090121), 1);
}

#[test]
fn merged_dot_shares_preserve_hurt_merge_flag() {
    let mut managers = managers(&[], 2);
    let mut dot = hit(10, HurtDamageFromType::SkillEffect);
    dot.config_effect = 60083;
    dot.hurt.skill_id = 31420123;
    dot.hurt.effect_id = 31420123;
    dot.hurt.hurt_effect_type = sonettobuf::effect_type_enum::EffectType::Origindamage as i32;
    let merge_group = crate::engine::manager::hp::next_dot_merge_group();

    let changes = managers
        .execute_hp(HpCommand::MergedDotDamage {
            damage: dot,
            merge_group,
        })
        .unwrap();

    let holder_flag = changes.hp.unwrap().hurt_merge_flag;
    assert_ne!(holder_flag, 0);
    let shared = changes.shared_hurt.as_ref().unwrap();
    assert_eq!(shared.shares.len(), 3);
    for share in &shared.shares {
        let share_hp = share.hp.unwrap();
        assert_eq!(share_hp.hurt_merge_flag, holder_flag);
    }
}
