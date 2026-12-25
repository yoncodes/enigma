use super::*;

fn entry_halo_additions(fight: &Fight, target_uids: &[i64]) -> Vec<(i64, i64)> {
    let pool = TargetPool::from_fight(fight);
    let mut managers = BattleManagers::seeded(fight);
    publish_entity_entries(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        target_uids,
    )
    .unwrap()
    .outcomes
    .into_iter()
    .filter_map(|outcome| match outcome {
        RuleOutcome::Buff(changes) => Some(changes),
        _ => None,
    })
    .flat_map(|changes| changes.fanout)
    .flat_map(|fanout| fanout.added)
    .map(|added| (added.target_uid, added.buff.uid.unwrap()))
    .collect()
}

fn publish_entity_entries(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    target_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for &target_uid in target_uids {
        append(
            &mut result,
            drain::run_owner_event(
                managers,
                pool,
                catalog,
                determinism,
                context,
                BattleEvent::EntityEntered {
                    target_uid,
                    entry: EntityEntry::Summoned,
                },
                std::slice::from_ref(&target_uid),
            )?,
        );
    }
    Ok(result)
}

#[test]
fn entity_entry_fans_existing_halo_to_each_entrant() {
    init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let mut source = entity(10, 1);
    source.buffs.push(BuffInfo {
        buff_id: Some(31270412),
        uid: Some(1015),
        from_uid: Some(10),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: [-3, -4, -5].into_iter().map(|uid| entity(uid, 2)).collect(),
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = publish_entity_entries(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[-3, -4, -5],
    )
    .unwrap();

    assert_eq!(
        result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Buff(changes) => Some(changes.as_ref()),
                _ => None,
            })
            .flat_map(|changes| &changes.fanout)
            .map(|fanout| {
                let added = &fanout.added[0];
                (
                    fanout.rule,
                    fanout.emitter_uid,
                    fanout.carrier_buff_uid,
                    added.target_uid,
                    added.buff.buff_id.unwrap(),
                    added.buff.uid.unwrap(),
                )
            })
            .collect::<Vec<_>>(),
        vec![
            (
                DefinitionKey::new(771, "MasterHalo"),
                10,
                1015,
                -3,
                31270413,
                1016
            ),
            (
                DefinitionKey::new(771, "MasterHalo"),
                10,
                1015,
                -4,
                31270413,
                1017
            ),
            (
                DefinitionKey::new(771, "MasterHalo"),
                10,
                1015,
                -5,
                31270413,
                1018
            ),
        ]
    );
    assert_eq!(
        result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::BuffAdded(change) => Some(change.target_uid),
                _ => None,
            })
            .collect::<Vec<_>>(),
        vec![-3, -4, -5]
    );

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 3);
    assert!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .all(|effect| effect.fight_step.is_none()),
        "entry halo fanout should adopt the empty EventRule frame rather than nesting a second FIGHTSTEP wrapper"
    );
    assert_eq!(
        steps
            .iter()
            .map(|step| (
                step.from_id.unwrap(),
                step.act_effect[0].target_id.unwrap(),
                step.act_effect[0].effect_num.unwrap(),
            ))
            .collect::<Vec<_>>(),
        vec![(10, -3, 31270413), (10, -4, 31270413), (10, -5, 31270413)]
    );
}

#[test]
fn entity_entry_orders_halo_carriers_by_owner_uid() {
    init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let mut attacker = entity(10, 1);
    attacker.buffs.push(BuffInfo {
        buff_id: Some(31270412),
        uid: Some(1015),
        from_uid: Some(10),
        ..Default::default()
    });
    let mut defender = entity(-1, 2);
    defender.buffs.push(BuffInfo {
        buff_id: Some(109320111),
        uid: Some(1016),
        from_uid: Some(-1),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender, entity(-4, 2)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = publish_entity_entries(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[-4],
    )
    .unwrap();

    assert_eq!(
        result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Buff(changes) => Some(changes.as_ref()),
                _ => None,
            })
            .flat_map(|changes| &changes.fanout)
            .map(|fanout| (fanout.emitter_uid, fanout.added[0].buff.buff_id.unwrap()))
            .collect::<Vec<_>>(),
        [(-1, 109320111), (10, 31270413)]
    );
    assert_eq!(
        result
            .frames
            .iter()
            .filter(|frame| !frame.items.is_empty())
            .map(|frame| match frame.owner {
                FrameOwner::BuffRule { emitter_uid, .. } => emitter_uid,
                ref other => panic!("expected sibling BuffRule root frame, got {other:?}"),
            })
            .collect::<Vec<_>>(),
        vec![-1, 10]
    );
    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    assert_eq!(steps.len(), 2);
    assert!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .all(|effect| effect.fight_step.is_none()),
        "multiple entry halo fanouts should project as flat sibling steps"
    );
    assert_eq!(
        steps
            .iter()
            .map(|step| (
                step.from_id.unwrap(),
                step.act_effect[0].target_id.unwrap(),
                step.act_effect[0].effect_num.unwrap(),
            ))
            .collect::<Vec<_>>(),
        vec![(-1, -4, 109320111), (10, -4, 31270413)]
    );
}

