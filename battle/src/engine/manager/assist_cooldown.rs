use sonettobuf::Fight;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssistCooldownCommand {
    Start { source_uid: i64 },
    Reduce { source_uid: i64, delta: i32 },
    Tick,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct AssistCooldown {
    state: Option<State>,
}

#[derive(Debug, Clone)]
struct State {
    source_uid: i64,
    duration: i32,
    remaining: i32,
}

impl AssistCooldown {
    pub(crate) fn seed(fight: &Fight) -> Self {
        let state = (|| {
            let attacker = fight.attacker.as_ref()?;
            let source_uid = attacker.assist_boss.as_ref()?.uid?;
            let info = attacker.assist_boss_info.as_ref()?;
            Some(State {
                source_uid,
                duration: info.cd_cfg.unwrap_or_default().max(0),
                remaining: info.curr_cd.unwrap_or_default().max(0),
            })
        })();
        Self { state }
    }

    pub(crate) fn remaining(&self) -> i32 {
        self.state.as_ref().map_or(0, |state| state.remaining)
    }

    pub(crate) fn can_queue(&self, already_queued: bool) -> bool {
        self.state
            .as_ref()
            .is_none_or(|state| state.remaining == 0 && (!already_queued || state.duration == 0))
    }

    pub(crate) fn owns(&self, source_uid: i64) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| state.source_uid == source_uid)
    }

    pub(crate) fn starts_on_cast(&self, source_uid: i64) -> bool {
        self.state
            .as_ref()
            .is_some_and(|state| state.source_uid == source_uid && state.duration > 0)
    }

    pub(crate) fn execute(&mut self, command: AssistCooldownCommand) -> Option<i32> {
        let state = self.state.as_mut()?;
        let remaining = match command {
            AssistCooldownCommand::Start { source_uid } if source_uid == state.source_uid => {
                state.duration
            }
            AssistCooldownCommand::Reduce { source_uid, delta }
                if source_uid == state.source_uid && delta < 0 =>
            {
                state.remaining.saturating_add(delta).max(0)
            }
            AssistCooldownCommand::Start { .. } | AssistCooldownCommand::Reduce { .. } => {
                return None;
            }
            AssistCooldownCommand::Tick => (state.remaining - 1).max(0),
        };
        if remaining == state.remaining {
            return None;
        }
        state.remaining = remaining;
        Some(remaining)
    }

    pub(crate) fn sync_fight(&self, fight: &mut Fight) {
        if let Some(state) = &self.state
            && let Some(info) = fight
                .attacker
                .as_mut()
                .and_then(|team| team.assist_boss_info.as_mut())
            && info.curr_cd.unwrap_or_default() != state.remaining
        {
            info.curr_cd = Some(state.remaining);
        }
    }
}
