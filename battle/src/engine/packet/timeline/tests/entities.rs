use super::*;

#[test]
fn summon_projection_uses_the_committed_operation() {
    let mut summons = SummonManager::default();
    let changes = summons
        .execute_command(SummonCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(40009, "AddSummoned"),
            },
            owner_uid: 10,
            summoned_id: 60008,
            operation: SummonOperation::Add {
                target_uid: -1,
                count: 1,
                level: 2,
            },
        })
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Summon(changes)).unwrap();

    let summoned = effects[0].summoned.as_ref().unwrap();
    assert_eq!(effects[0].target_id, Some(-1));
    assert_eq!(summoned.summoned_id, Some(60008));
    assert_eq!(summoned.level, Some(2));
    assert_eq!(summoned.from_uid, Some(10));
    assert_eq!(summoned.uid, Some(2));

    let removed = summons
        .execute_command(SummonCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(40012, "RemoveSummoned"),
            },
            owner_uid: 10,
            summoned_id: 60008,
            operation: SummonOperation::Remove { level: 2, count: 1 },
        })
        .unwrap();
    let delete_effects = project_change_for_test(&BattleChange::Summon(removed)).unwrap();
    assert_eq!(delete_effects.len(), 1);
    assert_eq!(
        delete_effects[0].effect_type,
        Some(EffectType::Summoneddelete as i32)
    );
    assert_eq!(delete_effects[0].reserve_id, Some(2));
    assert_eq!(delete_effects[0].effect_num, Some(0));
    assert_eq!(delete_effects[0].config_effect, Some(0));
}

#[test]
fn special_entity_projection_keeps_source_target_and_spawned_identity_distinct() {
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60056, "SummonSp2"),
    };
    let changes = EntityChanges {
        origin,
        source_uid: -2,
        target_uid: -2,
        entity: FightEntityInfo {
            uid: Some(-8),
            model_id: Some(151416),
            position: Some(5),
            ..Default::default()
        },
        replaced_uid: None,
        operation: EntityOperation::SummonSpecial { model_id: 151416 },
    };

    let effects = project_change_for_test(&BattleChange::Entity(Box::new(changes))).unwrap();

    assert_eq!(effects[0].target_id, Some(-2));
    assert_eq!(effects[0].effect_type, Some(EffectType::Summon as i32));
    assert_eq!(effects[0].effect_num, Some(151416));
    assert_eq!(effects[0].config_effect, Some(60056));
    assert_eq!(effects[0].entity.as_ref().unwrap().uid, Some(-8));
}

#[test]
fn transformed_entity_projects_the_committed_replacement() {
    let changes = EntityChanges {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(40006, "MonsterChange"),
        },
        source_uid: -7,
        target_uid: -7,
        entity: FightEntityInfo {
            uid: Some(-7),
            model_id: Some(251407),
            position: Some(1),
            toughness_point: Some(6),
            toughness_value: Some(1125),
            is_broken: Some(false),
            ..Default::default()
        },
        replaced_uid: None,
        operation: EntityOperation::Transform {
            model_id: 251407,
            parameters: [1000, 1],
        },
    };

    let effects = project_change_for_test(&BattleChange::Entity(Box::new(changes))).unwrap();

    assert_eq!(effects[0].target_id, Some(-7));
    assert_eq!(
        effects[0].effect_type,
        Some(EffectType::Monsterchange as i32)
    );
    assert_eq!(effects[0].effect_num, Some(251407));
    assert_eq!(effects[0].config_effect, Some(40006));
    let projected = effects[0].entity.as_ref().unwrap();
    assert_eq!(projected.toughness_point, None);
    assert_eq!(projected.toughness_value, None);
    assert_eq!(projected.is_broken, None);
}

