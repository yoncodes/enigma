use crate::engine::event::payload::{BattleEvent, TransformEntry};
use crate::engine::manager::{
    BattleManagers,
    card::{CardChanges, CardCommand, CardCommandError, CardInvalidateAiOwner},
    entity::{EntityChanges, EntityCommand, EntityCommandError, EntityOperation},
    toughness::{ToughnessReset, ToughnessState},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformCleanup {
    OnStateReset,
    ClearSelfCards,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterChangeCommand {
    pub entity: EntityCommand,
    pub cleanup: TransformCleanup,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MonsterChangeChanges {
    pub entity: EntityChanges,
    pub toughness: Option<ToughnessReset>,
    pub cards: Option<CardChanges>,
    pub(crate) pending_cleanup: Option<MonsterChangeCleanup>,
}

impl MonsterChangeChanges {
    pub(crate) fn event(&self) -> BattleEvent {
        BattleEvent::EntityTransformed {
            target_uid: self.entity.target_uid,
            entry: if self.pending_cleanup.is_some() {
                TransformEntry::WithinTransform
            } else {
                TransformEntry::Sibling
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonsterChangeCleanup {
    cards: CardInvalidateAiOwner,
    toughness_before: Option<ToughnessState>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MonsterChangeCleanupChanges {
    pub toughness: ToughnessReset,
    pub cards: Option<CardChanges>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonsterChangeError {
    InvalidCommand,
    Entity(EntityCommandError),
    Card(CardCommandError),
}

impl From<EntityCommandError> for MonsterChangeError {
    fn from(value: EntityCommandError) -> Self {
        Self::Entity(value)
    }
}

impl From<CardCommandError> for MonsterChangeError {
    fn from(value: CardCommandError) -> Self {
        Self::Card(value)
    }
}

pub(crate) fn execute(
    managers: &mut BattleManagers,
    command: MonsterChangeCommand,
) -> Result<MonsterChangeChanges, MonsterChangeError> {
    let EntityOperation::Transform { .. } = command.entity.operation else {
        return Err(MonsterChangeError::InvalidCommand);
    };
    let target_uid = command.entity.target_uid;
    let team_type = managers
        .entity
        .team_type(target_uid)
        .ok_or(MonsterChangeError::InvalidCommand)?;
    let clears_cards = command.entity.operation.resets_state()
        || command.cleanup == TransformCleanup::ClearSelfCards;
    let cleanup = if clears_cards {
        if target_uid == 0 || team_type == 0 {
            return Err(MonsterChangeError::InvalidCommand);
        }
        Some(MonsterChangeCleanup {
            cards: CardInvalidateAiOwner {
                origin: command.entity.origin,
                owner_uid: target_uid,
                team_type,
            },
            toughness_before: managers.toughness.get(target_uid),
        })
    } else {
        None
    };
    let mut changes = MonsterChangeChanges {
        entity: managers.execute_entity(command.entity)?,
        toughness: None,
        cards: None,
        pending_cleanup: None,
    };
    if let Some(cleanup) = cleanup {
        match command.cleanup {
            TransformCleanup::OnStateReset => {
                let settled = execute_cleanup(managers, cleanup)?;
                changes.toughness = Some(settled.toughness);
                changes.cards = settled.cards;
            }
            TransformCleanup::ClearSelfCards => changes.pending_cleanup = Some(cleanup),
        }
    }
    Ok(changes)
}

pub(crate) fn execute_cleanup(
    managers: &mut BattleManagers,
    cleanup: MonsterChangeCleanup,
) -> Result<MonsterChangeCleanupChanges, MonsterChangeError> {
    let toughness = managers
        .toughness
        .settle_transform_reset(cleanup.cards.owner_uid, cleanup.toughness_before);
    let cards = managers.execute_card(CardCommand::InvalidateAiOwner(cleanup.cards))?;
    Ok(MonsterChangeCleanupChanges {
        toughness,
        cards: (!cards.ai_invalidations.is_empty()).then_some(cards),
    })
}

#[cfg(test)]
#[path = "monster_change/tests.rs"]
mod tests;