#[test]
fn entity_entry_does_not_promote_a_derived_halo_to_a_carrier() {
    init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        current_hp: Some(100),
        ..Default::default()
    };
    let mut source = entity(10);
    source.buffs.push(BuffInfo {
        buff_id: Some(109320111),
        uid: Some(1015),
        from_uid: Some(10),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source, entity(11), entity(12)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    publish_entity_entries(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[11],
    )
    .unwrap();
    let result = publish_entity_entries(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[12],
    )
    .unwrap();

    let emitters = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Buff(changes) => Some(changes.as_ref()),
            _ => None,
        })
        .flat_map(|changes| &changes.fanout)
        .map(|fanout| fanout.emitter_uid)
        .collect::<Vec<_>>();
    assert_eq!(emitters, [10]);
}

#[test]
fn pre_v7_entry_halo_uses_the_emitter_uid_lane() {
    init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ..Default::default()
    };
    let mut source = entity(10, 1);
    source.buffs.push(BuffInfo {
        buff_id: Some(31270412),
        uid: Some(1015),
        from_uid: Some(10),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-3, 2)],
            ..Default::default()
        }),
        version: Some(6),
        ..Default::default()
    };

    assert_eq!(entry_halo_additions(&fight, &[-3]), vec![(-3, 1016)]);
}

#[test]
fn entry_halo_filters_inactive_expired_and_duplicate_plans() {
    init_config();
    let entity = |uid, team_type, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(current_hp),
        ..Default::default()
    };
    let carrier = |buff_id, duration| BuffInfo {
        buff_id: Some(buff_id),
        uid: Some(1015),
        from_uid: Some(10),
        duration: Some(duration),
        ..Default::default()
    };

    let mut active_source = entity(10, 1, 100);
    active_source.buffs.push(carrier(31270412, 0));
    let duplicate_targets = Fight {
        attacker: Some(FightTeam {
            entitys: vec![active_source.clone()],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-3, 2, 100)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    assert_eq!(
        entry_halo_additions(&duplicate_targets, &[-3, -3]),
        vec![(-3, 1016)]
    );

    let inactive_carrier = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(11, 1, 100)],
            sub_entitys: vec![active_source.clone()],
            ..Default::default()
        }),
        defender: duplicate_targets.defender.clone(),
        version: Some(7),
        ..Default::default()
    };
    assert!(entry_halo_additions(&inactive_carrier, &[-3]).is_empty());

    let mut dead_source = active_source.clone();
    dead_source.current_hp = Some(0);
    let dead_carrier = Fight {
        attacker: Some(FightTeam {
            entitys: vec![dead_source],
            ..Default::default()
        }),
        defender: duplicate_targets.defender.clone(),
        version: Some(7),
        ..Default::default()
    };
    assert!(entry_halo_additions(&dead_carrier, &[-3]).is_empty());

    let inactive_entrant = Fight {
        attacker: duplicate_targets.attacker.clone(),
        defender: Some(FightTeam {
            entitys: vec![entity(-4, 2, 100)],
            sub_entitys: vec![entity(-3, 2, 100)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    assert!(entry_halo_additions(&inactive_entrant, &[-3]).is_empty());

    let mut expired_source = entity(10, 1, 100);
    expired_source.buffs.push(carrier(30860151, 0));
    let expired_carrier = Fight {
        attacker: Some(FightTeam {
            entitys: vec![expired_source, entity(12, 1, 100)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    assert!(entry_halo_additions(&expired_carrier, &[12]).is_empty());
}

#[test]
fn entity_entry_orders_same_team_halo_carriers_by_roster_order() {
    init_config();
    let entity = |uid, team_type, pos| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        position: Some(pos),
        current_hp: Some(100),
        ..Default::default()
    };
    // Earlier-positioned attacker has a higher raw UID than the later-positioned attacker.
    let mut first_attacker = entity(263_620_440, 1, 2);
    first_attacker.buffs.push(BuffInfo {
        buff_id: Some(31270412),
        uid: Some(1015),
        from_uid: Some(263_620_440),
        ..Default::default()
    });
    let mut second_attacker = entity(261_557_688, 1, 4);
    second_attacker.buffs.push(BuffInfo {
        buff_id: Some(31390163),
        uid: Some(1016),
        from_uid: Some(261_557_688),
        ..Default::default()
    });
    let mut defender = entity(-1, 2, 1);
    defender.buffs.push(BuffInfo {
        buff_id: Some(109320111),
        uid: Some(1017),
        from_uid: Some(-1),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![first_attacker, second_attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender, entity(-4, 2, 2)],
            ..Default::default()
        }),
        version: Some(7),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);

    let result = publish_entity_entries(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[-4],
    )
    .unwrap();

    assert_eq!(
        result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::Buff(changes) => Some(changes.as_ref()),
                _ => None,
            })
            .flat_map(|changes| &changes.fanout)
            .map(|fanout| (fanout.emitter_uid, fanout.added[0].buff.buff_id.unwrap()))
            .collect::<Vec<_>>(),
        [
            (-1, 109320111),
            (263_620_440, 31270413),
            (261_557_688, 31390164),
        ]
    );
}
