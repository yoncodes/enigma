use super::*;

#[test]
fn before_crit_modifier_uses_the_same_planned_outcome_as_damage() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    technic: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    defense: Some(500),
                    mdefense: Some(500),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();

    for (is_crit, expected_damage) in [(true, 990), (false, 600)] {
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(40120521, 10, [is_crit]);
        let mut execution = SkillExecution::new(TargetContext::default());
        let immediate = emit_ops(
            SkillRequest {
                source_uid: 10,
                skill_id: 40120521,
            }
            .into(),
            &managers,
            &pool,
            catalog,
            &mut determinism,
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .unwrap();
        let damage = immediate.continuation.unwrap();

        let emission = emit_ops(
            damage,
            &managers,
            &pool,
            catalog,
            &mut determinism,
            &mut execution,
            &SkillOpTrigger::Active,
        )
        .unwrap();
        assert_eq!(execution.planned_crits, Some(vec![(-1, is_crit)]));
        assert_eq!(execution.context.action_crit_count, i32::from(is_crit));
        let damage = emission.ops.iter().find_map(|output| match &output.op {
            RuleOp::Command(BattleCommand::HpBatch(commands)) => {
                commands.iter().find_map(|command| match command {
                    crate::engine::manager::hp::HpCommand::Damage(damage) => Some(damage.amount),
                    _ => None,
                })
            }
            _ => None,
        });
        assert_eq!(damage, Some(expected_damage));
    }
}

#[test]
fn exact_attack_crit_row_gains_moxie_only_after_a_critical_hit() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    determinism.enqueue_hidden_crits(40120512, 10, [true]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 40120512,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 1);
}

#[test]
fn bloodlust_applies_leech_efficacy_modifiers_to_committed_damage() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_sp(
        10,
        &sonettobuf::HeroSpAttribute {
            absorb: Some(100),
            ..Default::default()
        },
    );
    managers.buff.add(&managers.hp, 10, 10, 90120022, 0);
    let target_before = managers.hp.current(-1);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 40120621,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let dealt = target_before - managers.hp.current(-1);
    assert!(dealt > 0);
    assert_eq!(
        managers.hp.current(10),
        100 + crate::engine::damage::scale_permille(
            crate::engine::damage::scale_permille(dealt, 300),
            700,
        )
    );
    assert!(result.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::Hp(execution)
            if execution.changes.hp.is_some_and(|hp| {
                hp.effect_type == sonettobuf::effect_type_enum::EffectType::Bloodlust as i32
            })
    )));
}

#[test]
fn attack_leech_rate_heals_from_each_hit() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let target_before = managers.hp.current(-1);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 101111,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    let dealt = target_before - managers.hp.current(-1);
    assert!(dealt > 0);
    assert_eq!(
        managers.hp.current(10),
        100 + crate::engine::damage::scale_permille(dealt, 300)
    );
    fn collect_bloodlust(
        frames: &[crate::engine::runtime::record::SemanticFrame],
        out: &mut Vec<i32>,
    ) {
        for frame in frames {
            for item in &frame.items {
                match item {
                    crate::engine::runtime::record::FrameItem::Change(change) => {
                        if let crate::engine::runtime::change::BattleChange::Hp(hp) =
                            change.as_ref()
                            && hp.target_uid == 10
                            && let Some(change) = hp.hp
                            && change.delta > 0
                        {
                            out.push(change.effect_type);
                        }
                    }
                    crate::engine::runtime::record::FrameItem::Child(child) => {
                        collect_bloodlust(std::slice::from_ref(child), out);
                    }
                    _ => {}
                }
            }
        }
    }
    let mut kinds = Vec::new();
    collect_bloodlust(&result.frames, &mut kinds);
    assert_eq!(
        kinds,
        [sonettobuf::effect_type_enum::EffectType::Bloodlust as i32]
    );
}

