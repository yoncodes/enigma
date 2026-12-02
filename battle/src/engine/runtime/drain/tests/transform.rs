use super::*;
use crate::engine::{
    fight::defender::Defender, manager::card::CardSetAiQueue, runtime::record::FrameItem,
};

#[test]
fn clear_card_transform_runs_entry_before_toughness_and_card_cleanup() {
    crate::test_support::init_config();
    let boss = Defender::test_monster(900035101, -2, 1, 2).unwrap();
    let mut skills = boss.passive_skill.clone();
    skills.push(7253502);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                position: Some(1),
                team_type: Some(1),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![boss],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::SetAiQueue(CardSetAiQueue {
            origin: CARD_PLAY_ORIGIN,
            cards: vec![CardInfo {
                uid: Some(-2),
                skill_id: Some(716001013),
                ..Default::default()
            }],
        }))
        .unwrap();
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), skills, std::iter::empty());
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: -2,
        skill_id: 7253502,
    }
    .into();
    invocation.mode = SkillExecutionMode::Nested;
    invocation.target = SkillTarget::Explicit(-2);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        Default::default(),
    )
    .unwrap();

    let transform = result
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::Skill {
                    skill_id: 7253502,
                    ..
                }
            )
        })
        .expect("transform frame");
    let ordered = transform.items.iter().filter_map(|item| match item {
        FrameItem::Change(change) => match change.as_ref() {
            BattleChange::Entity(change) if change.entity.model_id == Some(900035102) => Some("model"),
            BattleChange::Card(change) if !change.ai_invalidations.is_empty() => Some("card"),
            _ => None,
        },
        FrameItem::Child(child) => match child.owner {
            FrameOwner::Skill { skill_id: 7253503, .. } => Some("entry"),
            FrameOwner::LifecycleMechanic if child.items.iter().any(|item| {
                matches!(item, FrameItem::Change(change) if matches!(
                    change.as_ref(), BattleChange::ToughnessReset(reset) if reset.target_uid == -2
                ))
            }) => Some("toughness"),
            _ => None,
        },
        _ => None,
    }).collect::<Vec<_>>();

    assert_eq!(ordered, ["model", "entry", "toughness", "card"]);
    assert!(managers.card.ai_queue().is_empty());
}
