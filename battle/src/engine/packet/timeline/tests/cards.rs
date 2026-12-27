use super::*;
use crate::engine::{
    manager::card::{CardSetup, HandCardRankUp},
    runtime::record::FrameTrigger,
    skill::effect::SkillEffectCatalog,
};

#[test]
fn card_consumption_projects_its_owned_wire_effect() {
    let mut cards = CardManager::new(vec![sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        card_effect: Some(1),
        ..Default::default()
    }]);
    cards.seed(&sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(10),
                skill_group1: vec![100, 101, 102],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });
    let changes = cards
        .execute_command(CardCommand::ConsumeForEffect(
            crate::engine::manager::card::CardConsumeForEffect {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60222, "ConsumeCardAddBuff"),
                },
                owner_uid: 10,
                indices: vec![0],
                kind: crate::engine::manager::card::CardConsumptionKind::Generic,
            },
        ))
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();

    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect_type, Some(EffectType::Cardremove as i32));
    assert_eq!(effects[0].reserve_str.as_deref(), Some("1"));
}

#[test]
fn unready_ultimate_removal_projects_cardremove2_at_one_based_slot() {
    let mut cards = CardManager::new(vec![
        sonettobuf::CardInfo {
            uid: Some(10),
            skill_id: Some(100),
            ..Default::default()
        },
        sonettobuf::CardInfo {
            uid: Some(11),
            skill_id: Some(200),
            ..Default::default()
        },
        sonettobuf::CardInfo {
            uid: Some(12),
            skill_id: Some(300),
            ..Default::default()
        },
        sonettobuf::CardInfo {
            uid: Some(13),
            skill_id: Some(31570131),
            ..Default::default()
        },
    ]);
    let changes = cards
        .execute_command(CardCommand::RemoveUnreadyUltimate {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "RoundEndUnreadyUltimate"),
            },
            owner_uid: 13,
            index: 3,
            team_type: 1,
        })
        .unwrap();

    assert_eq!(cards.hand().len(), 3);
    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect_type, Some(EffectType::Cardremove2 as i32));
    assert_eq!(effects[0].target_id, Some(13));
    assert_eq!(effects[0].reserve_str.as_deref(), Some("4"));
    assert_eq!(effects[0].team_type, Some(1));
}

#[test]
fn hand_rank_change_projects_the_committed_card_and_resource_state() {
    use crate::engine::manager::{
        card::{CardSetup, HandCardRankUp},
        eureka::{EUREKA_RESOURCE_ID, EurekaChange, EurekaCommand},
    };

    crate::test_support::init_config();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50034, "ConsumePowerUpgradeSkillCard"),
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![30650221, 30650222, 30650223],
                power_infos: vec![sonettobuf::PowerInfo {
                    power_id: Some(EUREKA_RESOURCE_ID),
                    num: Some(2),
                    max: Some(6),
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(30650221),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    managers
        .execute_eureka(EurekaCommand::Change(EurekaChange {
            origin,
            source_uid: 10,
            target_uid: 10,
            power_id: EUREKA_RESOURCE_ID,
            delta: -2,
            effect_type: EffectType::Powerchange as i32,
        }))
        .unwrap();
    let changes = managers
        .execute_card(CardCommand::RankUpHand(HandCardRankUp {
            origin,
            owner_uid: 10,
            hand_index: 0,
            target_rank: None,
        }))
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();

    assert_eq!(effects.len(), 1);
    let effect = &effects[0];
    assert_eq!(effect.effect_type, Some(EffectType::Cardlevelchange as i32));
    assert_eq!(effect.target_id, Some(1));
    assert_eq!(effect.effect_num, Some(30650222));
    assert_eq!(effect.config_effect, Some(50034));
    assert_eq!(
        effect
            .entity
            .as_ref()
            .and_then(|entity| entity.power_infos.first())
            .and_then(|power| power.num),
        Some(0)
    );

    let behavior_origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(50011, "CardLevelChange"),
    };
    let behavior_changes = managers
        .execute_card(CardCommand::RankUpHand(HandCardRankUp {
            origin: behavior_origin,
            owner_uid: 10,
            hand_index: 0,
            target_rank: None,
        }))
        .unwrap();
    let behavior_effects =
        project_change_for_test(&BattleChange::Card(Box::new(behavior_changes))).unwrap();
    assert_eq!(behavior_effects[0].config_effect, Some(50011));
}

#[test]
fn deck_top_rank_change_is_silent_until_the_generic_card_sync() {
    use crate::engine::manager::card::CardDeckRankUpRange;

    crate::test_support::init_config();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60116, "CardDeckTopRankCorrect"),
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![30650211, 30650212, 30650213],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: Vec::new(),
            draw_pile: vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(30650211),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(30650211),
                    ..Default::default()
                },
            ],
            deck_num: 2,
        }))
        .unwrap();
    let changes = managers
        .execute_card(CardCommand::RankUpDeckRange(CardDeckRankUpRange {
            origin,
            from: 1,
            to: 2,
            rank_delta: 1,
            draw_order: Vec::new(),
        }))
        .unwrap();

    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();

    assert!(effects.is_empty());
    assert_eq!(
        managers
            .card
            .draw_pile()
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        vec![30650212, 30650212]
    );
}