#[test]
fn multi_hit_leech_recomputes_cure_up_by_lost_hp_after_first_hit_heal() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(3_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(10_000),
                    ..Default::default()
                }),
                buffs: vec![
                    sonettobuf::BuffInfo {
                        uid: Some(1),
                        buff_id: Some(70022),
                        from_uid: Some(10),
                        count: Some(1),
                        ..Default::default()
                    },
                    sonettobuf::BuffInfo {
                        uid: Some(2),
                        buff_id: Some(31200124),
                        from_uid: Some(10),
                        duration: Some(4),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(50_000),
                    attr: Some(HeroAttribute {
                        hp: Some(50_000),
                        defense: Some(500),
                        mdefense: Some(500),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(-2),
                    team_type: Some(2),
                    position: Some(2),
                    current_hp: Some(50_000),
                    attr: Some(HeroAttribute {
                        hp: Some(50_000),
                        defense: Some(500),
                        mdefense: Some(500),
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
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31200114], [70022, 31200124]);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31200114,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    // Attacker starts at 3000/10000 (loses 20% = 600 -> 2400/10000, 76% missing HP -> +7 * 7.5% + 20% = +72.5% -> 1725 permille).
    // Hit 1 heals attacker to 10000/10000 (0% missing HP -> +20% -> 1200 permille).
    // Hit 2 must therefore leech at 200% * 120% = 240% instead of stale 200% * 172.5% = 345%.
    assert_eq!(managers.hp.current(10), managers.hp.max(10));
    fn collect_hits_and_leech(
        frames: &[crate::engine::runtime::record::SemanticFrame],
        hits: &mut Vec<i32>,
        leeches: &mut Vec<i32>,
    ) {
        for frame in frames {
            for item in &frame.items {
                match item {
                    crate::engine::runtime::record::FrameItem::Change(change) => {
                        if let crate::engine::runtime::change::BattleChange::Hp(hp) =
                            change.as_ref()
                            && let Some(delta) = hp.hp
                        {
                            if hp.target_uid < 0 && delta.delta < 0 {
                                hits.push(delta.delta.saturating_abs());
                            } else if hp.target_uid == 10
                                && delta.effect_type
                                    == sonettobuf::effect_type_enum::EffectType::Bloodlust as i32
                            {
                                leeches.push(delta.display_amount.unwrap_or(delta.delta));
                            }
                        }
                    }
                    crate::engine::runtime::record::FrameItem::Child(child) => {
                        collect_hits_and_leech(std::slice::from_ref(child), hits, leeches);
                    }
                    _ => {}
                }
            }
        }
    }
    let mut hits = Vec::new();
    let mut leeches = Vec::new();
    collect_hits_and_leech(&result.frames, &mut hits, &mut leeches);
    assert!(
        hits.len() >= 2 && leeches.len() >= 2,
        "hits={hits:?}, leeches={leeches:?}"
    );
    let hit1_expected = crate::engine::damage::scale_permille(
        crate::engine::damage::scale_permille(hits[0], 2_000),
        1_725,
    );
    let hit2_expected = crate::engine::damage::scale_permille(
        crate::engine::damage::scale_permille(hits[1], 2_000),
        1_200,
    );
    assert_eq!(leeches[0], hit1_expected);
    assert_eq!(leeches[1], hit2_expected);
    // AdditionalDamage hits (hits[2] and hits[3]) from 60206 also emit BLOODLUST at 200% * 120%.
    assert_eq!(hits.len(), 4, "hits={hits:?}");
    assert_eq!(leeches.len(), 4, "leeches={leeches:?}");
    let add1_expected = crate::engine::damage::scale_permille(
        crate::engine::damage::scale_permille(hits[2], 2_000),
        1_200,
    );
    let add2_expected = crate::engine::damage::scale_permille(
        crate::engine::damage::scale_permille(hits[3], 2_000),
        1_200,
    );
    assert_eq!(leeches[2], add1_expected);
    assert_eq!(leeches[3], add2_expected);
}

#[test]
fn attr_take_act_one_buff_expires_once_from_owner_on_attack_only() {
    use crate::engine::manager::buff::{BuffCommand, BuffGrant};
    use crate::engine::runtime::record::{FrameItem, FrameOwner, SemanticFrame};

    crate::test_support::init_config();
    let entity = |uid, team_type, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team_type),
        career: Some(1),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 3120)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1001)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31200231, 31200114], []);

    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 70022,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    assert!(
        managers
            .buff
            .active_for(10)
            .any(|buff| buff.buff_id == Some(70022))
    );

    // Non-attack skill does not expire 70022.
    let mut non_attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31200231,
    }
    .into();
    non_attack.mode = SkillExecutionMode::Active;
    non_attack.target = SkillTarget::Explicit(10);
    crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(non_attack)],
    )
    .unwrap();
    assert!(
        managers
            .buff
            .active_for(10)
            .any(|buff| buff.buff_id == Some(70022)),
        "non-attack skill must not expire takeAct=1 Attr buff 70022"
    );

    // Owner attack expires 70022 exactly once in a BuffAct frame sourced from the owner.
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31200114,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);
    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(attack)],
    )
    .unwrap();
    assert!(
        !managers
            .buff
            .active_for(10)
            .any(|buff| buff.buff_id == Some(70022)),
        "owner attack must expire takeAct=1 Attr buff 70022"
    );

    fn collect_70022_removals(frames: &[SemanticFrame], owners: &mut Vec<(i64, i64)>) {
        for frame in frames {
            if let FrameOwner::BuffAct {
                source_uid,
                owner_uid,
                buff_id: 70022,
                ..
            } = frame.owner
            {
                let has_removal = frame.items.iter().any(|item| {
                    matches!(
                        item,
                        FrameItem::Change(change)
                            if matches!(
                                change.as_ref(),
                                crate::engine::runtime::change::BattleChange::Buff(buff)
                                    if buff
                                        .change
                                        .removed
                                        .iter()
                                        .any(|r| r.buff.buff_id == Some(70022))
                            )
                    )
                });
                if has_removal {
                    owners.push((source_uid, owner_uid));
                }
            }
            for item in &frame.items {
                if let FrameItem::Child(child) = item {
                    collect_70022_removals(std::slice::from_ref(child), owners);
                }
            }
        }
    }
    let mut removals = Vec::new();
    collect_70022_removals(&result.frames, &mut removals);
    assert_eq!(removals, vec![(10, 10)]);
}

