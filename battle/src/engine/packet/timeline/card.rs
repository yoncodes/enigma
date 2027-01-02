use sonettobuf::ActEffect;

use crate::engine::{
    fight::versions::FightVersion,
    manager::card::{CARD_PLAY_ORIGIN, CardChangeKind, CardChanges, CardStateSnapshot},
    packet::{
        card::{CardPacket, SkillConversion, sovereign},
        effect::{CardRemoval, EffectPacket},
    },
};

use super::ProjectionError;

pub(super) fn project_conversion(
    change: &crate::engine::manager::card::convert_and_use::Change,
) -> ActEffect {
    use crate::engine::manager::card::convert_and_use::Change;
    use sonettobuf::effect_type_enum::EffectType;

    let (kind, owner, index, team, card) = match change {
        Change::Started { owner_uid } => (EffectType::Bfsgskillstart, *owner_uid, 0, 0, None),
        Change::Converted {
            card,
            index,
            team_type,
        } => (
            EffectType::Bfsgconvertcard,
            card.uid.unwrap_or_default(),
            *index as i32 + 1,
            *team_type,
            Some(card.as_ref().clone()),
        ),
        Change::Used {
            owner_uid,
            index,
            team_type,
        } => (
            EffectType::Bfsgusecard,
            *owner_uid,
            *index as i32 + 1,
            *team_type,
            None,
        ),
        Change::Finished { owner_uid } => (EffectType::Bfsgskillend, *owner_uid, 0, 0, None),
    };
    ActEffect {
        target_id: Some(owner),
        effect_type: Some(kind as i32),
        effect_num: Some(index),
        config_effect: Some(
            card.as_ref()
                .and_then(|card| card.skill_id)
                .unwrap_or_default(),
        ),
        buff_act_id: Some(0),
        reserve_id: Some(0),
        card_info: card,
        team_type: Some(team),
        effect_num1: Some(0),
        ..Default::default()
    }
}

