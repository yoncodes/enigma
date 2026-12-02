use super::*;
use crate::engine::{fight::versions::FightVersion, packet::timeline::project_wire_fixture};
use sonettobuf::effect_type_enum::EffectType;

#[test]
fn mapping_turns_only_excess_eureka_into_measure() {
    crate::test_support::init_config();
    for (initial, expected) in [(5, vec![(1, 2), (2, 3)]), (0, Vec::new())] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    power_infos: vec![PowerInfo {
                        power_id: Some(EUREKA_RESOURCE_ID),
                        num: Some(initial),
                        max: Some(5),
                    }],
                    buffs: vec![BuffInfo {
                        uid: Some(21),
                        buff_id: Some(30770141),
                        from_uid: Some(10),
                        duration: Some(2),
                        layer: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(20),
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
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30770131], []);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 30770131,
        }
        .into();
        invocation.target = SkillTarget::Explicit(20);
        let result = run_skill(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            crate::engine::skill::action::SkillModifiers::default(),
        )
        .unwrap();
        let updates: Vec<_> = result
            .events
            .iter()
            .filter_map(|event| match event {
                BattleEvent::BuffChanged(change)
                    if change.target_uid == 10 && change.buff_id == 30770141 =>
                {
                    Some((change.before_amount, change.after_amount))
                }
                _ => None,
            })
            .collect();

        assert_eq!(updates, expected);
        let steps = project_wire_fixture(&result.frames, FightVersion::V7).unwrap();
        let effects = &steps[0].act_effect;
        let marker = effects
            .iter()
            .position(|effect| effect.effect_type == Some(EffectType::Overflowpoweraddbuff as i32))
            .unwrap();
        assert_eq!(
            effects[marker + 1].effect_type,
            Some(EffectType::Powercantdecr as i32)
        );
        let rewards: Vec<_> = effects
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .filter(|step| step.act_id == Some(30770141))
            .collect();
        if initial == 5 {
            let [reward] = rewards.as_slice() else {
                panic!("expected one Measure reward frame");
            };
            assert_eq!((reward.from_id, reward.to_id), (Some(10), Some(10)));
            assert_eq!(effects[marker + 2].fight_step.as_ref(), Some(*reward));
            assert_eq!(
                reward
                    .act_effect
                    .iter()
                    .filter(|effect| effect.effect_type == Some(EffectType::Buffupdate as i32))
                    .count(),
                2,
            );
        } else {
            assert!(rewards.is_empty());
            assert_eq!(
                effects[marker + 2].effect_type,
                Some(EffectType::Powerchange as i32)
            );
            assert_eq!(effects[marker + 2].effect_num, Some(2));
        }
    }
}
