use super::*;
use crate::engine::event::payload::BattleEvent;

#[test]
fn other_owner_composition_follows_paid_ultimate_opening_and_payment() {
    init_config();
    let entity = |uid, model_id, moxie, group| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        current_hp: Some(1000),
        ex_point: Some(moxie),
        ex_point_max: Some(5),
        skill_group1: group,
        attr: Some(HeroAttribute {
            hp: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    ex_skill: Some(31473141),
                    ..entity(10, 3147, 5, vec![])
                },
                entity(20, 3023, 0, vec![30230111, 30230112, 30230113]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: [(20, 30230111), (10, 31473141), (20, 30230111)]
                .into_iter()
                .map(|(uid, skill_id)| CardInfo {
                    uid: Some(uid),
                    skill_id: Some(skill_id),
                    ..Default::default()
                })
                .collect(),
            draw_pile: vec![],
            deck_num: 16,
        }))
        .unwrap();
    let mut catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [31473141, 30230111], []);
    let mut skill = catalog.get(31473141).unwrap().clone();
    let mut observer = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", vec![205]),
        TargetRequest::self_only(),
    );
    observer.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "201");
    observer.compiled_route = ConditionRoute::compile(&observer.conditions, Default::default());
    skill.slots.push(observer);
    catalog.insert(skill);
    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [play(1, 10)],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    let opening = result
        .events
        .iter()
        .position(|event| matches!(event, BattleEvent::BuffAdded(change) if change.target_uid == 10 && change.buff_id == 205))
        .unwrap();
    let payment = result
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::ExPointChanged(change) if change.target_uid == 10 && change.applied_delta == -5),
        )
        .unwrap();
    let reward = result
        .events
        .iter()
        .position(
            |event| matches!(event, BattleEvent::ExPointChanged(change) if change.target_uid == 20 && change.applied_delta == 1),
        )
        .unwrap();
    assert!(opening < payment);
    assert!(payment < reward);
    assert_eq!(managers.ex_point.get(20), 1);
    assert_eq!(managers.ex_point.get(10), 0);

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let ultimate = steps
        .iter()
        .find(|step| step.act_id == Some(31473141))
        .unwrap();
    let ex_changes = ultimate
        .act_effect
        .iter()
        .filter(|effect| effect.effect_type == Some(111))
        .map(|effect| (effect.target_id.unwrap(), effect.effect_num.unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(ex_changes, [(10, -5), (20, 1)]);
}

#[test]
fn other_owner_composition_precedes_non_ultimate_play_moxie_and_skill() {
    init_config();
    let entity = |uid, model_id, moxie, group| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        current_hp: Some(1000),
        ex_point: Some(moxie),
        ex_point_max: Some(5),
        skill_group1: group,
        attr: Some(HeroAttribute {
            hp: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 3147, 0, vec![31470111, 31470112, 31470113]),
                entity(20, 3023, 0, vec![30230111, 30230112, 30230113]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: [(20, 30230111), (10, 31470111), (20, 30230111)]
                .into_iter()
                .map(|(uid, skill_id)| CardInfo {
                    uid: Some(uid),
                    skill_id: Some(skill_id),
                    ..Default::default()
                })
                .collect(),
            draw_pile: vec![],
            deck_num: 16,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31470111, 30230111], []);
    let result = run_player_commands(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [play(1, -1)],
        1,
        crate::engine::manager::emitter::UID,
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    let other_reward = steps
        .iter()
        .position(|step| {
            step.act_id == Some(0)
                && step
                    .act_effect
                    .iter()
                    .any(|effect| effect.effect_type == Some(111) && effect.target_id == Some(20))
        })
        .unwrap();
    let play_moxie = steps
        .iter()
        .position(|step| {
            step.act_id == Some(0)
                && step
                    .act_effect
                    .iter()
                    .any(|effect| effect.effect_type == Some(111) && effect.target_id == Some(10))
        })
        .unwrap();
    let skill_step = steps
        .iter()
        .position(|step| step.act_id == Some(31470111))
        .unwrap();
    assert!(other_reward < play_moxie);
    assert!(play_moxie < skill_step);
    assert_eq!(managers.ex_point.get(20), 1);
    assert_eq!(managers.ex_point.get(10), 1);
}