#[test]
fn mei_lei_er_extra_round_attack_forces_afflatus_advantage() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        model_id: (uid == 10).then_some(3146),
        team_type: Some(team_type),
        career: Some(1),
        current_hp: Some(100_000),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 31460183,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    let result = crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(result.outcomes.iter().any(|outcome| {
        match outcome {
            crate::engine::runtime::executor::RuleOutcome::Hp(execution) => execution
                .changes
                .damage
                .is_some_and(|damage| damage.hurt.career_restraint),
            crate::engine::runtime::executor::RuleOutcome::HpBatch(batch) => {
                batch.iter().any(|execution| {
                    execution
                        .changes
                        .damage
                        .is_some_and(|damage| damage.hurt.career_restraint)
                })
            }
            _ => false,
        }
    }));
}

#[test]
fn dodged_attack_does_not_apply_effects_to_the_target_hit() {
    crate::test_support::init_config();
    let attacker =
        crate::engine::fight::defender::Defender::test_monster(100109, 10, 1, 1).unwrap();
    let mut defender =
        crate::engine::fight::defender::Defender::test_monster(100108, -1, 1, 2).unwrap();
    defender.buffs.push(BuffInfo {
        uid: Some(1002),
        buff_id: Some(22181),
        duration: Some(2),
        from_uid: Some(-1),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let hp_before = managers.hp.current(-1);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30230112,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert_eq!(managers.hp.current(-1), hp_before);
    assert!(!managers.buff.has_buff_id(-1, 4051));
}

#[test]
fn authored_guaranteed_crit_marks_only_the_actual_damage_targets() {
    use crate::engine::{event::payload::BattleEvent, runtime::executor::RuleOutcome};

    crate::test_support::init_config();
    let skill_id = 72540313;
    let mut attacker =
        crate::engine::fight::defender::Defender::test_monster(100109, 10, 1, 1).unwrap();
    attacker.ex_skill = Some(skill_id);
    let enemy = |uid, position| {
        crate::engine::fight::defender::Defender::test_monster(100108, uid, position, 2).unwrap()
    };
    let mut dodging = enemy(-2, 2);
    dodging.buffs.push(BuffInfo {
        uid: Some(1002),
        buff_id: Some(90201),
        duration: Some(2),
        count: Some(1),
        from_uid: Some(-2),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![enemy(-1, 1), dodging, enemy(-3, 3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    for passion_drain in [false, true] {
        let mut fight = fight.clone();
        if passion_drain {
            fight.defender.as_mut().unwrap().entitys[1]
                .buffs
                .push(BuffInfo {
                    uid: Some(1003),
                    buff_id: Some(30620111),
                    from_uid: Some(10),
                    layer: Some(2),
                    ..Default::default()
                });
        }
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let hp_before = managers.hp.current(-2);
        let result = crate::engine::runtime::drain::run(
            &mut managers,
            &pool,
            crate::engine::skill::effect::catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(
                SkillRequest {
                    source_uid: 10,
                    skill_id,
                }
                .into(),
            )],
        )
        .unwrap();

        let markers = result
            .outcomes
            .iter()
            .enumerate()
            .filter_map(|(index, outcome)| match outcome {
                RuleOutcome::EffectMarker(marker)
                    if marker.effect_type
                        == sonettobuf::effect_type_enum::EffectType::Mustcrit as i32 =>
                {
                    Some((index, marker.target_uid, marker.reserve_id))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let hits = result
            .outcomes
            .iter()
            .position(|outcome| matches!(outcome, RuleOutcome::HpBatch(_)))
            .unwrap();
        let hit_kinds = match &result.outcomes[hits] {
            RuleOutcome::HpBatch(batch) => batch
                .iter()
                .filter_map(|change| {
                    change
                        .changes
                        .damage
                        .as_ref()
                        .map(|damage| (change.changes.target_uid, damage.effect_kind))
                })
                .collect::<Vec<_>>(),
            _ => unreachable!(),
        };
        assert_eq!(
            hit_kinds,
            [
                (-1, crate::engine::manager::hp::DamageEffectKind::Critical),
                (-2, crate::engine::manager::hp::DamageEffectKind::Avoided),
                (-3, crate::engine::manager::hp::DamageEffectKind::Critical),
            ]
        );
        assert!(
            matches!(markers.as_slice(), [(first, 10, Some(-1)), (last, 10, Some(-3))] if first < last && *last < hits)
        );
        assert_eq!(managers.hp.current(-2), hp_before);
        let avoided = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::AttackAvoided {
                    source_uid,
                    target_uid,
                } => Some((*source_uid, *target_uid)),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(avoided, [(10, -2)]);
        assert_eq!(managers.ex_point.get(10), i32::from(passion_drain));
        assert_eq!(
            managers
                .buff
                .snapshot(-2, 1003)
                .and_then(|carrier| carrier.layer),
            passion_drain.then_some(1),
        );
    }
}

#[test]
fn counted_dodge_is_removed_after_the_triggering_attack() {
    crate::test_support::init_config();
    let attacker =
        crate::engine::fight::defender::Defender::test_monster(100109, 10, 1, 1).unwrap();
    let mut defender =
        crate::engine::fight::defender::Defender::test_monster(100108, -1, 1, 2).unwrap();
    defender.buffs.push(BuffInfo {
        uid: Some(1002),
        buff_id: Some(90201),
        duration: Some(2),
        count: Some(1),
        from_uid: Some(-1),
        ..Default::default()
    });
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![attacker],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30230112,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    crate::engine::runtime::drain::run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(invocation)],
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(-1, 90201));
}

#[test]
fn an_action_not_played_from_a_card_pays_the_extra_action_eureka_cost() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(crate::engine::manager::eureka::EUREKA_RESOURCE_ID),
                    num: Some(2),
                    max: Some(5),
                }],
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31050145),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let execution = SkillExecution::new(TargetContext::default());
    let pays_eureka = |card_index| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.mode = crate::engine::skill::action::SkillExecutionMode::Active;
        invocation.card_index = card_index;
        plan::LinkedDamagePlan::activations(&invocation, &managers, &execution)
            .iter()
            .any(|activation| {
                matches!(
                    activation.buff_act_ops.as_slice(),
                    [RuleOp::Command(BattleCommand::Eureka(_))]
                )
            })
    };

    // Paper Parade: "When an ally performs an extra action: Consume 2 of Flutterpage's Eureka".
    assert!(pays_eureka(0));
    assert!(!pays_eureka(1));
}

#[test]
fn an_action_not_played_from_a_card_is_forced_critical_by_the_gust_force_field() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31050146),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [312451011], []);
    let planned_crits = |card_index| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 312451011,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.card_index = card_index;
        let mut execution = SkillExecution::new(TargetContext::default());
        execution.configured_targets = Some(vec![-1]);
        plan::plan_crits(
            &invocation,
            &managers,
            &pool,
            &catalog,
            312451011,
            &mut RoundDeterminism::default(),
            &mut execution,
        );
        execution.planned_crits
    };

    // "When an ally performs an extra action: ... this action must crit."
    assert_eq!(planned_crits(0), Some(vec![(-1, true)]));
    assert_eq!(planned_crits(1), Some(vec![(-1, false)]));
}

