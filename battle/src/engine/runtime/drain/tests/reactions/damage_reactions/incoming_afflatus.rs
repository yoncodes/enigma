use super::*;

#[test]
fn conduit_afflatus_triggers_bedrock_on_the_restrained_target_before_damage() {
    crate::test_support::init_config();
    let defender = |uid, position, weakness| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        career: Some(8),
        weak_careers: vec![weakness],
        current_hp: Some(1_000_000),
        attr: Some(HeroAttribute {
            defense: Some(800),
            hp: Some(1_000_000),
            ..Default::default()
        }),
        passive_skill: vec![109360013],
        buffs: vec![BuffInfo {
            uid: Some(100 - uid),
            buff_id: Some(109360005),
            from_uid: Some(uid),
            layer: Some(10),
            ..Default::default()
        }],
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3149),
                team_type: Some(1),
                position: Some(1),
                career: Some(101),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    attack: Some(2_662),
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender(-1, 1, 2), defender(-2, 2, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let skill_id = 31490121;
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id, 109360013], []);
    let mut managers = BattleManagers::seeded(&fight);
    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 1,
            ..Default::default()
        },
        [RuleOp::Skill(SkillInvocation {
            mode: SkillExecutionMode::Device,
            target: SkillTarget::Explicit(-1),
            ..SkillRequest {
                source_uid: 10,
                skill_id,
            }
            .into()
        })],
    )
    .unwrap();

    let bedrock_update = result
        .events
        .iter()
        .position(|event| {
            matches!(event, BattleEvent::BuffChanged(change)
            if change.buff_id == 109360005 && change.target_uid == -2 && change.after_amount == 7)
        })
        .unwrap();
    let first_hit = result
        .events
        .iter()
        .position(|event| matches!(event, BattleEvent::Hit(hit) if hit.skill_id == skill_id))
        .unwrap();
    assert!(bedrock_update < first_hit);
    assert_eq!(managers.buff.buff_id_amount(-1, 109360005), 10);
    assert!(result.events.iter().any(|event| {
        matches!(event, BattleEvent::Hit(hit)
            if hit.skill_id == skill_id && hit.target_uid == -2 && hit.career_restraint)
    }));
}
