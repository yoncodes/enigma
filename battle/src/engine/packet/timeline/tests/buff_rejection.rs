use super::*;

#[test]
fn buff_rejection_reports_the_committed_behavior_opcode() {
    crate::test_support::init_config();
    let blocker_id = 30810321;
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50035, "AddBuffBasedOnEnemyBurnUseCount"),
    };
    let mut managers = BattleManagers::seeded(&Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(100),
                    buff_id: Some(blocker_id),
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
    let changes = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 30810108,
            amount: Some(15),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    assert_eq!(changes.origin, origin);

    let effects = EffectPacket::recorded_buff_changes(&changes);
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect_type, Some(EffectType::Buffreject as i32));
    assert_eq!(effects[0].effect_num, Some(blocker_id));
    assert_eq!(effects[0].config_effect, Some(origin.key.opcode));
}

#[test]
fn visible_immunity_blocker_emits_immunity_with_act_id_and_origin_config_effect() {
    crate::test_support::init_config();
    let blocker_id = 3120006;
    let seed = || {
        BattleManagers::seeded(&Fight {
            version: Some(7),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-2),
                    current_hp: Some(100),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(1286),
                        buff_id: Some(blocker_id),
                        from_uid: Some(-2),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        })
    };

    let behavior_origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60243, "AddBuffWithCondition"),
    };
    let mut managers = seed();
    let behavior_changes = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: behavior_origin,
            source_uid: 10,
            target_uid: -2,
            buff_id: 31340001,
            amount: Some(2),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    assert_eq!(
        behavior_changes.change.rejected.as_ref().map(|r| r.reason),
        Some(crate::engine::manager::buff::BuffRejection::Immunity {
            buff_id: blocker_id,
            act: DefinitionKey::new(502, "Immunity"),
        })
    );
    let behavior_effects = EffectPacket::recorded_buff_changes(&behavior_changes);
    assert_eq!(behavior_effects.len(), 1);
    assert_eq!(
        behavior_effects[0].effect_type,
        Some(EffectType::Immunity as i32)
    );
    assert_eq!(behavior_effects[0].buff_act_id, Some(502));
    assert_eq!(behavior_effects[0].effect_num, Some(blocker_id));
    assert_eq!(behavior_effects[0].config_effect, Some(60243));

    let buff_act_origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(748, "UseDamageSkillAddToTarget"),
    };
    let mut managers = seed();
    let buff_act_changes = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: buff_act_origin,
            source_uid: 10,
            target_uid: -2,
            buff_id: 4150001,
            amount: Some(6),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let buff_act_effects = EffectPacket::recorded_buff_changes(&buff_act_changes);
    assert_eq!(buff_act_effects.len(), 1);
    assert_eq!(
        buff_act_effects[0].effect_type,
        Some(EffectType::Immunity as i32)
    );
    assert_eq!(buff_act_effects[0].buff_act_id, Some(502));
    assert_eq!(buff_act_effects[0].effect_num, Some(blocker_id));
    assert_eq!(buff_act_effects[0].config_effect, Some(0));
}
