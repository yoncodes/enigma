use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use crate::engine::{
    event::payload::BattleEvent,
    manager::{BattleManagers, hp::HurtDamageFromType},
    runtime::{
        determinism::RoundDeterminism,
        drain::{BattleAccess, run_action},
        executor::RuleOutcome,
    },
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        behavior,
        buff_act::fixed_hurt,
        effect::{ParsedBehavior, SkillEffectCatalog},
        target::{TargetContext, TargetPool},
    },
};
use sonettobuf::effect_type_enum::EffectType;

#[test]
fn association_pays_its_hp_cost_before_granting_solace() {
    crate::test_support::init_config();
    let skill_id = 30800123;
    let solace = 30800111;
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(17_449),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    skill_group2: vec![skill_id],
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(2_112_021),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..entity(10, 1)
                },
                entity(11, 2),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert_eq!(
        fixed_hurt::amount(&managers.buff, &managers.hp, 10),
        Some(1)
    );
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(11);

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 6_511);
    let mut events = result.events.iter().filter(|event| match event {
        BattleEvent::HpLost { target_uid: 10, .. } => true,
        BattleEvent::BuffAdded(change) => change.buff_id == solace,
        _ => false,
    });
    assert!(matches!(events.next(), Some(BattleEvent::HpLost {
        source_uid: 10, amount: 3_489, skill_id: cast, damage_from: HurtDamageFromType::SkillEffect, ..
    }) if *cast == skill_id));
    assert!(matches!(events.next(), Some(BattleEvent::BuffAdded(change))
        if change.source_uid == 10 && change.target_uid == 11));
    assert!(events.next().is_none());

    let loss = result
        .outcomes
        .iter()
        .find_map(|outcome| match outcome {
            RuleOutcome::Hp(execution) => execution
                .changes
                .hp
                .filter(|change| change.config_effect == 60039),
            _ => None,
        })
        .unwrap();
    let hurt = loss.hurt.unwrap();
    assert_eq!(hurt.from_uid, 10);
    assert_eq!(hurt.effect_id, skill_id);
    assert_eq!(hurt.reduce_hp, -3_489);
    assert_eq!(hurt.hurt_effect_type, EffectType::Origindamage as i32);

    let slot = &catalog.get(skill_id).unwrap().slots[1];
    let extra_group = ParsedBehavior::from_spec(
        slot.behavior.spec.clone(),
        vec![200, solace],
        vec!["200".into(), "30800111".into(), "1,2".into()],
    );
    assert!(!behavior::is_supported(&extra_group));
}