#[test]
fn buff_act_hand_rank_change_projects_marker_then_card_change_with_zero_config() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: vec![30650211, 30650212, 30650213],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(701, "CardLevelAdd"),
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(30650211),
                temp_card: Some(false),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    let changes = managers
        .execute_card(CardCommand::RankUpHand(HandCardRankUp {
            origin,
            owner_uid: 10,
            hand_index: 0,
            target_rank: None,
        }))
        .unwrap();
    let frame = SemanticFrame {
        owner: FrameOwner::BuffAct {
            owner_uid: 10,
            source_uid: 10,
            buff_uid: 5021,
            buff_id: 5021,
            key: DefinitionKey::new(701, "CardLevelAdd"),
        },
        trigger: FrameTrigger::Active,
        items: vec![
            FrameItem::Change(Box::new(BattleChange::BuffFeatureMarker(
                BuffMarkerResult::new(10, EffectType::Cardleveladd as i32, 5021, 701),
            ))),
            FrameItem::Change(Box::new(BattleChange::Card(Box::new(changes)))),
        ],
    };

    let steps = project_test(&[frame]).unwrap();
    assert_eq!(steps.len(), 1);
    let effects = &steps[0].act_effect;
    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0].target_id, Some(10));
    assert_eq!(
        effects[0].effect_type,
        Some(EffectType::Cardleveladd as i32)
    );
    assert_eq!(effects[0].effect_num, Some(5021));
    assert_eq!(effects[0].buff_act_id, Some(701));
    assert_eq!(effects[0].config_effect, Some(0));
    assert_eq!(effects[1].target_id, Some(1));
    assert_eq!(
        effects[1].effect_type,
        Some(EffectType::Cardlevelchange as i32)
    );
    assert_eq!(effects[1].effect_num, Some(30650212));
    assert_eq!(effects[1].config_effect, Some(0));
}

#[test]
fn card_level_change_zero_count_raises_eligible_hand_cards_to_rank_three() {
    use crate::engine::runtime::determinism::RoundDeterminism;
    use crate::engine::skill::action::SkillModifiers;
    use crate::engine::{
        manager::card::CardSetup,
        skill::{
            behavior::{BehaviorOpContext, rule_ops},
            rule::output::{BattleCommand, RuleOp},
            target::{TargetContext, TargetPool},
        },
    };

    crate::test_support::init_config();

    // Hymn of Ascension 108280053 slot 1 is `50011#1#0#2`: mode 1, count 0
    // (all eligible cards), target 101. Staff of the Dikastes 8290813 slot 1 is
    // the same shape. V7 B20/B21 show one final-rank receipt per eligible card.
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [108280053], []);
    let effect = catalog.get(108280053).unwrap_or_else(|| {
        panic!("catalog must admit skill_effect 108280053 from config admission")
    });
    let [slot] = effect.slots.as_slice() else {
        panic!(
            "expected exactly one slot for 108280053, got {}",
            effect.slots.len()
        );
    };
    assert_eq!(slot.behavior.slot, 1);
    assert_eq!(slot.behavior.spec.key.opcode, 50011);
    assert_eq!(slot.behavior.spec.key.type_name, "CardLevelChange");
    assert_eq!(slot.behavior.args, vec![1, 0, 2]);
    let behavior = &slot.behavior;

    // Seed a mock roster with real Rhiannon groups and an ally.
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3146),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![31460111, 31460112, 31460113],
                    skill_group2: vec![31460121, 31460122, 31460123],
                    ex_skill: Some(31460131),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3104),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![31040111, 31040112, 31040113],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |uid, skill_id, temp_card| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        temp_card: Some(temp_card),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                card(10, 31460111, false), // rank 1, eligible
                card(10, 31460112, false), // rank 2, eligible
                card(10, 31460113, false), // rank 3, not eligible (already at target)
                card(10, 31460121, true),  // temporary, not eligible
                card(10, 31460131, false), // Rhiannon Ultimate, untouched by this opcode
                card(20, 31040111, false), // different owner, not eligible
            ],
            draw_pile: Vec::new(),
            deck_num: 6,
        }))
        .unwrap();

    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let ops = rule_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 0,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        behavior,
    )
    .expect("CardLevelChange [1,0,2] must emit ops");

    // Assert positions/final IDs: only rank 1 and rank 2 cards are eligible.
    let mut rank_up_indices = Vec::new();
    let mut effects = Vec::new();
    for op in &ops {
        if let RuleOp::Command(BattleCommand::Card(CardCommand::RankUpHand(up))) = op {
            rank_up_indices.push(up.hand_index);
            let changes = managers.execute_card(CardCommand::RankUpHand(*up)).unwrap();
            effects
                .extend(project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap());
        }
    }
    assert_eq!(rank_up_indices, vec![0, 1]);
    // Rank 1 card upgraded to rank 3 (31460113), rank 2 card upgraded to rank 3 (31460113).
    assert_eq!(managers.card.hand()[0].skill_id, Some(31460113));
    assert_eq!(managers.card.hand()[1].skill_id, Some(31460113));
    // Unchanged: rank 3 card, temporary card, Rhiannon Ultimate, different owner card.
    assert_eq!(managers.card.hand()[2].skill_id, Some(31460113));
    assert_eq!(managers.card.hand()[3].skill_id, Some(31460121));
    assert_eq!(managers.card.hand()[4].skill_id, Some(31460131));
    assert_eq!(managers.card.hand()[5].skill_id, Some(31040111));
    // One receipt per eligible card (2 total).
    assert_eq!(ops.len(), 2);
    assert_eq!(effects.len(), 2);
    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.target_id)
            .collect::<Vec<_>>(),
        vec![Some(1), Some(2)]
    );
    assert!(effects.iter().all(|effect| {
        effect.effect_type == Some(EffectType::Cardlevelchange as i32)
            && effect.effect_num == Some(31460113)
            && effect.config_effect == Some(50011)
    }));
}

