use super::*;
use crate::engine::manager::card::CardPlay;

#[test]
fn completed_preparation_card_keeps_its_cast_without_effects() {
    crate::test_support::init_config();
    let skill_id = 31340169;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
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
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [skill_id], []);
    for played in [false, true] {
        let mut managers = BattleManagers::seeded(&fight);
        if played {
            managers
                .execute_card(CardCommand::Setup(CardSetup {
                    hand: vec![CardInfo {
                        uid: Some(10),
                        skill_id: Some(skill_id),
                        ..Default::default()
                    }],
                    draw_pile: Vec::new(),
                    deck_num: 1,
                }))
                .unwrap();
            managers
                .execute_card(CardCommand::Play(CardPlay {
                    origin: CARD_PLAY_ORIGIN,
                    hand_index: 0,
                    target_uid: Some(-1),
                    chosen_skill_id: None,
                    choice: None,
                    recorded_skill: None,
                }))
                .unwrap();
        }
        let result = run_round_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [],
            None,
            SkillInvocation {
                mode: SkillExecutionMode::Active,
                card_index: 1,
                target: SkillTarget::Explicit(-1),
                ..SkillRequest {
                    source_uid: 10,
                    skill_id,
                }
                .into()
            },
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project_test(&result.frames).unwrap();
        if played {
            let [step] = steps.as_slice() else {
                panic!("expected one completed card cast");
            };
            assert_eq!(
                (step.from_id, step.to_id, step.act_id, step.card_index),
                (Some(10), Some(-1), Some(skill_id), Some(1))
            );
            assert!(step.act_effect.is_empty());
        } else {
            assert!(steps.is_empty());
        }
    }
}
