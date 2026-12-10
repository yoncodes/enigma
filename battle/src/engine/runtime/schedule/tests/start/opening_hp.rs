use super::*;
use crate::engine::skill::{
    condition::parse_conditions,
    effect::{ParsedBehavior, ParsedSkillEffect, SkillEffectSlot},
    rule::route::ConditionRoute,
    target::TargetRequest,
};

#[test]
fn opening_dissonance_trims_hp_before_the_round_start_heal() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(900),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                passive_skill: vec![40],
                buffs: vec![BuffInfo {
                    uid: Some(1000),
                    buff_id: Some(108_300_002),
                    from_uid: Some(0),
                    layer: Some(1),
                    act_info: vec![sonettobuf::BuffActInfo {
                        act_id: Some(1059),
                        param: vec![700],
                        ..Default::default()
                    }],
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
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut heal = SkillEffectSlot::new(
        ParsedBehavior::new(20001, "Heal", vec![100]),
        TargetRequest::self_only(),
    );
    heal.conditions = parse_conditions(config::configs::get(), "103");
    heal.compiled_route =
        ConditionRoute::compile_for_behavior(&heal.conditions, &heal.behavior.spec);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 40,
        slots: vec![heal],
    });

    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 800);
    let changes = start
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Hp(execution) => execution.changes.hp,
            _ => None,
        })
        .map(|change| (change.before, change.after))
        .collect::<Vec<_>>();
    assert_eq!(changes, [(900, 700), (700, 800)]);
}
