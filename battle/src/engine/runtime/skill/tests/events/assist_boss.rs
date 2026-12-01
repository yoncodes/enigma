use super::*;

#[test]
fn rolling_smog_selects_one_child_from_the_assist_boss_layers() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
            assist_boss: Some(entity(-1)),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(20)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = crate::engine::skill::effect::catalog::global();
    let grant = |managers: &mut BattleManagers, target_uid| {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: -1,
                target_uid,
                buff_id: 12410010,
                amount: Some(1),
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
    };
    let children = |managers: &BattleManagers, phase| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: -1,
            skill_id: 12410010,
        }
        .into();
        invocation.target = SkillTarget::Explicit(20);
        invocation.phase = Some(phase);
        emit_all_ops(
            invocation,
            managers,
            &pool,
            catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            &SkillOpTrigger::Active,
        )
        .unwrap()
        .into_iter()
        .filter_map(|op| match op {
            RuleOp::Skill(child) => Some(child.plan.skill_id),
            _ => None,
        })
        .collect::<Vec<_>>()
    };

    grant(&mut managers, 10);
    for expected_child in [12410011, 12410012, 12410013] {
        assert!(children(&managers, SkillPhase::AfterHit).is_empty());
        assert_eq!(
            children(&managers, SkillPhase::AfterDamage),
            [expected_child]
        );
        if expected_child != 12410013 {
            grant(&mut managers, -1);
        }
    }
}
