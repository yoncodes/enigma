use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use crate::engine::skill::action::SkillRequest;

use super::*;

fn managers(buff_ids: &[i32]) -> BattleManagers {
    crate::test_support::init_config();
    BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: buff_ids
                    .iter()
                    .enumerate()
                    .map(|(index, buff_id)| BuffInfo {
                        uid: Some(20 + index as i64),
                        buff_id: Some(*buff_id),
                        from_uid: Some(10),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    })
}

fn rates(
    managers: &BattleManagers,
    skill_id: i32,
    big: bool,
    mode: SkillExecutionMode,
) -> Vec<(i64, Option<i32>)> {
    let invocation = SkillInvocation {
        mode,
        ..SkillRequest {
            source_uid: 10,
            skill_id,
        }
        .into()
    };
    let judged_rank =
        crate::engine::skill::buff_act::rank_judgment::rank(managers, invocation.plan);
    rate_modifiers(managers, &invocation, big, -1, Some(judged_rank))
        .into_iter()
        .map(|rate| (rate.target_uid, rate.fixed_value()))
        .collect()
}

#[test]
fn song_of_passion_adds_the_incantation_rank_rate_to_the_main_target() {
    let managers = managers(&[30870321]);

    assert_eq!(
        rates(&managers, 30060117, false, SkillExecutionMode::Active),
        vec![(-1, Some(500))]
    );
    assert_eq!(
        rates(&managers, 30060118, false, SkillExecutionMode::Active),
        vec![(-1, Some(1200))]
    );
    assert!(rates(&managers, 30060118, false, SkillExecutionMode::Nested).is_empty());
    assert!(rates(&managers, 30060131, true, SkillExecutionMode::Active).is_empty());
}

#[test]
fn hidden_ritual_rank_counts_an_ultimate_as_rank_three() {
    let managers = managers(&[30870321, 30870303]);

    assert_eq!(
        rates(&managers, 30060131, true, SkillExecutionMode::Active),
        vec![(-1, Some(2000))]
    );
    assert!(rates(&managers, 31230132, true, SkillExecutionMode::Active).is_empty());
}

#[test]
fn song_of_passion_counts_a_converted_incantation_as_a_card_cast() {
    let managers = managers(&[30870321]);
    let mut invocation = SkillInvocation {
        mode: SkillExecutionMode::Direct,
        ..SkillRequest {
            source_uid: 10,
            skill_id: 30060118,
        }
        .into()
    };

    assert!(rate_modifiers(&managers, &invocation, false, -1, Some(2)).is_empty());
    invocation.converted_incantation = true;

    let modifiers = rate_modifiers(&managers, &invocation, false, -1, Some(2));
    assert_eq!(modifiers.len(), 1);
    assert_eq!(modifiers[0].fixed_value(), Some(1200));
}

#[test]
fn song_of_passion_uses_the_judged_incantation_rank() {
    let managers = managers(&[30870321, 30950122]);
    let skill = 30060118;

    assert_eq!(managers.catalog().skill_rank(skill), 2);
    assert_eq!(
        rates(&managers, skill, false, SkillExecutionMode::Active),
        vec![(-1, Some(2000))]
    );
}
