use std::collections::{BTreeMap, HashMap};

use sonettobuf::{Fight, FightClue, FightClueAreaInfo, FightCluePosition};

use crate::engine::{runtime::determinism::RoundDeterminism, skill::rule::CommandOrigin};

pub const MAX_CLUES_PER_POSITION: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClueEntry {
    pub uid: i32,
    pub entity_uid: i64,
    pub clue_id: i32,
}

impl ClueEntry {
    pub fn to_wire(self) -> FightClue {
        FightClue {
            uid: Some(self.uid),
            entity_uid: Some(self.entity_uid),
            clue_id: Some(self.clue_id),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClueCommand {
    Add {
        origin: CommandOrigin,
        team_type: i32,
        entity_uid: i64,
        clue_id: i32,
        current_position: i32,
        max_position: i32,
        count: i32,
    },
    ToPower {
        origin: CommandOrigin,
        source_uid: i64,
        team_type: i32,
        entity_uid: i64,
        position: i32,
        power_per_clue: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClueChange {
    Added {
        team_type: i32,
        position: i32,
        clues: Vec<ClueEntry>,
    },
    Removed {
        team_type: i32,
        position: i32,
        clues: Vec<ClueEntry>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClueChanges {
    pub origin: CommandOrigin,
    pub operations: Vec<ClueChange>,
}

#[derive(Debug, Clone, Default)]
pub struct ClueManager {
    teams: HashMap<i32, BTreeMap<i32, Vec<ClueEntry>>>,
    next_uid: i32,
}

impl ClueManager {
    pub fn seed(&mut self, fight: &Fight) {
        self.teams.clear();
        let mut max_uid: Option<i32> = None;
        for (team_type, team) in [(1, fight.attacker.as_ref()), (2, fight.defender.as_ref())] {
            let Some(area) = team.and_then(|team| team.clue_area.as_ref()) else {
                continue;
            };
            let positions = self.teams.entry(team_type).or_default();
            for slot in &area.clue_positions {
                let Some(position) = slot.position.filter(|&pos| pos > 0) else {
                    continue;
                };
                let entries = slot
                    .clues
                    .iter()
                    .filter_map(|clue| {
                        let uid = clue.uid.unwrap_or_default();
                        max_uid = Some(max_uid.map_or(uid, |prev| prev.max(uid)));
                        Some(ClueEntry {
                            uid,
                            entity_uid: clue.entity_uid?,
                            clue_id: clue.clue_id?,
                        })
                    })
                    .collect::<Vec<_>>();
                if !entries.is_empty() {
                    positions.insert(position, entries);
                }
            }
        }
        self.next_uid = max_uid.map_or(0, |uid| uid.saturating_add(1));
    }

    pub fn wire_info(&self, team_type: i32) -> Option<FightClueAreaInfo> {
        let positions = self.teams.get(&team_type)?;
        let clue_positions = positions
            .iter()
            .filter(|(_, clues)| !clues.is_empty())
            .map(|(&position, clues)| FightCluePosition {
                position: Some(position),
                clues: clues.iter().copied().map(ClueEntry::to_wire).collect(),
            })
            .collect::<Vec<_>>();
        (!clue_positions.is_empty()).then_some(FightClueAreaInfo { clue_positions })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_clues(
        &mut self,
        origin: CommandOrigin,
        team_type: i32,
        entity_uid: i64,
        clue_id: i32,
        current_position: i32,
        max_position: i32,
        count: i32,
        determinism: &mut RoundDeterminism,
    ) -> ClueChanges {
        let mut operations = Vec::new();
        let slot_limit = max_position.max(4);
        let team = self.teams.entry(team_type).or_default();
        for _ in 0..count.max(0) {
            let candidates = (1..=slot_limit)
                .filter(|&pos| {
                    pos != current_position
                        && team.get(&pos).map_or(0, Vec::len) < MAX_CLUES_PER_POSITION
                })
                .collect::<Vec<_>>();
            if candidates.is_empty() {
                break;
            }
            let position = determinism
                .take_clue_position(team_type, entity_uid, clue_id, &candidates)
                .or_else(|| {
                    determinism
                        .lua_random_index(candidates.len())
                        .and_then(|index| candidates.get(index).copied())
                })
                .unwrap_or(candidates[0]);
            let uid = self.next_uid;
            self.next_uid = self.next_uid.saturating_add(1);
            let entry = ClueEntry {
                uid,
                entity_uid,
                clue_id,
            };
            team.entry(position).or_default().push(entry);
            operations.push(ClueChange::Added {
                team_type,
                position,
                clues: vec![entry],
            });
        }
        ClueChanges { origin, operations }
    }

    pub fn remove_at_position(
        &mut self,
        origin: CommandOrigin,
        team_type: i32,
        position: i32,
    ) -> (ClueChanges, usize) {
        let removed = self
            .teams
            .get_mut(&team_type)
            .and_then(|team| team.remove(&position))
            .unwrap_or_default();
        let count = removed.len();
        let operations = if removed.is_empty() {
            Vec::new()
        } else {
            vec![ClueChange::Removed {
                team_type,
                position,
                clues: removed,
            }]
        };
        (ClueChanges { origin, operations }, count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        manager::ex_point::{ExPointKind, parse_unique_skill_point},
        skill::rule::{DefinitionKey, RuleDomain},
    };

    #[test]
    fn clue_ex_point_kind_round_trips_wire_five() {
        assert_eq!(ExPointKind::Clue.as_wire(), 5);
        assert_eq!(ExPointKind::from_wire(5), ExPointKind::Clue);
        assert_eq!(
            parse_unique_skill_point("5#6").unwrap(),
            (ExPointKind::Clue, 6)
        );
    }

    #[test]
    fn clue_manager_respects_replay_position_cap_and_removal() {
        let mut manager = ClueManager::default();
        let mut determinism = RoundDeterminism::default();
        determinism.replace_clue_positions([(1, 10, 303201, 4)]);
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(60346, "AddClue"),
        };

        let added = manager.add_clues(origin, 1, 10, 303201, 1, 4, 1, &mut determinism);
        assert_eq!(
            added.operations,
            vec![ClueChange::Added {
                team_type: 1,
                position: 4,
                clues: vec![ClueEntry {
                    uid: 0,
                    entity_uid: 10,
                    clue_id: 303201,
                }],
            }]
        );
        assert!(manager.wire_info(1).is_some());

        let (removed, count) = manager.remove_at_position(origin, 1, 4);
        assert_eq!(count, 1);
        assert_eq!(removed.operations.len(), 1);
        assert!(manager.wire_info(1).is_none());

        // Subsequent additions continue allocating monotonic 0-based UIDs even after removals.
        determinism.replace_clue_positions([(1, 10, 303201, 2), (1, 10, 303201, 3)]);
        let second = manager.add_clues(origin, 1, 10, 303201, 1, 4, 2, &mut determinism);
        assert_eq!(
            second.operations,
            vec![
                ClueChange::Added {
                    team_type: 1,
                    position: 2,
                    clues: vec![ClueEntry {
                        uid: 1,
                        entity_uid: 10,
                        clue_id: 303201,
                    }],
                },
                ClueChange::Added {
                    team_type: 1,
                    position: 3,
                    clues: vec![ClueEntry {
                        uid: 2,
                        entity_uid: 10,
                        clue_id: 303201,
                    }],
                },
            ]
        );
    }
}
