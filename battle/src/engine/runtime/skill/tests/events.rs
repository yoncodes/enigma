use super::*;

mod assist_boss;
mod attack_crit;
mod bullet;
mod context_and_routing;
mod mane;
mod previous_card_repeat;
mod relic;
mod resource;
mod ultimate_repeat;

fn attack_crit_route_catalog(condition_opcode: i32) -> SkillEffectCatalog {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(50008, "DirectUseSkill", vec![100]),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: condition_opcode,
        type_name: "AttackCrit".to_owned(),
        kind: crate::engine::skill::condition::registry::parse(condition_opcode, "AttackCrit", &[])
            .unwrap(),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = crate::engine::skill::rule::route::ConditionRoute::compile(
        &slot.conditions,
        Default::default(),
    );

    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![slot],
    });
    catalog
}

fn attack_crit_reaction(condition_opcode: i32) -> SkillInvocation {
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.condition_key = Some(DefinitionKey::new(condition_opcode, "AttackCrit"));
    invocation.phase = Some(SkillPhase::AfterDamage);
    invocation
}

fn skill_action_event(extra_skill_kind: i32, crit_count: i32) -> BattleEvent {
    BattleEvent::SkillAction(crate::engine::skill::action::SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 100,
        target_uid: 10,
        target_uids: vec![10],
        attacked_target_uids: vec![10],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 1,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 1,
        kill_count: 0,
        crit_count,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    })
}

fn attack_crit_fight() -> Fight {
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn child_skills(ops: Vec<RuleOp>) -> Vec<SkillInvocation> {
    ops.into_iter()
        .filter_map(|op| match op {
            RuleOp::Skill(invocation) => Some(invocation),
            _ => None,
        })
        .collect()
}
