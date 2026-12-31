use sonettobuf::{AssistBossInfo, AssistBossSkillInfo, FightEntityInfo};

use crate::engine::{
    event::payload::{BattleEvent, TransformEntry},
    manager::{
        BattleManagers,
        assist_cooldown::{AssistCooldownCommand, AssistCooldownOutcome},
        eureka::{EurekaCommand, EurekaCommandError, PowerType},
    },
    skill::rule::CommandOrigin,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssistBossChangeCommand {
    pub origin: CommandOrigin,
    pub target_uid: i64,
    pub form: i32,
    pub config_effect: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AssistBossChangeChanges {
    pub target_uid: i64,
    pub config_effect: i32,
    pub form_id: i32,
    pub entity: FightEntityInfo,
    pub info: AssistBossInfo,
}

impl AssistBossChangeChanges {
    pub(crate) fn event(&self) -> BattleEvent {
        BattleEvent::EntityTransformed {
            target_uid: self.target_uid,
            entry: TransformEntry::Sibling,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssistBossChangeError {
    InvalidTarget,
    MissingBossConfig { boss_id: i32, form: i32 },
    InvalidActiveSkills { boss_id: i32, form: i32 },
    Eureka(EurekaCommandError),
}

impl From<EurekaCommandError> for AssistBossChangeError {
    fn from(value: EurekaCommandError) -> Self {
        Self::Eureka(value)
    }
}

pub(crate) fn execute(
    managers: &mut BattleManagers,
    command: AssistBossChangeCommand,
) -> Result<Option<AssistBossChangeChanges>, AssistBossChangeError> {
    if !managers.assist_cooldown.owns(command.target_uid) {
        return Err(AssistBossChangeError::InvalidTarget);
    }
    let prev_form = managers
        .assist_cooldown
        .info()
        .and_then(|info| info.form_id)
        .unwrap_or_default();
    if prev_form == command.form {
        return Ok(None);
    }
    let mut entity = managers
        .entity
        .snapshot(command.target_uid)
        .ok_or(AssistBossChangeError::InvalidTarget)?;
    let boss_id = entity
        .model_id
        .filter(|&id| id > 0)
        .ok_or(AssistBossChangeError::InvalidTarget)?;
    let game_data = managers.catalog().game_data();
    let change = game_data
        .tower_assist_boss_change
        .iter()
        .find(|row| row.boss_id == boss_id && row.form == command.form)
        .ok_or(AssistBossChangeError::MissingBossConfig {
            boss_id,
            form: command.form,
        })?;
    let (prev_passive_raw, prev_res_max_val) = if prev_form == 0 {
        let base = game_data
            .tower_assist_boss
            .iter()
            .find(|row| row.boss_id == boss_id)
            .ok_or(AssistBossChangeError::MissingBossConfig {
                boss_id,
                form: prev_form,
            })?;
        (base.passive_skills.as_str(), base.res_max_val)
    } else {
        let previous = game_data
            .tower_assist_boss_change
            .iter()
            .find(|row| row.boss_id == boss_id && row.form == prev_form)
            .ok_or(AssistBossChangeError::MissingBossConfig {
                boss_id,
                form: prev_form,
            })?;
        (previous.passive_skills.as_str(), previous.res_max_val)
    };
    let skills = parse_active_skills(&change.active_skills).ok_or(
        AssistBossChangeError::InvalidActiveSkills {
            boss_id,
            form: command.form,
        },
    )?;

    let prev_passives = parse_id_list(prev_passive_raw);
    let new_passives = parse_id_list(&change.passive_skills);
    let replace_pairs = parse_replace_pairs(&change.replace_passive_skills);

    entity.skin = Some(change.skin_id);
    let mut updated_passives = new_passives;
    for skill_id in entity.passive_skill {
        if prev_passives.contains(&skill_id) {
            continue;
        }
        let mapped = replace_pairs
            .iter()
            .find_map(|&(from, to)| (from == skill_id).then_some(to))
            .unwrap_or(skill_id);
        if !updated_passives.contains(&mapped) {
            updated_passives.push(mapped);
        }
    }
    entity.passive_skill = updated_passives;
    managers.entity.update(entity);

    let max_delta = change.res_max_val - prev_res_max_val;
    if max_delta != 0 {
        managers.execute_eureka(EurekaCommand::ChangeMax {
            origin: command.origin,
            source_uid: command.target_uid,
            target_uid: command.target_uid,
            power_id: PowerType::AssistBoss.id(),
            delta: max_delta,
        })?;
    }

    let Some(AssistCooldownOutcome::SkillChange(skill_change)) =
        managers
            .assist_cooldown
            .execute(AssistCooldownCommand::ChangeForm {
                target_uid: command.target_uid,
                config_effect: command.config_effect,
                form_id: change.form,
                cd_cfg: change.cold_time,
                skills,
            })
    else {
        return Err(AssistBossChangeError::InvalidTarget);
    };

    let entity_snapshot = managers
        .entity_snapshot(command.target_uid)
        .ok_or(AssistBossChangeError::InvalidTarget)?;

    Ok(Some(AssistBossChangeChanges {
        target_uid: command.target_uid,
        config_effect: command.config_effect,
        form_id: change.form,
        entity: entity_snapshot,
        info: skill_change.info,
    }))
}

pub(crate) fn parse_active_skills(raw: &str) -> Option<Vec<AssistBossSkillInfo>> {
    let mut skills = Vec::new();
    for entry in raw.split('|').filter(|part| !part.trim().is_empty()) {
        let parts = entry
            .split('#')
            .map(|part| part.trim().parse::<i32>().ok())
            .collect::<Option<Vec<_>>>()?;
        let [skill_id, need_power, power_low, power_high] = parts.as_slice() else {
            return None;
        };
        if *skill_id <= 0 || *need_power < 0 || *power_low < 0 || *power_high < *power_low {
            return None;
        }
        skills.push(AssistBossSkillInfo {
            skill_id: Some(*skill_id),
            need_power: Some(*need_power),
            power_low: Some(*power_low),
            power_high: Some(*power_high),
        });
    }
    (!skills.is_empty()).then_some(skills)
}

fn parse_id_list(raw: &str) -> Vec<i32> {
    raw.split('#')
        .filter_map(|part| part.trim().parse::<i32>().ok())
        .filter(|&id| id > 0)
        .collect()
}

fn parse_replace_pairs(raw: &str) -> Vec<(i32, i32)> {
    raw.split('|')
        .filter_map(|entry| {
            let mut parts = entry.split('#');
            let from = parts.next()?.trim().parse::<i32>().ok()?;
            let to = parts.next()?.trim().parse::<i32>().ok()?;
            (from > 0 && to > 0 && parts.next().is_none()).then_some((from, to))
        })
        .collect()
}
