use sonettobuf::{AssistBossInfo, AssistBossSkillInfo, Fight};

#[derive(Debug, Clone, PartialEq)]
pub enum AssistCooldownCommand {
    Start {
        source_uid: i64,
    },
    Reduce {
        source_uid: i64,
        delta: i32,
    },
    Tick,
    AddActiveSkill {
        target_uid: i64,
        config_effect: i32,
        skill: AssistBossSkillInfo,
    },
    ChangeForm {
        target_uid: i64,
        config_effect: i32,
        form_id: i32,
        cd_cfg: i32,
        skills: Vec<AssistBossSkillInfo>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssistBossSkillChange {
    pub target_uid: i64,
    pub config_effect: i32,
    pub info: AssistBossInfo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AssistCooldownOutcome {
    Cooldown(i32),
    SkillChange(AssistBossSkillChange),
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
    info: AssistBossInfo,
}

impl AssistCooldown {
    pub(crate) fn seed(fight: &Fight) -> Self {
        let state = (|| {
            let attacker = fight.attacker.as_ref()?;
            let source_uid = attacker.assist_boss.as_ref()?.uid?;
            let info = attacker.assist_boss_info.as_ref()?.clone();
            Some(State {
                source_uid,
                duration: info.cd_cfg.unwrap_or_default().max(0),
                remaining: info.curr_cd.unwrap_or_default().max(0),
                info,
            })
        })();
        Self { state }
    }

    pub(crate) fn remaining(&self) -> i32 {
        self.state.as_ref().map_or(0, |state| state.remaining)
    }

    pub(crate) fn info(&self) -> Option<&AssistBossInfo> {
        self.state.as_ref().map(|state| &state.info)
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

    pub(crate) fn execute(
        &mut self,
        command: AssistCooldownCommand,
    ) -> Option<AssistCooldownOutcome> {
        let state = self.state.as_mut()?;
        match command {
            AssistCooldownCommand::AddActiveSkill {
                target_uid,
                config_effect,
                skill,
            } => {
                if target_uid != state.source_uid {
                    return None;
                }
                if let Some(existing) = state
                    .info
                    .skills
                    .iter_mut()
                    .find(|entry| entry.skill_id == skill.skill_id)
                {
                    *existing = skill;
                } else {
                    state.info.skills.push(skill);
                    order_skills_by_java_hash_bucket(&mut state.info.skills);
                }
                state.info.curr_cd = Some(state.remaining);
                Some(AssistCooldownOutcome::SkillChange(AssistBossSkillChange {
                    target_uid,
                    config_effect,
                    info: state.info.clone(),
                }))
            }
            AssistCooldownCommand::ChangeForm {
                target_uid,
                config_effect,
                form_id,
                cd_cfg,
                mut skills,
            } => {
                if target_uid != state.source_uid {
                    return None;
                }
                order_skills_by_java_hash_bucket(&mut skills);
                state.duration = cd_cfg.max(0);
                state.info.cd_cfg = Some(state.duration);
                state.info.form_id = Some(form_id);
                state.info.skills = skills;
                state.info.curr_cd = Some(state.remaining);
                Some(AssistCooldownOutcome::SkillChange(AssistBossSkillChange {
                    target_uid,
                    config_effect,
                    info: state.info.clone(),
                }))
            }
            command => {
                let remaining = match command {
                    AssistCooldownCommand::Start { source_uid }
                        if source_uid == state.source_uid =>
                    {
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
                    AssistCooldownCommand::AddActiveSkill { .. }
                    | AssistCooldownCommand::ChangeForm { .. } => unreachable!(),
                };
                if remaining == state.remaining {
                    return None;
                }
                state.remaining = remaining;
                state.info.curr_cd = Some(remaining);
                Some(AssistCooldownOutcome::Cooldown(remaining))
            }
        }
    }

    pub(crate) fn sync_fight(&self, fight: &mut Fight) {
        if let Some(state) = &self.state
            && let Some(info) = fight
                .attacker
                .as_mut()
                .and_then(|team| team.assist_boss_info.as_mut())
        {
            if info.curr_cd.unwrap_or_default() != state.remaining {
                info.curr_cd = Some(state.remaining);
            }
            if info.cd_cfg != state.info.cd_cfg {
                info.cd_cfg = state.info.cd_cfg;
            }
            if info.form_id != state.info.form_id {
                info.form_id = state.info.form_id;
            }
            if info.skills != state.info.skills {
                info.skills = state.info.skills.clone();
            }
        }
    }
}

fn order_skills_by_java_hash_bucket(skills: &mut [AssistBossSkillInfo]) {
    let len = skills.len();
    if len <= 1 {
        return;
    }
    let mut bucket_count = len.next_power_of_two();
    while len > bucket_count * 3 / 4 {
        bucket_count *= 2;
    }
    skills.sort_by_key(|entry| {
        let hash = entry.skill_id.unwrap_or_default() as u32;
        ((hash ^ (hash >> 16)) as usize) & (bucket_count - 1)
    });
}
