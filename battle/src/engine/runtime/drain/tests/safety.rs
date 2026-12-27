use super::*;

mod queue_and_depth;
mod terminal_and_death;

fn queued(op: RuleOp) -> QueuedOp {
    QueuedOp {
        op,
        trigger: SkillOpTrigger::Active,
        skill_execution: None,
        frame_path: None,
        parent_path: None,
        frame_group: None,
        independent_parent_group: None,
        frame_owner: None,
        subscriber: None,
        caster_frame: None,
    }
}

fn entity(uid: i64, model_id: i32, hp: i32, passive_skill: Vec<i32>) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        current_hp: Some(hp),
        ex_point: Some(0),
        passive_skill,
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn dead_slot(behavior: ParsedBehavior) -> SkillEffectSlot {
    let mut slot = SkillEffectSlot::new(behavior, TargetRequest::self_only());
    slot.conditions = vec![ParsedCondition {
        opcode: 812,
        type_name: "Dead".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(812, "Dead", &[]).unwrap(),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    slot
}

fn death_reaction_result(heal: bool) -> (BattleManagers, DrainResult) {
    crate::test_support::init_config();
    let mut target = entity(-1, 30111005, 1, vec![300]);
    target.ex_point_max = Some(5);
    let fight = Fight {
        battle_id: Some(301110),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1, 100, Vec::new())],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut slots = vec![dead_slot(ParsedBehavior::from_spec(
        BehaviorSpec::new(20002, "AddExPoint"),
        vec![1],
        Vec::new(),
    ))];
    if heal {
        slots.push(dead_slot(ParsedBehavior::from_spec(
            BehaviorSpec::new(20001, "Heal"),
            vec![1],
            vec!["1".into()],
        )));
    }
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 300,
        slots,
    });
    catalog.insert(ParsedSkillEffect {
        skill_id: 200,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(200, 1_000);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut attack: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 200,
    }
    .into();
    attack.mode = SkillExecutionMode::Active;
    attack.target = SkillTarget::Explicit(-1);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            battle_id: 301110,
            ..Default::default()
        },
        [RuleOp::Skill(attack)],
    )
    .unwrap();
    (managers, result)
}
