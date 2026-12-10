use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::BattleManagers,
    runtime::determinism::{DelegatedCasterChoice, RoundDeterminism},
    skill::{
        action::SkillModifiers,
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn observed_caster_belongs_to_its_active_v7_card() {
    let data = crate::test_support::game_data();
    let flood = 311401511;
    let pickles = SkillRequest {
        source_uid: 11,
        skill_id: 30630131,
    };
    let fatutu = SkillRequest {
        source_uid: 12,
        skill_id: 31090131,
    };
    let lower_moxie = SkillRequest {
        source_uid: 13,
        ..fatutu
    };
    let catalog =
        SkillEffectCatalog::from_roots(data, [flood, pickles.skill_id, fatutu.skill_id], []);
    let slot = catalog
        .get(flood)
        .unwrap()
        .slots
        .iter()
        .find(|slot| delegated_ultimate::is_cast_slot(slot))
        .unwrap();
    let entity = |hero_id, child: SkillRequest| FightEntityInfo {
        uid: Some(child.source_uid),
        model_id: Some(hero_id),
        current_hp: Some(100),
        ex_point: Some(3),
        ex_skill: Some(child.skill_id),
        ..Default::default()
    };
    let observation = |card_index, child| DelegatedCasterChoice {
        source_uid: 0,
        skill_id: flood,
        card_index,
        child: Some(child),
    };

    for version in [7, 6] {
        let fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![
                    entity(3063, pickles),
                    entity(3109, fatutu),
                    FightEntityInfo {
                        ex_point: Some(2),
                        ..entity(3109, lower_moxie)
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        determinism.replace_delegated_caster_choices([
            observation(1, pickles),
            DelegatedCasterChoice {
                skill_id: pickles.skill_id,
                ..observation(4, pickles)
            },
            observation(4, fatutu),
            observation(5, fatutu),
            observation(5, fatutu),
            observation(
                6,
                SkillRequest {
                    skill_id: pickles.skill_id,
                    ..fatutu
                },
            ),
            observation(7, lower_moxie),
        ]);

        let mut cast = |card_index, target_uid| {
            let ops = Handler::emit_runtime_ops(
                BehaviorOpContext {
                    source_uid: 0,
                    source_team: 1,
                    target_uid,
                    active_skill_id: flood,
                    transfer_count: 1,
                    event: None,
                    managers: &managers,
                    pool: &pool,
                    determinism: &mut determinism,
                    modifiers: &mut SkillModifiers::default(),
                    target: &mut TargetContext {
                        active_card_index: card_index,
                        active_skill_mode: SkillExecutionMode::Active,
                        ..Default::default()
                    },
                },
                slot,
                &catalog,
            )
            .unwrap();
            let [
                RuleOp::PayDelegatedUltimate { action, cost, .. },
                RuleOp::Skill(child),
            ] = ops.as_slice()
            else {
                panic!("expected delegated Ultimate and its payment");
            };
            assert_eq!(*action, child.plan);
            assert_eq!((cost.target_uid, cost.delta), (child.plan.source_uid, -3));
            child.plan
        };

        assert_eq!(cast(2, fatutu.source_uid), fatutu);
        assert_eq!(
            cast(4, pickles.source_uid),
            if version == 7 { fatutu } else { pickles }
        );
        for card_index in 4..=7 {
            assert_eq!(cast(card_index, pickles.source_uid), pickles);
        }
    }
}