#[test]
fn an_assassination_adds_the_holders_force_field_damage_only_on_marked_targets() {
    crate::test_support::init_config();
    let additional_damage = |marked: bool, rate_bonus, additional_crit| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(312451456),
                        from_uid: Some(11),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(100_000),
                    attr: Some(HeroAttribute {
                        hp: Some(100_000),
                        ..Default::default()
                    }),
                    buffs: marked
                        .then(|| BuffInfo {
                            uid: Some(30),
                            buff_id: Some(31240121),
                            from_uid: Some(11),
                            layer: Some(1),
                            ..Default::default()
                        })
                        .into_iter()
                        .collect(),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert_damage_rate(100, 6_000);
        catalog.insert_logic_target(100, 1);
        let invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        let mut execution = SkillExecution::new(TargetContext::default());
        execution.configured_targets = Some(vec![-1]);
        if rate_bonus > 0 {
            execution
                .modifiers
                .rates
                .push(crate::engine::skill::action::SkillRateModifier::fixed(
                    -1, 10001, rate_bonus, true,
                ));
        }
        for activation in plan::LinkedDamagePlan::activations(&invocation, &managers, &execution) {
            execution.activate_additional_damage(activation.additional);
        }
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(100, 10, [false]);
        determinism.enqueue_additional_crits(100, 10, -1, [additional_crit]);
        let ops = plan::damage_ops(
            &invocation,
            &managers,
            &pool,
            &catalog,
            100,
            &mut determinism,
            &mut execution,
        )
        .unwrap();
        (
            ops.damage,
            ops.additional_damage
                .into_iter()
                .flat_map(|batch| batch.hits)
                .filter_map(|hit| hit.resolve(&pool, &managers))
                .flat_map(|hit| hit.commands)
                .collect::<Vec<_>>(),
        )
    };

    // Way of Ares: "When an allied [Assassination] is triggered, deal an additional 125% DMG of
    // the attacker's type."
    let hits = |rate_bonus, additional_crit| {
        let (main, linked) = additional_damage(true, rate_bonus, additional_crit);
        let [HpCommand::Damage(main)] = main.as_slice() else {
            panic!("expected one main damage command");
        };
        let [HpCommand::Damage(linked)] = linked.as_slice() else {
            panic!("expected one linked damage command");
        };
        assert_eq!(linked.source_uid, 10);
        assert_eq!(linked.hurt.is_crit, additional_crit);
        (main.amount, linked.amount)
    };

    let (main, linked) = hits(0, false);
    assert_eq!(linked, main * 1_250 / 6_000);
    assert_eq!(hits(1_000, false), (main * 7 / 6, linked));

    let (main, critical_linked) = hits(0, true);
    assert!(critical_linked > linked);
    assert_eq!(hits(1_000, true), (main * 7 / 6, critical_linked));
    assert!(additional_damage(false, 1_000, false).1.is_empty());
}

