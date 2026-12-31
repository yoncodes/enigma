use std::collections::HashMap;

const FIRST_SUMMON_UID: i64 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SummonApplyResult {
    pub target_uid: i64,
    pub summoned_id: i32,
    pub level: i32,
    pub uid: i64,
    pub from_uid: i64,
    pub delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SummonState {
    pub count: i32,
    pub level: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SummonInstance {
    uid: i64,
    level: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummonOperation {
    Add {
        target_uid: i64,
        count: i32,
        level: i32,
    },
    ChangeLevel {
        level: i32,
    },
    AddLevel {
        delta: i32,
    },
    Remove {
        level: i32,
        count: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SummonCommand {
    pub origin: crate::engine::skill::rule::CommandOrigin,
    pub owner_uid: i64,
    pub summoned_id: i32,
    pub operation: SummonOperation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SummonChanges {
    pub origin: crate::engine::skill::rule::CommandOrigin,
    pub owner_uid: i64,
    pub summoned_id: i32,
    pub before: Option<SummonState>,
    pub after: Option<SummonState>,
    pub target_uid: i64,
    pub operation: SummonOperation,
    pub applied: Vec<SummonApplyResult>,
}

impl SummonChanges {
    pub fn events(&self) -> Vec<crate::engine::event::payload::BattleEvent> {
        (!self.applied.is_empty() || self.before != self.after)
            .then_some(crate::engine::event::payload::BattleEvent::SummonChanged(
                crate::engine::event::payload::SummonChangeEvent {
                    origin: self.origin,
                    owner_uid: self.owner_uid,
                    summoned_id: self.summoned_id,
                    before_count: self.before.map(|state| state.count).unwrap_or_default(),
                    after_count: self.after.map(|state| state.count).unwrap_or_default(),
                    before_level: self.before.map(|state| state.level).unwrap_or_default(),
                    after_level: self.after.map(|state| state.level).unwrap_or_default(),
                },
            ))
            .into_iter()
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummonCommandError {
    InvalidCommand,
    MissingSummon,
}

#[derive(Debug, Clone)]
pub struct SummonManager {
    active: HashMap<(i64, i32), Vec<SummonInstance>>,
    next_uid: i64,
}

impl Default for SummonManager {
    fn default() -> Self {
        Self {
            active: HashMap::new(),
            next_uid: FIRST_SUMMON_UID,
        }
    }
}

impl SummonManager {
    pub fn get(&self, owner_uid: i64, summoned_id: i32) -> Option<SummonState> {
        let instances = self.active.get(&(owner_uid, summoned_id))?;
        (!instances.is_empty()).then(|| SummonState {
            count: instances.len() as i32,
            level: instances
                .iter()
                .map(|instance| instance.level)
                .max()
                .unwrap_or_default(),
        })
    }

    pub fn sync_entity(&self, entity: &mut sonettobuf::FightEntityInfo) {
        let Some(owner_uid) = entity.uid else {
            return;
        };
        let mut summons: Vec<sonettobuf::SummonedInfo> = self
            .active
            .iter()
            .filter(|&(&(uid, _), _)| uid == owner_uid)
            .flat_map(|(&(_, summoned_id), instances)| {
                instances
                    .iter()
                    .map(move |instance| sonettobuf::SummonedInfo {
                        summoned_id: Some(summoned_id),
                        level: Some(instance.level),
                        uid: Some(instance.uid),
                        from_uid: Some(owner_uid),
                    })
            })
            .collect();
        summons.sort_by_key(|info| info.uid.unwrap_or_default());
        entity.summoned_list = summons;
    }

    #[cfg(test)]
    pub(crate) fn execute_command(
        &mut self,
        command: SummonCommand,
    ) -> Result<SummonChanges, SummonCommandError> {
        self.execute_command_with_catalog(crate::catalog::BattleCatalog::try_global(), command)
    }

    // Level operations fan out over the instances present when the command commits.
    // A single cast can plant one species and then advance several different species.
    fn level_targets(
        &mut self,
        catalog: Option<crate::catalog::BattleCatalog>,
        owner_uid: i64,
        summoned_id: i32,
    ) -> Result<&mut [SummonInstance], SummonCommandError> {
        match self.active.get_mut(&(owner_uid, summoned_id)) {
            Some(instances) => Ok(instances.as_mut_slice()),
            None if catalog.is_some_and(|db| db.has_summoned(summoned_id)) => Ok(&mut []),
            None => Err(SummonCommandError::MissingSummon),
        }
    }

    pub(crate) fn execute_command_with_catalog(
        &mut self,
        catalog: Option<crate::catalog::BattleCatalog>,
        command: SummonCommand,
    ) -> Result<SummonChanges, SummonCommandError> {
        if command.owner_uid == 0 || command.summoned_id <= 0 {
            return Err(SummonCommandError::InvalidCommand);
        }
        let before = self.get(command.owner_uid, command.summoned_id);
        let max_level = catalog
            .map(|catalog| catalog.summoned_max_level(command.summoned_id))
            .unwrap_or(i32::MAX);
        let (target_uid, applied) = match command.operation {
            SummonOperation::Add {
                target_uid,
                count,
                level,
            } => {
                if count <= 0 {
                    return Err(SummonCommandError::InvalidCommand);
                }
                let applied = self.add_with_limit(
                    command.owner_uid,
                    target_uid,
                    command.summoned_id,
                    count,
                    level.clamp(1, max_level),
                    catalog,
                );
                (target_uid, applied)
            }
            SummonOperation::ChangeLevel { level } => {
                let target_level = level.clamp(0, max_level);
                let instances =
                    self.level_targets(catalog, command.owner_uid, command.summoned_id)?;
                let mut applied = Vec::new();
                for instance in instances.iter_mut() {
                    let delta = target_level - instance.level;
                    if delta != 0 {
                        instance.level = target_level;
                        applied.push(SummonApplyResult {
                            target_uid: command.owner_uid,
                            summoned_id: command.summoned_id,
                            level: target_level,
                            uid: instance.uid,
                            from_uid: command.owner_uid,
                            delta,
                        });
                    }
                }
                (command.owner_uid, applied)
            }
            SummonOperation::AddLevel { delta } => {
                if delta == 0 {
                    return Err(SummonCommandError::InvalidCommand);
                }
                let instances =
                    self.level_targets(catalog, command.owner_uid, command.summoned_id)?;
                let mut applied = Vec::new();
                for instance in instances.iter_mut() {
                    let next = instance.level.saturating_add(delta).clamp(0, max_level);
                    let applied_delta = next - instance.level;
                    if applied_delta != 0 {
                        instance.level = next;
                        applied.push(SummonApplyResult {
                            target_uid: command.owner_uid,
                            summoned_id: command.summoned_id,
                            level: next,
                            uid: instance.uid,
                            from_uid: command.owner_uid,
                            delta: applied_delta,
                        });
                    }
                }
                (command.owner_uid, applied)
            }
            SummonOperation::Remove { level, count } => {
                let removed =
                    self.remove_matching(command.owner_uid, command.summoned_id, level, count);
                if removed.is_empty() {
                    return Err(SummonCommandError::MissingSummon);
                }
                (command.owner_uid, removed)
            }
        };
        Ok(SummonChanges {
            origin: command.origin,
            owner_uid: command.owner_uid,
            summoned_id: command.summoned_id,
            before,
            after: self.get(command.owner_uid, command.summoned_id),
            target_uid,
            operation: command.operation,
            applied,
        })
    }

    pub fn active_unique_skills(&self, game_data: &config::GameDB) -> Vec<(i64, i32)> {
        self.skill_owners(|summoned_id| {
            crate::catalog::summoned_unique_skills(game_data, summoned_id)
        })
    }

    pub(crate) fn skill_owners(&self, mut skills: impl FnMut(i32) -> Vec<i32>) -> Vec<(i64, i32)> {
        // Equal lanes share a priority. Break ties by the same committed UID order as sync_entity.
        let mut active = self.active.iter().collect::<Vec<_>>();
        active.sort_by_key(|((owner_uid, summoned_id), instances)| {
            (
                *owner_uid,
                -summoned_lane(*summoned_id),
                instances.first().map(|instance| instance.uid),
            )
        });
        active
            .into_iter()
            .flat_map(|(&(owner_uid, summoned_id), _)| {
                skills(summoned_id)
                    .into_iter()
                    .map(move |skill_id| (owner_uid, skill_id))
            })
            .collect()
    }

    pub fn count(&self, owner_uid: i64, summoned_id: i32, required_level: i32) -> i32 {
        self.active
            .get(&(owner_uid, summoned_id))
            .map(|instances| {
                instances
                    .iter()
                    .filter(|instance| required_level <= 0 || instance.level == required_level)
                    .count() as i32
            })
            .unwrap_or_default()
    }

    pub fn total(&self, owner_uid: i64, required_level: i32) -> i32 {
        self.active
            .iter()
            .filter(|((uid, _), _)| *uid == owner_uid)
            .flat_map(|(_, instances)| instances.iter())
            .filter(|instance| required_level <= 0 || instance.level == required_level)
            .count() as i32
    }

    fn allocate_uid(&mut self) -> i64 {
        let uid = self.next_uid;
        self.next_uid += 1;
        uid
    }

    fn add_with_limit(
        &mut self,
        source_uid: i64,
        target_uid: i64,
        summoned_id: i32,
        count: i32,
        level: i32,
        catalog: Option<crate::catalog::BattleCatalog>,
    ) -> Vec<SummonApplyResult> {
        if source_uid == 0 || summoned_id == 0 || count <= 0 {
            return Vec::new();
        }
        // Species in one configured group share planting slots for this owner.
        // A different species still keeps its own instances, levels and triggers.
        let max_count = catalog.map_or(1, |db| db.summoned_max_count(summoned_id));
        let group_of = |id| catalog?.summoned_group(id);
        let key = (source_uid, summoned_id);
        let existing = match group_of(summoned_id) {
            Some(group) => self
                .active
                .iter()
                .filter(|&(&(owner, id), _)| owner == source_uid && group_of(id) == Some(group))
                .map(|(_, instances)| instances.len())
                .sum(),
            None => self.active.get(&key).map(Vec::len).unwrap_or_default(),
        };
        let to_add = (max_count as usize)
            .saturating_sub(existing)
            .min(count as usize);
        if to_add == 0 {
            return Vec::new();
        }
        let level = level.max(1);
        let mut added = Vec::with_capacity(to_add);
        for _ in 0..to_add {
            let uid = self.allocate_uid();
            self.active
                .entry(key)
                .or_default()
                .push(SummonInstance { uid, level });
            added.push(SummonApplyResult {
                target_uid,
                summoned_id,
                level,
                uid,
                from_uid: source_uid,
                delta: 0,
            });
        }
        added
    }

    fn remove_matching(
        &mut self,
        source_uid: i64,
        summoned_id: i32,
        required_level: i32,
        count: i32,
    ) -> Vec<SummonApplyResult> {
        let key = (source_uid, summoned_id);
        let Some(instances) = self.active.get_mut(&key) else {
            return Vec::new();
        };
        let limit = if count <= 0 {
            usize::MAX
        } else {
            count as usize
        };
        let mut removed = Vec::new();
        let mut retained = Vec::with_capacity(instances.len());
        for instance in instances.drain(..) {
            if removed.len() < limit && (required_level <= 0 || instance.level == required_level) {
                removed.push(SummonApplyResult {
                    target_uid: source_uid,
                    summoned_id,
                    level: instance.level,
                    uid: instance.uid,
                    from_uid: source_uid,
                    delta: 0,
                });
            } else {
                retained.push(instance);
            }
        }
        if retained.is_empty() {
            self.active.remove(&key);
        } else {
            *instances = retained;
        }
        removed
    }

    #[cfg(test)]
    pub fn add(
        &mut self,
        source_uid: i64,
        target_uid: i64,
        summoned_id: i32,
        count: i32,
        level: i32,
    ) -> Vec<SummonApplyResult> {
        self.add_with_limit(
            source_uid,
            target_uid,
            summoned_id,
            count,
            level,
            crate::catalog::BattleCatalog::try_global(),
        )
    }

    #[cfg(test)]
    pub fn change_level(
        &mut self,
        source_uid: i64,
        summoned_id: i32,
        level: i32,
    ) -> Option<SummonApplyResult> {
        let max_level = crate::catalog::BattleCatalog::try_global()
            .map(|catalog| catalog.summoned_max_level(summoned_id))
            .unwrap_or(i32::MAX);
        let target_level = level.clamp(0, max_level);
        let instance = self
            .active
            .get_mut(&(source_uid, summoned_id))?
            .first_mut()?;
        let delta = target_level - instance.level;
        instance.level = target_level;
        Some(SummonApplyResult {
            target_uid: source_uid,
            summoned_id,
            level: target_level,
            uid: instance.uid,
            from_uid: source_uid,
            delta,
        })
    }

    #[cfg(test)]
    pub fn add_level(
        &mut self,
        source_uid: i64,
        summoned_id: i32,
        delta: i32,
    ) -> Option<SummonApplyResult> {
        if delta == 0 {
            return None;
        }
        let max_level = crate::catalog::BattleCatalog::try_global()
            .map(|catalog| catalog.summoned_max_level(summoned_id))
            .unwrap_or(i32::MAX);
        let instance = self
            .active
            .get_mut(&(source_uid, summoned_id))?
            .first_mut()?;
        let next = instance.level.saturating_add(delta).clamp(0, max_level);
        let applied_delta = next - instance.level;
        instance.level = next;
        Some(SummonApplyResult {
            target_uid: source_uid,
            summoned_id,
            level: next,
            uid: instance.uid,
            from_uid: source_uid,
            delta: applied_delta,
        })
    }

    #[cfg(test)]
    pub fn remove(&mut self, source_uid: i64, summoned_id: i32, count: i32) -> bool {
        !self
            .remove_matching(source_uid, summoned_id, 0, count)
            .is_empty()
    }
}

pub fn summoned_lane(model_id: i32) -> i32 {
    if model_id > 0 {
        model_id / 10 % 10 + 1
    } else {
        0
    }
}

#[cfg(test)]
mod tests;
