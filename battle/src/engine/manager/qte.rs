use std::collections::HashMap;

use sonettobuf::{Fight, FightQteInfo};

use crate::{catalog::BattleCatalog, engine::skill::rule::CommandOrigin};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamQteState {
    pub max: i32,
    pub threshold: i32,
    pub real_max: i32,
    pub status: i32,
    pub active_pips: Vec<i32>,
    pub overflow_pips: Vec<i32>,
    pub total_hurt: i32,
    pub action_count: i32,
}

impl TeamQteState {
    pub fn from_catalog(catalog: BattleCatalog) -> Self {
        let const_value = |id: i32, default: i32| {
            catalog
                .game_data()
                .fight_qte_const
                .get(id)
                .and_then(|row| row.value.trim().parse::<i32>().ok())
                .filter(|&value| value > 0)
                .unwrap_or(default)
        };
        Self {
            max: const_value(1, 10),
            threshold: const_value(2, 6),
            real_max: const_value(3, 15),
            status: 0,
            active_pips: Vec::new(),
            overflow_pips: Vec::new(),
            total_hurt: 0,
            action_count: 0,
        }
    }

    pub fn from_wire(catalog: BattleCatalog, info: &FightQteInfo) -> Self {
        let mut state = Self::from_catalog(catalog);
        if let Some(max) = info.max
            && max > 0
        {
            state.max = max;
        }
        if let Some(threshold) = info.threshold
            && threshold > 0
        {
            state.threshold = threshold;
        }
        if let Some(real_max) = info.real_max
            && real_max > 0
        {
            state.real_max = real_max;
        }
        state.status = info.status.unwrap_or(0);
        state.active_pips = info.r#type.clone();
        state
    }

