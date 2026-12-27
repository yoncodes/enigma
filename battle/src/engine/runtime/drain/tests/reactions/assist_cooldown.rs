use super::*;
use crate::engine::{
    fight::versions::FightVersion,
    manager::gauge::{GaugeCommand, GaugeOperation},
    mechanic::lingering_glow,
};

#[test]
fn nested_extra_action_reduces_only_the_cooldown_marker_granted_by_the_paid_assist() {
    crate::test_support::init_config();
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let marker = |buff_id, uid, from_uid| BuffInfo {
        buff_id: Some(buff_id),
        uid: Some(uid),
        from_uid: Some(from_uid),
        ..Default::default()
    };
    for (passive_skill, buffs, remaining) in [
        (vec![12_720_032], vec![], 1),
        (vec![], vec![marker(4_700_209, 22, -2)], 2),
    ] {
        let fight = Fight {
            version: Some(FightVersion::V7.as_i32()),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    buffs: vec![marker(31_340_005, 21, 10)],
                    ..entity(10, 1)
                }],
                assist_boss: Some(FightEntityInfo {
                    model_id: Some(3),
                    passive_skill,
                    buffs,
                    power_infos: vec![PowerInfo {
                        power_id: Some(4),
                        num: Some(50),
                        max: Some(200),
                    }],
                    ..entity(-2, 1)
                }),
                assist_boss_info: Some(sonettobuf::AssistBossInfo {
                    cd_cfg: Some(3),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-3, 2)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_roots(
            config::configs::get(),
            [12_310_012, 31_340_151, 12_720_032],
            [31_340_005, 4_700_209],
        );
        let origin = CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(1050, "HeatScaleUseSkill"),
        };
        for operation in [
            GaugeOperation::Enable { max: Some(200) },
            GaugeOperation::AccumulateProgress {
                raw_amount: 150_000,
            },
        ] {
            managers
                .gauge
                .execute_command(GaugeCommand::new(origin, lingering_glow::key(1), operation))
                .unwrap();
        }
        let plan = SkillRequest {
            source_uid: -2,
            skill_id: 12_310_012,
        };
        let action = managers.card.queue_assist_action(CardInfo {
            uid: Some(plan.source_uid),
            skill_id: Some(plan.skill_id),
            ..Default::default()
        });
        let result = run(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Skill(SkillInvocation {
                plan,
                card_index: action.card_index,
                mode: SkillExecutionMode::Active,
                target: SkillTarget::Explicit(-3),
                ..plan.into()
            })],
        )
        .unwrap();
        assert!(result.events.iter().any(|event| matches!(event,
            BattleEvent::AllyAction(action) if action.skill_id == 31_340_151
        )));
        assert_eq!(managers.assist_cooldown.remaining(), remaining);
    }
}

#[test]
fn deferred_heat_scale_use_skill_skips_stale_second_cast_below_threshold() {
    crate::test_support::init_config();
    let entity = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            attack: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![BuffInfo {
                    uid: Some(1004),
                    buff_id: Some(31_340_005),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..entity(10, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-3, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31_340_151], [31_340_005]);
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(1050, "HeatScaleUseSkill"),
    };
    for operation in [
        GaugeOperation::Enable { max: Some(200) },
        GaugeOperation::AccumulateProgress {
            raw_amount: 150_000,
        },
    ] {
        managers
            .gauge
            .execute_command(GaugeCommand::new(origin, lingering_glow::key(1), operation))
            .unwrap();
    }
    let subscriber = crate::engine::skill::subscriber::for_active_buffs(
        &managers,
        crate::engine::event::kind::EventKind::AllyAction,
    )
    .into_iter()
    .find(|sub| sub.buff_id == 31_340_005)
    .expect("HeatScaleUseSkill subscriber");

    let result = run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [
            RuleOp::HeatScaleUseSkill(Box::new(subscriber.clone())),
            RuleOp::HeatScaleUseSkill(Box::new(subscriber)),
        ],
    )
    .unwrap();
    let cast_count = result
        .events
        .iter()
        .filter(|event| {
            matches!(
                event,
                BattleEvent::AllyAction(action) if action.skill_id == 31_340_151
            )
        })
        .count();
    assert_eq!(cast_count, 1);
}
