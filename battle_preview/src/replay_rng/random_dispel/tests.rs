use battle::tooling::{
    replay::ConfiguredRuleKey,
    scan::{ParsedSkillEffect, effect_catalog},
};
use sonettobuf::{ActEffect, BuffInfo, FightRound, FightStep};

use super::*;

#[test]
fn purify_x_dispel_records_distinct_removed_type_ids_per_target() {
    crate::init_test_config();
    let catalog = effect_catalog::global();
    let effect = catalog.get(31270121).expect("31270121 effect");
    let purify_slot = effect
        .slots
        .iter()
        .find(|slot| {
            behavior::registry::find(&slot.behavior).is_some_and(|def| {
                def.kind == behavior::classify::BehaviorKind::PurifyX
                    && behavior::is_supported(&slot.behavior)
            })
        })
        .expect("31270121 PurifyX slot");
    let definition = behavior::registry::find(&purify_slot.behavior).unwrap();
    let rule = ConfiguredRuleKey::new(
        purify_slot.behavior.effect_id,
        purify_slot.behavior.slot,
        definition.key,
    );

    let round = FightRound {
        fight_step: vec![FightStep {
            act_id: Some(31270121),
            from_id: Some(10),
            act_effect: vec![
                ActEffect {
                    target_id: Some(10),
                    effect_type: Some(EffectType::Buffdel as i32),
                    config_effect: Some(definition.key.opcode),
                    buff: Some(BuffInfo {
                        buff_id: Some(22301643),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(11),
                    effect_type: Some(EffectType::Buffdel as i32),
                    config_effect: Some(definition.key.opcode),
                    buff: Some(BuffInfo {
                        buff_id: Some(22301871),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                ActEffect {
                    target_id: Some(11),
                    effect_type: Some(EffectType::Buffdel as i32),
                    config_effect: Some(0),
                    buff: Some(BuffInfo {
                        buff_id: Some(2130015),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    let observed = choices(config::configs::get(), catalog, &round);
    assert_eq!(
        observed,
        vec![
            RandomBuffChoice {
                rule,
                source_uid: 10,
                target_uid: 10,
                buff_ids: vec![effective_type_id(config::configs::get(), 22301643)],
            },
            RandomBuffChoice {
                rule,
                source_uid: 10,
                target_uid: 11,
                buff_ids: vec![effective_type_id(config::configs::get(), 22301871)],
            },
        ]
    );

    let mut ambiguous = SkillEffectCatalog::default();
    ambiguous.insert(ParsedSkillEffect {
        skill_id: 31270121,
        slots: vec![purify_slot.clone(), purify_slot.clone()],
    });
    assert!(choices(config::configs::get(), &ambiguous, &round).is_empty());
}