#[test]
fn passive_must_crit_60069_forces_critical_and_emits_marker() {
    use crate::engine::runtime::executor::RuleOutcome;

    crate::test_support::init_config();
    let run_with_bullet = |with_bullet: bool| {
        let mut attacker =
            crate::engine::fight::defender::Defender::test_monster(100109, 10, 1, 1).unwrap();
        attacker.passive_skill = vec![22301941];
        attacker.attr.as_mut().unwrap().technic = Some(0);
        if with_bullet {
            attacker.buffs.push(BuffInfo {
                uid: Some(1001),
                buff_id: Some(91130032),
                from_uid: Some(10),
                count: Some(1),
                ..Default::default()
            });
        }
        let mut defender =
            crate::engine::fight::defender::Defender::test_monster(100108, -1, 1, 2).unwrap();
        defender.attr.as_mut().unwrap().hp = Some(50_000);
        defender.current_hp = Some(50_000);
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![attacker],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![defender],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(22301911, 10, [false]);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 22301911,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        let result = crate::engine::runtime::drain::run(
            &mut managers,
            &pool,
            crate::engine::skill::effect::catalog::global(),
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();

        let markers = result
            .outcomes
            .iter()
            .enumerate()
            .filter_map(|(index, outcome)| match outcome {
                RuleOutcome::EffectMarker(marker)
                    if marker.effect_type
                        == sonettobuf::effect_type_enum::EffectType::Mustcrit as i32 =>
                {
                    Some((index, marker.target_uid, marker.reserve_id))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let hits_index = result
            .outcomes
            .iter()
            .position(|outcome| matches!(outcome, RuleOutcome::HpBatch(_)))
            .unwrap();
        let hit_kind = match &result.outcomes[hits_index] {
            RuleOutcome::HpBatch(batch) => batch
                .iter()
                .find_map(|change| change.changes.damage.as_ref().map(|d| d.effect_kind))
                .unwrap(),
            _ => unreachable!(),
        };
        (markers, hits_index, hit_kind)
    };

    let (markers, hits_index, hit_kind) = run_with_bullet(true);
    assert_eq!(
        hit_kind,
        crate::engine::manager::hp::DamageEffectKind::Critical
    );
    assert!(matches!(
        markers.as_slice(),
        [(index, 10, Some(-1))] if *index < hits_index
    ));

    let (markers_without, _, hit_kind_without) = run_with_bullet(false);
    assert_eq!(
        hit_kind_without,
        crate::engine::manager::hp::DamageEffectKind::Normal
    );
    assert!(markers_without.is_empty());
}

#[test]
fn target_conditional_must_crit_60069_marks_only_qualifying_hit() {
    use crate::engine::runtime::executor::RuleOutcome;

    crate::test_support::init_config();
    // Incoming-target 60069 MustCrit on -1 only (57204 NoBuffId is an incoming_attack_modifier).
    // Mass attack 109400101 hits both -1 and -2; only -1 has the passive.
    let mut catalog = crate::engine::skill::effect::catalog::global().clone();
    let incoming_must_crit = 99_960_069;
    let condition =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "57204#999999");
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(60069, "MustCrit"), Vec::new(), Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = condition;
    slot.condition_target = TargetRequest::self_only();
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );
    catalog.insert(ParsedSkillEffect {
        skill_id: incoming_must_crit,
        slots: vec![slot],
    });

    for other_target_natural_crit in [false, true] {
        let mut attacker =
            crate::engine::fight::defender::Defender::test_monster(100109, 10, 1, 1).unwrap();
        attacker.attr.as_mut().unwrap().technic = Some(0);

        let mut qualifying_enemy =
            crate::engine::fight::defender::Defender::test_monster(100108, -1, 1, 2).unwrap();
        qualifying_enemy.attr.as_mut().unwrap().hp = Some(50_000);
        qualifying_enemy.current_hp = Some(50_000);
        qualifying_enemy.passive_skill = vec![incoming_must_crit];

        let mut other_enemy =
            crate::engine::fight::defender::Defender::test_monster(100108, -2, 2, 2).unwrap();
        other_enemy.attr.as_mut().unwrap().hp = Some(50_000);
        other_enemy.current_hp = Some(50_000);

        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![attacker],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![qualifying_enemy, other_enemy],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(109400101, 10, [false, other_target_natural_crit]);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 109400101,
        }
        .into();
        invocation.target = SkillTarget::Explicit(-1);
        let result = crate::engine::runtime::drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Skill(invocation)],
        )
        .unwrap();

        let markers = result
            .outcomes
            .iter()
            .filter_map(|outcome| match outcome {
                RuleOutcome::EffectMarker(marker)
                    if marker.effect_type
                        == sonettobuf::effect_type_enum::EffectType::Mustcrit as i32 =>
                {
                    Some((marker.target_uid, marker.reserve_id))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let hits = result
            .outcomes
            .iter()
            .find_map(|outcome| match outcome {
                RuleOutcome::HpBatch(batch) => Some(
                    batch
                        .iter()
                        .filter_map(|change| {
                            change
                                .changes
                                .damage
                                .as_ref()
                                .map(|d| (change.changes.target_uid, d.effect_kind))
                        })
                        .collect::<Vec<_>>(),
                ),
                _ => None,
            })
            .unwrap();
        let expected_other = if other_target_natural_crit {
            crate::engine::manager::hp::DamageEffectKind::Critical
        } else {
            crate::engine::manager::hp::DamageEffectKind::Normal
        };
        assert_eq!(
            hits,
            vec![
                (-1, crate::engine::manager::hp::DamageEffectKind::Critical),
                (-2, expected_other),
            ]
        );
        assert_eq!(markers, vec![(10, Some(-1))]);
    }
}
