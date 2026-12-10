use sonettobuf::{ActEffect, FightStep, effect_type_enum::EffectType};

use crate::engine::manager::gauge::{GaugeCommand, GaugeOperation};

use super::*;

fn settle_prism(passive_skill: Vec<i32>) -> (BattleManagers, Vec<FightStep>) {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1000),
                ex_point: Some(1),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    ..Default::default()
                }),
                passive_skill,
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(103374114),
                    from_uid: Some(-1),
                    duration: Some(2),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let key = crate::engine::mechanic::lingering_glow::key(1);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestLingeringGlow"),
    };
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::ChangeValue { delta: 60 },
        ))
        .unwrap();
    let settlement = run_entity_settlement(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[10],
        SettlementSide::Attacker,
    )
    .unwrap();
    assert_eq!(managers.buff.snapshot(10, 20).unwrap().duration, Some(1));
    assert_eq!(managers.ex_point.get(10), 2);
    let steps = crate::engine::packet::timeline::project_wire_fixture(
        &settlement.output.frames,
        FightVersion::V7,
    )
    .unwrap();
    (managers, steps)
}

fn skills_after_duration(steps: &[FightStep]) -> &[ActEffect] {
    let [group] = steps else {
        panic!("expected one post-settlement group, got {steps:?}");
    };
    let [timer, holder] = group.act_effect.as_slice() else {
        panic!("expected the timer and the holder response in one group");
    };
    assert_eq!(timer.effect_type, Some(EffectType::Buffupdate as i32));
    assert_eq!(timer.target_id, Some(10));
    assert_eq!(holder.effect_type, Some(EffectType::Fightstep as i32));
    &holder.fight_step.as_ref().unwrap().act_effect
}

#[test]
fn prism_settles_after_its_owners_duration() {
    let (_, steps) = settle_prism(vec![31340143]);
    let [prism] = skills_after_duration(&steps) else {
        panic!("expected one Prism cast");
    };
    let prism = prism.fight_step.as_ref().unwrap();
    assert_eq!((prism.from_id, prism.act_id), (Some(10), Some(31340143)));
}

#[test]
fn prism_and_beast_check_share_the_post_duration_holder() {
    let (managers, steps) = settle_prism(vec![31340143, 116330042]);
    assert!(managers.buff.has_buff_id(-1, 116330047));
    let [prism, beast] = skills_after_duration(&steps) else {
        panic!("expected Prism and the Beast check in the same holder");
    };
    assert_eq!(
        [prism, beast].map(|effect| {
            let cast = effect.fight_step.as_ref().unwrap();
            (cast.from_id, cast.act_id)
        }),
        [(Some(10), Some(31340143)), (Some(10), Some(116330042))]
    );
}