#[test]
fn owner_skill_group_replacement_commits_state_and_projects_changed_hand_cards_first() {
    use crate::engine::manager::card::{CardReplaceOwnerSkills, CardSetup};

    crate::test_support::init_config();
    let base_group1 = vec![31460114, 31460115, 31460116];
    let base_group2 = vec![31460127, 31460128, 31460129];
    let replacement_group1 = vec![31460214, 31460215, 31460216];
    let replacement_group2 = vec![31460227, 31460228, 31460229];
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3146),
                team_type: Some(1),
                current_hp: Some(100),
                skill_group1: base_group1.clone(),
                skill_group2: base_group2.clone(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let origin = CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: DefinitionKey::new(1138, "ReplaceEntitySkillGroup"),
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![
                CardInfo {
                    uid: Some(20),
                    skill_id: Some(1),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(30),
                    skill_id: Some(2),
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    hero_id: Some(3146),
                    skill_id: Some(31460114),
                    ..Default::default()
                },
            ],
            draw_pile: vec![CardInfo {
                uid: Some(10),
                hero_id: Some(3146),
                skill_id: Some(31460127),
                ..Default::default()
            }],
            deck_num: 4,
        }))
        .unwrap();

    let changes = managers
        .execute_card(CardCommand::ReplaceOwnerSkills(CardReplaceOwnerSkills {
            origin,
            owner_uid: 10,
            base_group1: base_group1.clone(),
            base_group2: base_group2.clone(),
            replacement_group1: replacement_group1.clone(),
            replacement_group2: replacement_group2.clone(),
        }))
        .unwrap();

    assert_eq!(managers.card.hand()[2].skill_id, Some(31460214));
    let entity = managers.entity_snapshot(10).unwrap();
    assert_eq!(entity.skill_group1, replacement_group1);
    assert_eq!(entity.skill_group2, replacement_group2);
    let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();
    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(EffectType::Cardaconvertcardb as i32),
            Some(EffectType::Heroupgrade as i32),
        ]
    );
    let converted = &effects[0];
    assert_eq!(converted.target_id, Some(10));
    assert_eq!(converted.effect_num, Some(3));
    assert_eq!(converted.config_effect, Some(31460214));
    assert_eq!(converted.reserve_id, Some(1));
    assert_eq!(converted.team_type, Some(1));
    assert_eq!(
        converted.card_info.as_ref().and_then(|card| card.skill_id),
        Some(31460214)
    );
    assert_eq!(effects[1].target_id, Some(10));
    assert_eq!(effects[1].effect_num, Some(0));
    assert_eq!(
        effects[1]
            .entity
            .as_ref()
            .map(|entity| entity.skill_group1.as_slice()),
        Some([31460214, 31460215, 31460216].as_slice())
    );

    let restored = managers
        .execute_card(CardCommand::ReplaceOwnerSkills(CardReplaceOwnerSkills {
            origin,
            owner_uid: 10,
            base_group1: vec![31460214, 31460215, 31460216],
            base_group2: vec![31460227, 31460228, 31460229],
            replacement_group1: base_group1.clone(),
            replacement_group2: base_group2.clone(),
        }))
        .unwrap();
    assert_eq!(managers.card.hand()[2].skill_id, Some(31460114));
    let entity = managers.entity_snapshot(10).unwrap();
    assert_eq!(entity.skill_group1, base_group1);
    assert_eq!(entity.skill_group2, base_group2);
    assert_eq!(
        project_change_for_test(&BattleChange::Card(Box::new(restored)))
            .unwrap()
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(EffectType::Cardaconvertcardb as i32),
            Some(EffectType::Heroupgrade as i32),
        ]
    );
}
