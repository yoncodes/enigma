use crate::engine::{manager::hp::HpManager, skill::rule::CommandOrigin};

use super::{EntityManager, RosterLane, SPECIAL_POSITION};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveFrontCommand {
    pub origin: CommandOrigin,
    pub target_uid: i64,
    pub distance: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionChange {
    pub uid: i64,
    pub before: i32,
    pub after: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveFrontChanges {
    pub origin: CommandOrigin,
    pub target: PositionChange,
    pub displaced: Vec<PositionChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveFrontError {
    InvalidCommand,
    MissingTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveBackCommand {
    pub origin: CommandOrigin,
    pub target_uid: i64,
    pub distance: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveBackChanges {
    pub origin: CommandOrigin,
    pub target: PositionChange,
    pub displaced: Vec<PositionChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveBackError {
    InvalidCommand,
    MissingTarget,
    InvalidTarget,
}

impl EntityManager {
    pub(crate) fn execute_move_back(
        &mut self,
        command: MoveBackCommand,
        hp: &HpManager,
    ) -> Result<Option<MoveBackChanges>, MoveBackError> {
        if command.distance <= 0 {
            return Err(MoveBackError::InvalidCommand);
        }
        let uid = command.target_uid;
        let team = self.team_type(uid).ok_or(MoveBackError::MissingTarget)?;
        if !self.is_main_combatant(uid) || hp.current(uid) <= 0 {
            return Err(MoveBackError::InvalidTarget);
        }
        let before = self.identities[&uid]
            .position
            .expect("main combatant has a position");
        let mut behind = self
            .alive_combatants(team, hp)
            .into_iter()
            .filter_map(|ally| {
                let position = self.identities[&ally].position?;
                (position > before).then_some((position, ally))
            })
            .collect::<Vec<_>>();
        behind.sort_unstable();
        let take = (command.distance as usize).min(behind.len());
        if take == 0 {
            return Ok(None);
        }

        let shifted = &behind[..take];
        let after = shifted[take - 1].0;
        let mut displaced = Vec::with_capacity(take);
        let mut prev_pos = before;
        for &(pos, ally) in shifted {
            displaced.push(PositionChange {
                uid: ally,
                before: pos,
                after: prev_pos,
            });
            prev_pos = pos;
        }

        for change in &displaced {
            self.identities
                .get_mut(&change.uid)
                .expect("living ally exists")
                .position = Some(change.after);
        }
        self.identities
            .get_mut(&uid)
            .expect("main combatant exists")
            .position = Some(after);
        let mut moved_uids = Vec::with_capacity(displaced.len() + 1);
        moved_uids.push(uid);
        moved_uids.extend(displaced.iter().map(|change| change.uid));
        self.sync_order_by_position(&moved_uids);
        Ok(Some(MoveBackChanges {
            origin: command.origin,
            target: PositionChange { uid, before, after },
            displaced,
        }))
    }

    pub(crate) fn execute_move_front(
        &mut self,
        command: MoveFrontCommand,
    ) -> Result<Option<MoveFrontChanges>, MoveFrontError> {
        if command.distance <= 0 {
            return Err(MoveFrontError::InvalidCommand);
        }
        let target = self
            .identities
            .get(&command.target_uid)
            .ok_or(MoveFrontError::MissingTarget)?;
        let team = self
            .teams
            .get(&command.target_uid)
            .copied()
            .ok_or(MoveFrontError::MissingTarget)?;
        let before = target.position.ok_or(MoveFrontError::InvalidCommand)?;
        if self.roster_lanes.get(&command.target_uid) != Some(&RosterLane::Main)
            || !(1..SPECIAL_POSITION).contains(&before)
        {
            return Err(MoveFrontError::InvalidCommand);
        }

        let after = before.saturating_sub(command.distance).max(1);
        if after == before {
            return Ok(None);
        }
        let mut displaced = self
            .identities
            .iter()
            .filter_map(|(&uid, entity)| {
                let position = entity.position?;
                (uid != command.target_uid
                    && self.teams.get(&uid) == Some(&team)
                    && self.roster_lanes.get(&uid) == Some(&RosterLane::Main)
                    && (after..before).contains(&position))
                .then_some(PositionChange {
                    uid,
                    before: position,
                    after: position + 1,
                })
            })
            .collect::<Vec<_>>();
        displaced.sort_by_key(|change| (std::cmp::Reverse(change.before), change.uid));

        for change in &displaced {
            self.identities
                .get_mut(&change.uid)
                .expect("position owner collected an existing entity")
                .position = Some(change.after);
        }
        self.identities
            .get_mut(&command.target_uid)
            .expect("position owner validated the target")
            .position = Some(after);
        if !displaced.is_empty() {
            let mut moved_uids = Vec::with_capacity(displaced.len() + 1);
            moved_uids.push(command.target_uid);
            moved_uids.extend(displaced.iter().map(|change| change.uid));
            self.sync_order_by_position(&moved_uids);
        }

        Ok(Some(MoveFrontChanges {
            origin: command.origin,
            target: PositionChange {
                uid: command.target_uid,
                before,
                after,
            },
            displaced,
        }))
    }

    fn sync_order_by_position(&mut self, moved_uids: &[i64]) {
        let mut slots = Vec::with_capacity(moved_uids.len());
        let mut ordered = Vec::with_capacity(moved_uids.len());
        for (index, &uid) in self.order.iter().enumerate() {
            if moved_uids.contains(&uid) {
                slots.push(index);
                ordered.push(uid);
            }
        }
        ordered.sort_by_key(|uid| {
            (
                self.identities
                    .get(uid)
                    .and_then(|entity| entity.position)
                    .unwrap_or(i32::MAX),
                *uid,
            )
        });
        for (slot, uid) in slots.into_iter().zip(ordered) {
            self.order[slot] = uid;
        }
    }
}