pub(super) fn project_card(
    changes: &CardChanges,
    redeal_layout: FightVersion,
) -> Result<Vec<ActEffect>, ProjectionError> {
    Ok(match changes.kind {
        CardChangeKind::Setup
        | CardChangeKind::AiSkillPrepared
        | CardChangeKind::ActionPhaseCompleted
        | CardChangeKind::PostActionRefillStarted
        | CardChangeKind::AssistActionQueued => Vec::new(),
        CardChangeKind::AiQueueRefreshed => Vec::new(),
        CardChangeKind::AiQueueSet
        | CardChangeKind::AiQueueHeadConsumed
        | CardChangeKind::AiCastRecorded
        | CardChangeKind::AiHandDealt
        | CardChangeKind::AiHandComposed
        | CardChangeKind::AiQueueSlotsCommitted
        | CardChangeKind::AiPlayedCardsSettled
        | CardChangeKind::AiHandRefilled => Vec::new(),
        CardChangeKind::TeamCardsSet => Vec::new(),
        CardChangeKind::OwnerSkillsReplaced | CardChangeKind::UpgradeSkillsReplaced => {
            let Some(entity) = changes.entity.as_ref() else {
                return Ok(Vec::new());
            };
            let owner_uid = entity.uid.unwrap_or_default();
            let team_type = entity.team_type.unwrap_or_default();
            let conversion = if changes.kind == CardChangeKind::UpgradeSkillsReplaced {
                SkillConversion::Upgrade
            } else {
                SkillConversion::ScopedReplacement
            };
            let mut effects = changes
                .before
                .iter()
                .zip(&changes.after)
                .enumerate()
                .filter(|(_, (before, after))| {
                    before.uid == Some(owner_uid)
                        && before.uid == after.uid
                        && before.skill_id != after.skill_id
                })
                .map(|(index, (_, after))| {
                    CardPacket::convert_owner_skill_card(
                        owner_uid,
                        index,
                        after.clone(),
                        team_type,
                        conversion,
                    )
                })
                .collect::<Vec<_>>();
            effects.push(EffectPacket::hero_upgrade(owner_uid, 0, entity.clone()));
            effects
        }
        CardChangeKind::AiOwnerRemoved => changes
            .owner_removal
            .map(|removal| EffectPacket::remove_entity_cards(removal.owner_uid, removal.team_type))
            .into_iter()
            .collect(),
        CardChangeKind::AiCardsInvalidated => changes
            .ai_invalidations
            .iter()
            .map(|invalidated| {
                CardPacket::card_invalid(
                    invalidated.card_index,
                    invalidated.team_type,
                    invalidated.config_effect,
                )
            })
            .collect(),
        CardChangeKind::HeroCardAppended => Vec::new(),
        CardChangeKind::InitialSovereignBoost => {
            let boost = changes
                .sovereign_boost
                .as_ref()
                .ok_or(ProjectionError::Card(changes.kind))?;
            sovereign::initial_boost(boost)
        }
        CardChangeKind::SovereignShifted => {
            let boost = changes
                .sovereign_boost
                .as_ref()
                .ok_or(ProjectionError::Card(changes.kind))?;
            sovereign::initial_boost(boost)
        }
        CardChangeKind::Moved => Vec::new(),
        CardChangeKind::SovereignUnlocked => {
            let change = changes
                .operation
                .clone()
                .ok_or(ProjectionError::Card(changes.kind))?;
            vec![CardPacket::from_change(change)]
        }
        CardChangeKind::HedoneUnlocked => {
            let change = changes
                .operation
                .clone()
                .ok_or(ProjectionError::Card(changes.kind))?;
            vec![CardPacket::from_change(change)]
        }
        CardChangeKind::SovereignCharged => {
            let change = changes
                .operation
                .clone()
                .ok_or(ProjectionError::Card(changes.kind))?;
            vec![CardPacket::from_change(change)]
        }
        CardChangeKind::Dissolved => changes
            .operation
            .clone()
            .map(CardPacket::from_change)
            .into_iter()
            .collect(),
        CardChangeKind::Composed if changes.origin == Some(CARD_PLAY_ORIGIN) => Vec::new(),
        CardChangeKind::Composed => (!changes.composed_owners.is_empty())
            .then(|| CardPacket::cards_compose(Vec::new()))
            .into_iter()
            .collect(),
        CardChangeKind::Played => Vec::new(),
        CardChangeKind::CastChannelRecorded
        | CardChangeKind::CastChannelResolved
        | CardChangeKind::CastChannelRemoved => Vec::new(),
        CardChangeKind::DeckTopRanksChanged => Vec::new(),
        CardChangeKind::HandRankChanged => {
            let entity = changes
                .entity
                .clone()
                .ok_or(ProjectionError::Card(changes.kind))?;
            let config_effect = changes
                .origin
                .map(|origin| match origin.domain {
                    crate::engine::skill::rule::RuleDomain::BuffAct => 0,
                    _ => origin.key.opcode,
                })
                .ok_or(ProjectionError::Card(changes.kind))?;
            changes
                .rank_results
                .iter()
                .filter_map(|result| match result {
                    crate::engine::manager::card::CardRankResult::Changed(change) => Some(
                        CardPacket::hand_rank_change(change, entity.clone(), config_effect),
                    ),
                    crate::engine::manager::card::CardRankResult::Failed(_) => None,
                })
                .collect()
        }
        CardChangeKind::AreaRedOrBlueStamped => {
            vec![CardPacket::to_card_area_red_or_blue(
                changes.area_cards.clone(),
            )]
        }
        CardChangeKind::QueuedRanksChanged => changes
            .rank_results
            .iter()
            .map(|result| match result {
                crate::engine::manager::card::CardRankResult::Changed(change) => {
                    CardPacket::play_around_rank_change(change)
                }
                crate::engine::manager::card::CardRankResult::Failed(failure) => {
                    CardPacket::play_around_rank_failure(failure)
                }
            })
            .collect(),
        CardChangeKind::PlayedRanksResolved => changes
            .rank_results
            .iter()
            .filter_map(|result| match result {
                crate::engine::manager::card::CardRankResult::Changed(change) => {
                    Some(CardPacket::play_around_rank_change(change))
                }
                crate::engine::manager::card::CardRankResult::Failed(_) => None,
            })
            .collect(),
        CardChangeKind::UseCardQueued => {
            let queued = changes
                .queued_use_card
                .as_ref()
                .expect("queued use-card changes retain their historical card");
            vec![CardPacket::add_use_card(queued)]
        }
        CardChangeKind::EnergyAllocated => {
            vec![CardPacket::allocate_card_energy(changes.after.clone(), 1)]
        }
        CardChangeKind::EnergyChanged => {
            CardPacket::change_card_energy(&changes.before, &changes.after, 1)
                .into_iter()
                .collect()
        }
        CardChangeKind::EnergyCleared => {
            vec![CardPacket::clear_card_energy(changes.after.clone(), 1)]
        }
        CardChangeKind::HandLimitChanged => {
            let (target_uid, limit) = changes
                .hand_limit
                .ok_or(ProjectionError::Card(changes.kind))?;
            let config_effect = changes
                .origin
                .map(|origin| origin.key.opcode)
                .ok_or(ProjectionError::Card(changes.kind))?;
            vec![EffectPacket::card_hand_limit(
                target_uid,
                limit,
                config_effect,
            )]
        }
        CardChangeKind::HandLimitCleared => Vec::new(),
        CardChangeKind::ConsumedForEffect => match changes.consumption_kind {
            Some(crate::engine::manager::card::CardConsumptionKind::PaperCircle) => {
                EffectPacket::paper_circle_card_remove(
                    changes
                        .consumed_owner_uid
                        .ok_or(ProjectionError::Card(changes.kind))?,
                    &changes.consumed_indices,
                )
            }
            Some(crate::engine::manager::card::CardConsumptionKind::Hedone) => {
                vec![EffectPacket::card_remove(
                    &changes.consumed_indices,
                    CardRemoval::Hedone,
                )]
            }
            _ => vec![EffectPacket::card_remove(
                &changes.consumed_indices,
                CardRemoval::Standard,
            )],
        },
        CardChangeKind::GeneratedAdded
        | CardChangeKind::OwnedGeneratedAdded
        | CardChangeKind::Skill3Added
        | CardChangeKind::TuningRemoved
        | CardChangeKind::DeviceCardDiscarded
        | CardChangeKind::DeviceDiscardCardAdded
        | CardChangeKind::UnreadyUltimateRemoved
        | CardChangeKind::TuningPrecastAdded
        | CardChangeKind::SovereignInserted => changes
            .operation
            .clone()
            .map(CardPacket::from_change)
            .into_iter()
            .collect(),
        CardChangeKind::HedoneAdded => {
            let operation = changes
                .operation
                .clone()
                .expect("Hedone card commits retain their exact operation");
            let crate::engine::manager::card::CardChange::HedoneAdd {
                card,
                index,
                team_type,
            } = operation.clone()
            else {
                panic!("Hedone card commits use HedoneAdd operations")
            };
            vec![
                CardPacket::from_change(operation),
                CardPacket::update_data(index, card, team_type),
            ]
        }
        CardChangeKind::UniversalAdded => {
            let config_effect = changes
                .origin
                .map(|origin| origin.key.opcode)
                .unwrap_or_default();
            changes
                .after
                .iter()
                .skip(changes.before.len())
                .filter_map(|card| card.skill_id)
                .map(|skill_id| CardPacket::universal_card(skill_id, config_effect))
                .collect()
        }
        CardChangeKind::RedealtKeepRanks => {
            vec![CardPacket::redeal_keep_ranks(
                changes
                    .after
                    .iter()
                    .chain(changes.team_cards.as_deref().unwrap_or_default())
                    .cloned()
                    .collect(),
                changes
                    .origin
                    .map(|origin| origin.key.opcode)
                    .unwrap_or_default(),
                redeal_layout,
            )]
        }
        CardChangeKind::GenericTemporaryAdded => {
            let operation = changes
                .operation
                .clone()
                .expect("generic temporary-card commits retain their exact operation");
            let crate::engine::manager::card::CardChange::SpCardAdd {
                target_uid,
                team_type,
                ..
            } = operation.clone()
            else {
                panic!("generic temporary-card commits use SpCardAdd operations")
            };
            let config_effect = changes
                .origin
                .map(|origin| origin.key.opcode)
                .expect("generic temporary-card commits retain their command origin");
            let mut added = CardPacket::from_change(operation);
            added.config_effect = Some(config_effect);
            let mut temporary = CardPacket::change_to_temp_card(
                target_uid,
                changes.after.len().to_string(),
                team_type,
            );
            temporary.config_effect = Some(config_effect);
            vec![added, temporary]
        }
        CardChangeKind::PrecastTemporaryAdded => changes
            .operation
            .clone()
            .map(CardPacket::from_change)
            .into_iter()
            .collect(),
        CardChangeKind::TemporaryAdded | CardChangeKind::TemporaryChanged => {
            let operation = changes
                .operation
                .clone()
                .expect("temporary-card commits retain their exact operation");
            let mut effects = vec![CardPacket::from_change(operation.clone())];
            if changes.kind == CardChangeKind::TemporaryAdded
                && let crate::engine::manager::card::CardChange::SpCardAdd {
                    target_uid,
                    team_type,
                    ..
                } = operation
            {
                effects.push(CardPacket::change_to_temp_card(
                    target_uid,
                    changes.after.len().to_string(),
                    team_type,
                ));
            }
            effects
        }
        CardChangeKind::HeroTemporaryAdded => {
            let card = changes
                .added
                .clone()
                .expect("hero temporary-card commits retain their added card");
            let operation = changes
                .operation
                .as_ref()
                .expect("hero temporary-card commits retain their exact operation");
            let crate::engine::manager::card::CardChange::SpCardAdd { team_type, .. } = operation
            else {
                panic!("hero temporary-card commits use SpCardAdd operations")
            };
            vec![CardPacket::hero_temp_card(card, *team_type)]
        }
        CardChangeKind::EnchantedTemporaryAdded => {
            let card = changes
                .added
                .clone()
                .expect("enchanted temporary-card commits retain their added card");
            let operation = changes
                .operation
                .clone()
                .expect("enchanted temporary-card commits retain their exact operation");
            let crate::engine::manager::card::CardChange::SpCardAdd {
                target_uid,
                team_type,
                ..
            } = operation
            else {
                panic!("enchanted temporary-card commits use SpCardAdd operations")
            };
            let index = changes.after.len().saturating_sub(1);
            vec![
                CardPacket::from_change(operation),
                CardPacket::change_to_temp_card(
                    target_uid,
                    changes.after.len().to_string(),
                    team_type,
                ),
                CardPacket::from_change(crate::engine::manager::card::CardChange::Enchant {
                    cards: vec![card],
                    indices: vec![index],
                    team_type,
                }),
            ]
        }
        CardChangeKind::ConfiguredSkill3Added => {
            let card = changes
                .added
                .clone()
                .expect("configured Skill 3 commits retain their added card");
            let operation = changes
                .operation
                .as_ref()
                .expect("configured Skill 3 commits retain their exact operation");
            let crate::engine::manager::card::CardChange::SpCardAdd { team_type, .. } = operation
            else {
                panic!("configured Skill 3 commits use SpCardAdd operations")
            };
            vec![CardPacket::configured_skill3_card(card, *team_type)]
        }
        CardChangeKind::Enchanted | CardChangeKind::EnchantDurationsAdvanced => changes
            .operation
            .clone()
            .map(CardPacket::from_change)
            .into_iter()
            .collect(),
        CardChangeKind::TemporaryExpired => (!changes.expired_indices.is_empty())
            .then(|| {
                let mut effect =
                    EffectPacket::card_remove(&changes.expired_indices, CardRemoval::Standard);
                let mut stored = changes
                    .stored_precasts
                    .iter()
                    .map(|(index, _)| index + 1)
                    .collect::<Vec<_>>();
                stored.sort_unstable();
                stored.dedup();
                let active_ids = if stored.is_empty() {
                    String::new()
                } else {
                    let positions = stored
                        .iter()
                        .map(usize::to_string)
                        .collect::<Vec<_>>()
                        .join(",");
                    format!("10034#{positions}")
                };
                effect.json_param =
                    Some(serde_json::json!({"buffActActiveIds": active_ids}).to_string());
                effect
            })
            .into_iter()
            .collect(),
        CardChangeKind::TemporaryPersisted => Vec::new(),
        CardChangeKind::StoredPrecastsReturned => changes
            .drawn
            .iter()
            .map(|card| {
                let mut effect =
                    CardPacket::add_hand_card(card.uid.unwrap_or_default(), card.clone());
                effect.reserve_id = Some(10034);
                effect
            })
            .collect(),
        CardChangeKind::Drawn => {
            let mut effects = vec![CardPacket::cards_push(changes.after.clone(), 1)];
            if let Some(crate::engine::manager::card::CardChange::DeckCount {
                deck_num,
                team_type,
            }) = &changes.operation
            {
                effects.push(CardPacket::card_deck_num(*deck_num, *team_type));
            }
            effects
        }
        CardChangeKind::OpeningDrawn => Vec::new(),
        CardChangeKind::DeckCardsDeleted | CardChangeKind::DrawPileRecycled => changes
            .operation
            .clone()
            .map(CardPacket::from_change)
            .into_iter()
            .collect(),
        CardChangeKind::CrystalAdded => changes
            .added
            .clone()
            .map(EffectPacket::crystal_add_card)
            .into_iter()
            .collect(),
        CardChangeKind::PrecastAdded => {
            let operation = changes
                .operation
                .clone()
                .ok_or(ProjectionError::Card(changes.kind))?;
            vec![CardPacket::from_change(operation)]
        }
        CardChangeKind::Refilled => Vec::new(),
        CardChangeKind::RefilledConverted => {
            let operation = changes
                .operation
                .clone()
                .ok_or(ProjectionError::Card(changes.kind))?;
            vec![CardPacket::from_change(operation)]
        }
        CardChangeKind::UltimateAvailabilityChanged => Vec::new(),
        CardChangeKind::PlayedInvalidated => changes
            .operation
            .clone()
            .map(CardPacket::from_change)
            .into_iter()
            .collect(),
    })
}

pub(super) fn project_snapshot(
    snapshot: &CardStateSnapshot,
    redeal_layout: FightVersion,
) -> Vec<ActEffect> {
    let mut effects = match redeal_layout {
        FightVersion::V6 => Vec::new(),
        FightVersion::V7 => {
            vec![CardPacket::redeal_hand_sync(snapshot.hand.clone())]
        }
    };
    effects.push(CardPacket::from_change(
        crate::engine::manager::card::CardChange::DeckCount {
            deck_num: snapshot.deck_num,
            team_type: snapshot.team_type,
        },
    ));
    effects
}