    pub fn wire_info(&self) -> FightQteInfo {
        FightQteInfo {
            max: Some(self.max),
            r#type: self.active_pips.clone(),
            threshold: Some(self.threshold),
            status: Some(self.status),
            real_max: Some(self.real_max),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QteError {
    MissingTeamState(i32),
    InvalidStatus {
        team_type: i32,
        expected: i32,
        actual: i32,
    },
    InsufficientEnergy {
        team_type: i32,
        energy_type: i32,
        needed: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QteCommand {
    Create {
        origin: CommandOrigin,
        team_type: i32,
    },
    AddEnergy {
        origin: CommandOrigin,
        team_type: i32,
        energy_type: i32,
        count: i32,
    },
    EnterRound {
        origin: CommandOrigin,
        team_type: i32,
    },
    SpendEnergy {
        origin: CommandOrigin,
        team_type: i32,
        energy_type: i32,
        count: i32,
    },
    RecordDamage {
        origin: CommandOrigin,
        team_type: i32,
        delta: i32,
    },
    EnterFinisher {
        origin: CommandOrigin,
        team_type: i32,
    },
    ExitRound {
        origin: CommandOrigin,
        team_type: i32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QteChangeKind {
    Create,
    Update,
    RoundChange { status: i32 },
    TotalDamage { total_hurt: i32 },
    ExitRound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QteChange {
    pub origin: CommandOrigin,
    pub team_type: i32,
    pub kind: QteChangeKind,
    pub info: Option<FightQteInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct QteManager {
    catalog: Option<BattleCatalog>,
    teams: HashMap<i32, TeamQteState>,
}

impl QteManager {
    pub fn seed_with_catalog(&mut self, catalog: BattleCatalog, fight: &Fight) {
        self.catalog = Some(catalog);
        self.teams.clear();
        for (team_type, team) in [(1, &fight.attacker), (2, &fight.defender)] {
            if let Some(info) = team.as_ref().and_then(|team| team.qte_info.as_ref()) {
                self.teams
                    .insert(team_type, TeamQteState::from_wire(catalog, info));
            }
        }
    }

    pub fn wire_info(&self, team_type: i32) -> Option<FightQteInfo> {
        self.teams.get(&team_type).map(TeamQteState::wire_info)
    }

    pub fn is_active(&self) -> bool {
        self.teams.values().any(|state| state.status != 0)
    }

    pub fn status(&self, team_type: i32) -> i32 {
        self.teams
            .get(&team_type)
            .map(|state| state.status)
            .unwrap_or_default()
    }

    pub fn action_count(&self, team_type: i32) -> i32 {
        self.teams
            .get(&team_type)
            .map(|state| state.action_count)
            .unwrap_or_default()
    }

    pub fn total_hurt(&self, team_type: i32) -> i32 {
        self.teams
            .get(&team_type)
            .map(|state| state.total_hurt)
            .unwrap_or_default()
    }

    pub fn can_enter_round(&self, team_type: i32) -> bool {
        self.teams.get(&team_type).is_some_and(|state| {
            state.status == 0 && state.active_pips.len() >= state.threshold.max(0) as usize
        })
    }

    pub fn is_full(&self, team_type: i32) -> bool {
        self.teams.get(&team_type).is_some_and(|state| {
            state.status == 0
                && state.active_pips.len() >= state.max.max(0) as usize
                && state.active_pips.len() >= state.threshold.max(0) as usize
        })
    }

    pub fn has_pips(&self, team_type: i32, energy_type: i32, count: usize) -> bool {
        self.teams.get(&team_type).is_some_and(|state| {
            state
                .active_pips
                .iter()
                .filter(|&&pip| pip == energy_type)
                .count()
                >= count
        })
    }

    pub fn active_pip_count(&self, team_type: i32) -> usize {
        self.teams
            .get(&team_type)
            .map(|state| state.active_pips.len())
            .unwrap_or_default()
    }

    pub fn increment_action_count(&mut self, team_type: i32) {
        if let Some(state) = self.teams.get_mut(&team_type) {
            state.action_count = state.action_count.saturating_add(1);
        }
    }

    pub fn execute(&mut self, command: QteCommand) -> Result<Option<QteChange>, QteError> {
        let catalog = self
            .catalog
            .unwrap_or_else(|| BattleCatalog::new(config::configs::get()));
        match command {
            QteCommand::Create { origin, team_type } => {
                if self.teams.contains_key(&team_type) {
                    return Ok(None);
                }
                let state = TeamQteState::from_catalog(catalog);
                let info = state.wire_info();
                self.teams.insert(team_type, state);
                Ok(Some(QteChange {
                    origin,
                    team_type,
                    kind: QteChangeKind::Create,
                    info: Some(info),
                }))
            }
            QteCommand::AddEnergy {
                origin,
                team_type,
                energy_type,
                count,
            } => {
                let Some(state) = self.teams.get_mut(&team_type) else {
                    return Ok(None);
                };
                if count <= 0 || energy_type <= 0 {
                    return Ok(None);
                }
                if state.status == 0 {
                    let cap = state.real_max.max(0) as usize;
                    for _ in 0..count {
                        if state.active_pips.len() >= cap {
                            break;
                        }
                        state.active_pips.push(energy_type);
                    }
                } else {
                    let overflow_cap = state.real_max.saturating_sub(state.max).max(0) as usize;
                    for _ in 0..count {
                        if state.overflow_pips.len() >= overflow_cap {
                            break;
                        }
                        state.overflow_pips.push(energy_type);
                    }
                }
                let info = state.wire_info();
                Ok(Some(QteChange {
                    origin,
                    team_type,
                    kind: QteChangeKind::Update,
                    info: Some(info),
                }))
            }
            QteCommand::EnterRound { origin, team_type } => {
                let state = self
                    .teams
                    .get_mut(&team_type)
                    .ok_or(QteError::MissingTeamState(team_type))?;
                if state.status != 0 {
                    return Err(QteError::InvalidStatus {
                        team_type,
                        expected: 0,
                        actual: state.status,
                    });
                }
                let max_active = state.max.max(0) as usize;
                if state.active_pips.len() > max_active {
                    state.overflow_pips = state.active_pips.split_off(max_active);
                } else {
                    state.overflow_pips.clear();
                }
                state.status = 1;
                state.total_hurt = 0;
                state.action_count = 0;
                let info = state.wire_info();
                Ok(Some(QteChange {
                    origin,
                    team_type,
                    kind: QteChangeKind::RoundChange { status: 1 },
                    info: Some(info),
                }))
            }
            QteCommand::SpendEnergy {
                origin,
                team_type,
                energy_type,
                count,
            } => {
                let state = self
                    .teams
                    .get_mut(&team_type)
                    .ok_or(QteError::MissingTeamState(team_type))?;
                if count > 0 {
                    for _ in 0..count {
                        let Some(pos) = state
                            .active_pips
                            .iter()
                            .rposition(|&pip| pip == energy_type)
                        else {
                            return Err(QteError::InsufficientEnergy {
                                team_type,
                                energy_type,
                                needed: count,
                            });
                        };
                        state.active_pips.remove(pos);
                    }
                }
                let info = state.wire_info();
                Ok(Some(QteChange {
                    origin,
                    team_type,
                    kind: QteChangeKind::Update,
                    info: Some(info),
                }))
            }
            QteCommand::RecordDamage {
                origin,
                team_type,
                delta,
            } => {
                let state = self
                    .teams
                    .get_mut(&team_type)
                    .ok_or(QteError::MissingTeamState(team_type))?;
                state.total_hurt = state.total_hurt.saturating_add(delta.max(0));
                let total_hurt = state.total_hurt;
                Ok(Some(QteChange {
                    origin,
                    team_type,
                    kind: QteChangeKind::TotalDamage { total_hurt },
                    info: None,
                }))
            }
            QteCommand::EnterFinisher { origin, team_type } => {
                let state = self
                    .teams
                    .get_mut(&team_type)
                    .ok_or(QteError::MissingTeamState(team_type))?;
                state.status = 2;
                let info = state.wire_info();
                Ok(Some(QteChange {
                    origin,
                    team_type,
                    kind: QteChangeKind::RoundChange { status: 2 },
                    info: Some(info),
                }))
            }
            QteCommand::ExitRound { origin, team_type } => {
                let state = self
                    .teams
                    .get_mut(&team_type)
                    .ok_or(QteError::MissingTeamState(team_type))?;
                state.status = 0;
                state.active_pips.append(&mut state.overflow_pips);
                state.active_pips.truncate(state.real_max.max(0) as usize);
                state.action_count = 0;
                state.total_hurt = 0;
                let info = state.wire_info();
                Ok(Some(QteChange {
                    origin,
                    team_type,
                    kind: QteChangeKind::ExitRound,
                    info: Some(info),
                }))
            }
        }
    }
}
