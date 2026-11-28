use crate::engine::{
    event::payload::BattleEvent,
    manager::{BattleManagers, eureka::EUREKA_RESOURCE_ID},
    runtime::{determinism::RoundDeterminism, drain},
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        behavior::is_slot_supported,
        condition::ParsedConditionKind,
        effect::SkillEffectCatalog,
        rule::output::RuleOp,
        target::{TargetContext, TargetPool},
    },
};
use sonettobuf::{
    BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute, HeroExAttribute, PowerInfo,
};

const REHABILITATION: i32 = 30770114;
const MAPPING: i32 = 30770131;

#[test]
fn rehabilitation_rejects_unproven_arguments_and_routes() {
    let catalog =
        SkillEffectCatalog::from_roots(crate::test_support::game_data(), [REHABILITATION], []);
    let slot = &catalog.get(REHABILITATION).unwrap().slots[1];
    assert!(is_slot_supported(slot));

    for args in [
        vec!["2", "", "900"],
        vec!["2", "1,2", "900"],
        vec!["2", "1,2"],
    ] {
        let mut invalid = slot.clone();
        invalid.behavior.raw_arity = args.len();
        invalid.behavior.raw_args = args.into_iter().map(str::to_owned).collect();
        assert!(!is_slot_supported(&invalid));
    }
    let mut other_target = slot.clone();
    other_target.target.code = 999;
    assert!(!is_slot_supported(&other_target));

    let mut wrong_cost = slot.clone();
    let ParsedConditionKind::PowerCompare { threshold, .. } = &mut wrong_cost.conditions[0].kind
    else {
        panic!("Rehabilitation must compare its Eureka balance");
    };
    *threshold += 1;
    assert!(!is_slot_supported(&wrong_cost));
}

#[test]
fn rehabilitation_spends_after_its_gain_and_enhances_only_the_current_hit() {
    assert_casts(
        false,
        &[
            (true, &[1, -2], 5_800),
            (true, &[1], 3_000),
            (false, &[1, -2], 2_900),
        ],
    );
    assert_casts(true, &[(false, &[1], 2_900)]);
}

fn assert_casts(mapping: bool, casts: &[(bool, &[i32], i32)]) {
    let catalog =
        SkillEffectCatalog::from_roots(crate::test_support::game_data(), [REHABILITATION], []);
    let buffs = mapping
        .then(|| BuffInfo {
            uid: Some(20),
            buff_id: Some(MAPPING),
            from_uid: Some(10),
            duration: Some(1),
            ..Default::default()
        })
        .into_iter()
        .collect();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs,
                power_infos: vec![PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(1),
                    max: Some(5),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(20_000),
                attr: Some(HeroAttribute {
                    hp: Some(20_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri: Some(1_500),
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: REHABILITATION,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    let mut expected_power = 1;
    for &(critical, deltas, damage) in casts {
        let hp_before = managers.hp.current(-1);
        determinism.enqueue_hidden_crits(REHABILITATION, 10, [critical]);
        let result = drain::run(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Skill(invocation.clone())],
        )
        .unwrap();

        let before_hit: Vec<_> = result
            .events
            .iter()
            .take_while(|event| !matches!(event, BattleEvent::Hit(_)))
            .filter_map(|event| match event {
                BattleEvent::EurekaChanged(change) => Some(change.applied_delta),
                _ => None,
            })
            .collect();
        assert_eq!(before_hit, deltas);
        expected_power += deltas.iter().sum::<i32>();
        assert_eq!(
            managers.eureka.get(10, EUREKA_RESOURCE_ID).current,
            expected_power,
        );
        assert_eq!(managers.hp.current(-1), hp_before - damage);
    }
}