#[test]
fn transformed_entity_prepends_status_update_under_v4_wire_schema() {
    use crate::engine::{
        fight::versions::{FightVersion, FightWireSchema, WireProfile},
        runtime::record::FrameTrigger,
    };

    let changes = EntityChanges {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(40008, "MonsterChangeClearSelfCard"),
        },
        source_uid: -6,
        target_uid: -6,
        entity: FightEntityInfo {
            uid: Some(-6),
            model_id: Some(900043103),
            position: Some(2),
            ..Default::default()
        },
        replaced_uid: None,
        operation: EntityOperation::Transform {
            model_id: 900043103,
            parameters: [0, 0],
        },
    };
    let frame = SemanticFrame {
        owner: FrameOwner::Command,
        trigger: FrameTrigger::Active,
        items: vec![FrameItem::Change(Box::new(BattleChange::Entity(Box::new(
            changes,
        ))))],
    };

    let v4_steps = project(
        std::slice::from_ref(&frame),
        WireProfile {
            version: FightVersion::V7,
            schema: FightWireSchema::V4_0,
            ..WireProfile::default()
        },
    )
    .unwrap();
    let v4_effects = &v4_steps[0].act_effect;
    assert_eq!(v4_effects.len(), 2);
    assert_eq!(v4_effects[0].target_id, Some(-6));
    assert_eq!(
        v4_effects[0].effect_type,
        Some(EffectType::Entitystatusupdate as i32)
    );
    assert_eq!(v4_effects[0].effect_num, Some(0));
    assert_eq!(
        v4_effects[1].effect_type,
        Some(EffectType::Monsterchange as i32)
    );
    assert_eq!(v4_effects[1].effect_num, Some(900043103));

    let v3_9_steps = project(
        std::slice::from_ref(&frame),
        WireProfile {
            version: FightVersion::V7,
            schema: FightWireSchema::V3_9,
            ..WireProfile::default()
        },
    )
    .unwrap();
    assert_eq!(v3_9_steps[0].act_effect.len(), 1);
    assert_eq!(
        v3_9_steps[0].act_effect[0].effect_type,
        Some(EffectType::Monsterchange as i32)
    );
}

#[test]
fn career_change_projects_committed_entity_state() {
    let changes = EntityChanges {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(50013, "ChangeCareer"),
        },
        source_uid: -1,
        target_uid: -1,
        entity: FightEntityInfo {
            uid: Some(-1),
            career: Some(3),
            ..Default::default()
        },
        replaced_uid: None,
        operation: EntityOperation::ChangeCareer { career: 3 },
    };

    let effects = project_change_for_test(&BattleChange::Entity(Box::new(changes))).unwrap();

    assert_eq!(effects[0].target_id, Some(-1));
    assert_eq!(
        effects[0].effect_type,
        Some(EffectType::Changecareer as i32)
    );
    assert_eq!(effects[0].effect_num, Some(3));
    assert_eq!(effects[0].config_effect, Some(50013));
}

#[test]
fn cycle_substitution_projects_roster_changes_from_committed_state() {
    let reserve = FightEntityInfo {
        uid: Some(-7),
        team_type: Some(2),
        position: Some(-2),
        current_hp: Some(100),
        ..Default::default()
    };
    let queued = crate::engine::fight::reserve::ReserveQueued {
        team_type: 2,
        entity: reserve.clone(),
    };
    let promotion = crate::engine::fight::reserve::Promotion {
        defeated_uid: -2,
        entering_uid: -5,
        position: 1,
        team_type: 2,
        entering: FightEntityInfo {
            uid: Some(-5),
            team_type: Some(2),
            position: Some(1),
            current_hp: Some(100),
            ..Default::default()
        },
        queued_reserve: None,
    };

    let promoted =
        project_change_for_test(&BattleChange::EntityPromotion(Box::new(promotion))).unwrap();
    let arrival = project_change_for_test(&BattleChange::ReserveQueued(Box::new(queued))).unwrap();
    let cleanup = project_change_for_test(&BattleChange::ReserveRetired(
        crate::engine::fight::reserve::ReserveRetired {
            uid: -2,
            team_type: 2,
        },
    ))
    .unwrap();

    assert_eq!(promoted.len(), 1);
    assert_eq!(promoted[0].effect_type, Some(EffectType::Changehero as i32));
    assert_eq!(
        arrival[0].effect_type,
        Some(EffectType::Callmonstertosub as i32)
    );
    assert_eq!(arrival[0].entity, Some(reserve));
    assert_eq!(
        cleanup[0].effect_type,
        Some(EffectType::Removemonstersub as i32)
    );
    assert_eq!(cleanup[0].target_id, Some(-2));
}

#[test]
fn upgrade_offer_projects_without_loading_the_selected_entity() {
    let mut upgrades = UpgradeManager::default();
    let change = upgrades
        .execute_command(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            UpgradeCommand {
                owner_uid: 10,
                operation: UpgradeOperation::Offer {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60037, "NotifyUpgradeHero"),
                    },
                    upgrade_id: 308665,
                },
            },
        )
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Upgrade(change)).unwrap();

    assert_eq!(effects[0].target_id, Some(10));
    assert_eq!(effects[0].effect_num, Some(308665));
    assert_eq!(effects[0].config_effect, Some(60037));
}
