use super::*;
use crate::engine::{event::payload::BuffExpiry, manager::card::CardChangeKind};

#[test]
fn opening_card_phase_expires_advancement() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3086),
                entity_type: Some(1),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30860131),
                    from_uid: Some(10),
                    duration: Some(1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 30860131));
    let removal = start.events.iter().find_map(|event| match event {
        BattleEvent::BuffRemoved(change) if change.buff_uid == 20 => Some(change),
        _ => None,
    });
    assert_eq!(removal.unwrap().expiry, BuffExpiry::Duration(105));
    let expiry_frame = start
        .frames
        .iter()
        .position(|frame| {
            matches!(
                (&frame.owner, &frame.trigger),
                (
                    FrameOwner::EventRule,
                    FrameTrigger::Event(BattleEvent::Kind(EventKind::RoundStartCard))
                )
            ) && frame.items.iter().any(|item| {
                matches!(item, FrameItem::Change(change) if
                matches!(change.as_ref(), BattleChange::Buff(changes) if
                    changes.change.removed.iter().any(|entry| entry.buff.uid == Some(20))))
            })
        })
        .expect("Advancement expired in the RoundStartCard phase");
    let is_deck_count = |frame: &SemanticFrame| {
        frame
            .items
            .iter()
            .any(|item| matches!(item, FrameItem::Cue(RoundCue::DeckCount { .. })))
    };
    assert!(start.frames.iter().position(is_deck_count).unwrap() < expiry_frame);
    assert!(expiry_frame < start.frames.iter().rposition(is_deck_count).unwrap());
}

#[test]
fn preparation_expires_after_opening_sovereign_unlock() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3114),
                    entity_type: Some(1),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    passive_skill: vec![311401441],
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(31130111),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3147),
                    entity_type: Some(1),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    passive_skill: vec![31471152, 31470153, 31471154, 31472151],
                    ex_skill: Some(31473141),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let (start, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                skill_id: Some(31140111),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        1,
    )
    .unwrap();

    let unlock = start
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(outcome, RuleOutcome::Card(change)
                if change.kind == CardChangeKind::SovereignUnlocked)
        })
        .expect("Sovereign card unlocked");
    let (expiry, removal) = start
        .outcomes
        .iter()
        .enumerate()
        .find_map(|(index, outcome)| {
            let changes = match outcome {
                RuleOutcome::Buff(change) => std::slice::from_ref(change.as_ref()),
                RuleOutcome::BuffBatch(changes) => changes.as_slice(),
                _ => return None,
            };
            changes
                .iter()
                .flat_map(|change| &change.change.removed)
                .find(|remove| remove.buff.buff_id == Some(311401431))
                .map(|remove| (index, remove))
        })
        .expect("Preparation expired");
    assert!(unlock < expiry);
    assert_eq!(removal.expiry, BuffExpiry::Duration(106));
    assert_eq!(removal.buff.duration, Some(0));
    assert_eq!(
        managers
            .buff
            .active_for(10)
            .find(|buff| buff.buff_id == Some(31130111))
            .and_then(|buff| buff.duration),
        Some(1)
    );
    assert!(
        managers
            .card
            .hand()
            .iter()
            .any(|card| card.skill_id == Some(311401511))
    );
}

#[test]
fn stage_106_duration_advances_after_card_energy_with_card_setup() {
    use crate::engine::{
        manager::gauge::{GaugeCommand, GaugeOperation},
        mechanic::{card::DealLimit, impromptu::team_energy_key},
        skill::buff_act::{self, registry::BuffActKind},
    };

    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3117),
                entity_type: Some(1),
                team_type: Some(1),
                current_hp: Some(1000),
                passive_skill: vec![31170141],
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30530303),
                        from_uid: Some(10),
                        duration: Some(1),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(31170006),
                        from_uid: Some(10),
                        layer: Some(8),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(22),
                        buff_id: Some(2240000),
                        from_uid: Some(10),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                current_hp: Some(1000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![CardInfo {
                uid: Some(10),
                hero_id: Some(3117),
                skill_id: Some(31170111),
                card_effect: Some(1),
                energy: Some(0),
                ..Default::default()
            }],
            draw_pile: Vec::new(),
            deck_num: 1,
        }))
        .unwrap();
    let origin = buff_act::configured_command_origin(875, BuffActKind::EmitterTag).unwrap();
    for operation in [
        GaugeOperation::Enable { max: None },
        GaugeOperation::ChangeValue { delta: 2 },
    ] {
        managers
            .execute_gauge(GaugeCommand::new(origin, team_energy_key(1), operation))
            .unwrap();
    }

    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 2,
        ..Default::default()
    };
    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[],
    )
    .unwrap();
    let (_, next_round_begin, _, _) = deal_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        started,
        DealLimit::default(),
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 30530303));
    let has_allocation = |frame: &SemanticFrame| {
        frame.items.iter().any(|item| {
            matches!(item, FrameItem::Change(change) if matches!(
                change.as_ref(),
                BattleChange::Card(card) if card.kind == CardChangeKind::EnergyAllocated
            ))
        })
    };
    let is_stage_106_expiry = |item: &FrameItem| {
        matches!(item, FrameItem::Change(change) if matches!(
            change.as_ref(),
            BattleChange::Buff(changes)
                if changes.change.removed.iter().any(|entry| entry.buff.uid == Some(20))
        ))
    };
    fn contains_card_setup_skill(frame: &SemanticFrame, skill_id: i32) -> bool {
        if matches!(
            frame.owner,
            FrameOwner::Skill {
                skill_id: id,
                ..
            } if id == skill_id
        ) && !frame.items.is_empty()
        {
            return true;
        }
        frame.items.iter().any(|item| match item {
            FrameItem::Child(child) => contains_card_setup_skill(child, skill_id),
            _ => false,
        })
    }
    let is_card_setup_child = |item: &FrameItem| matches!(item, FrameItem::Child(child) if contains_card_setup_skill(child, 31170141));

    let allocation_index = next_round_begin
        .frames
        .iter()
        .position(has_allocation)
        .expect("card energy allocation frame emitted");
    let (settled_index, settled_frame) = next_round_begin
        .frames
        .iter()
        .enumerate()
        .find(|(_, frame)| frame.items.iter().any(is_stage_106_expiry))
        .expect("takeStage 106 duration frame emitted");

    assert!(
        allocation_index < settled_index,
        "expected card energy allocation ({allocation_index}) before takeStage 106 duration ({settled_index})"
    );
    let expiry_item = settled_frame
        .items
        .iter()
        .position(is_stage_106_expiry)
        .unwrap();
    let setup_item = settled_frame
        .items
        .iter()
        .position(is_card_setup_child)
        .expect("CardSetup skill 31170141 shares the takeStage 106 duration frame");
    assert!(expiry_item < setup_item);
}
