use super::*;
use crate::engine::manager::injury::{InjuryCommand, InjuryRecord};

#[test]
fn truth_revealed_claims_injuries_before_start_observers() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        position: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut source = entity(10);
    source.model_id = Some(3088);
    source.passive_skill = vec![308801621, 308802011, 100];
    source.buffs.push(BuffInfo {
        uid: Some(20),
        buff_id: Some(308801311),
        from_uid: Some(10),
        duration: Some(3),
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(760, "ControlTeamInjuryCountRound"),
    };
    for _ in 0..4 {
        managers
            .injury
            .execute(InjuryCommand::RecordAction(InjuryRecord {
                origin,
                source_uid: 10,
                team_type: 1,
                injured_targets: vec![10],
                counter_owner_uid: 10,
            }));
    }

    let game = config::configs::get();
    let mut catalog = SkillEffectCatalog::from_roots(game, [308801711, 308801621, 308802011], []);
    let mut opening_cost = SkillEffectSlot::new(
        ParsedBehavior::new(30006, "LostLife", vec![0, 100, 100]),
        TargetRequest {
            code: 103,
            raw: Vec::new(),
        },
    );
    opening_cost.conditions = crate::engine::skill::condition::parse_conditions(game, "34203#1");
    opening_cost.compiled_route =
        ConditionRoute::compile(&opening_cost.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![opening_cost],
    });

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 308801711,
            }
            .into()
        })],
    )
    .unwrap();
    assert_eq!(managers.hp.current(10), 8100);
    let counter_steps = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Injury(change) => Some((change.before, change.after)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(counter_steps, [(4, 0), (0, 1), (1, 2)]);
}

fn injury_tracker_fight(buff_id: i32, passive_skill: Vec<i32>) -> Fight {
    let source = FightEntityInfo {
        passive_skill,
        uid: Some(10),
        position: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        buffs: vec![BuffInfo {
            uid: Some(20),
            buff_id: Some(buff_id),
            from_uid: Some(10),
            ..Default::default()
        }],
        ..Default::default()
    };
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![source],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn teammate_injury_tracker_counts_each_committed_loss() {
    crate::test_support::init_config();
    let fight = injury_tracker_fight(433011, Vec::new());
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: (0..3)
            .map(|_| {
                SkillEffectSlot::new(
                    ParsedBehavior::new(30006, "LostLife", vec![0, 100, 100]),
                    TargetRequest {
                        code: crate::engine::skill::target::request::SOURCE_TARGET_CODE,
                        raw: Vec::new(),
                    },
                )
            })
            .collect(),
    });

    let cast = RuleOp::Skill(SkillInvocation {
        mode: SkillExecutionMode::Active,
        target: SkillTarget::Explicit(10),
        ..SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into()
    });
    run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [cast.clone(), cast],
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 4_900);
    assert_eq!(
        managers.buff.buff_act_value(
            10,
            crate::engine::skill::buff_act::registry::BuffActKind::TeammateInjuryCount,
        ),
        6,
    );
}

#[test]
fn teammate_injury_tracker_reads_losses_from_after_hit_reactions() {
    crate::test_support::init_config();
    let fight = injury_tracker_fight(433011, vec![101]);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: Vec::new(),
    });
    let mut cost = SkillEffectSlot::new(
        ParsedBehavior::new(30006, "LostLife", vec![0, 100, 100]),
        TargetRequest {
            code: crate::engine::skill::target::request::SOURCE_TARGET_CODE,
            raw: Vec::new(),
        },
    );
    cost.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "210");
    cost.compiled_route = ConditionRoute::compile(&cost.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: 101,
        slots: vec![cost],
    });

    run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(SkillInvocation {
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(10),
            ..SkillRequest {
                source_uid: 10,
                skill_id: 100,
            }
            .into()
        })],
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 9_000);
    assert_eq!(
        managers.buff.buff_act_value(
            10,
            crate::engine::skill::buff_act::registry::BuffActKind::TeammateInjuryCount,
        ),
        1,
    );
}

#[test]
fn feral_instinct_keeps_injuries_across_rounds_and_restarts_on_a_new_grant() {
    use crate::engine::manager::hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData};

    crate::test_support::init_config();
    let buff_id = 308801311;
    let fight = injury_tracker_fight(buff_id, Vec::new());
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(760, "ControlTeamInjuryCountRound"),
    };
    managers
        .injury
        .execute(InjuryCommand::RecordAction(InjuryRecord {
            origin,
            source_uid: 10,
            team_type: 1,
            injured_targets: vec![10],
            counter_owner_uid: 10,
        }));
    managers.begin_action_round();

    let loss = RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(30006, "LostLife"),
        },
        source_uid: 10,
        target_uid: 10,
        amount: 100,
        config_effect: 30006,
        hurt: Some(HurtInfoData {
            from_uid: 10,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 30880111,
            skill_id: 30880111,
            damage_from: HurtDamageFromType::SkillEffect,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        }),
    })));
    let grant = RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: 10,
        target_uid: 10,
        buff_id,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    })));
    let result = run(
        &mut managers,
        &pool,
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [loss.clone(), grant, loss],
    )
    .unwrap();

    let transitions = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Injury(change) => Some((change.before, change.after)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(transitions, [(1, 2), (2, 0), (0, 1)]);
}
