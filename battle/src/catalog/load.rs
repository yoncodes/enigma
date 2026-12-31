use super::*;

pub(super) fn magic_circle_definition(
    game_data: &config::GameDB,
    circle_id: i32,
) -> Option<MagicCircleDefinition> {
    let row = game_data.magic_circle.get(circle_id)?;
    let (complex_skill, linked_buffs) = parse_magic_circle_complex_effect(&row.complex_effect)
        .unwrap_or_else(|reason| {
            panic!(
                "invalid magic circle {circle_id} complexEffect {:?}: {reason}",
                row.complex_effect
            )
        });
    let power_maintenance = (row.consume_type == 2).then(|| {
        parse_magic_circle_power_maintenance(&row.consume_num).unwrap_or_else(|reason| {
            panic!(
                "invalid magic circle {circle_id} consumeNum {:?}: {reason}",
                row.consume_num
            )
        })
    });
    Some(MagicCircleDefinition {
        duration: row.round,
        power_maintenance,
        allied_attributes: parse_attribute_pairs(&row.self_attrs),
        enemy_attributes: parse_attribute_pairs(&row.enemy_attrs),
        allied_buffs: parse_positive_ids(&row.self_buff),
        enemy_buffs: parse_positive_ids(&row.enemy_buff),
        linked_buffs,
        self_skills: parse_positive_ids(&row.self_skills)
            .into_iter()
            .chain(complex_skill)
            .collect(),
        enemy_skills: parse_positive_ids(&row.enemy_skills),
        end_skills: parse_positive_ids(&row.end_skills),
    })
}

pub(super) fn parse_magic_circle_complex_effect(
    raw: &str,
) -> Result<(Option<i32>, Vec<i32>), &'static str> {
    if raw.is_empty() {
        return Ok((None, Vec::new()));
    }
    let (kind, payload) = raw.split_once(':').ok_or("missing kind separator")?;
    if kind != "1" {
        return Err("unsupported kind");
    }
    let mut fields = payload.split(',');
    if fields.next() != Some("null") {
        return Err("invalid marker");
    }
    let skill = fields
        .next()
        .and_then(|value| value.parse::<i32>().ok())
        .filter(|id| *id > 0)
        .ok_or("invalid skill")?;
    let buffs = fields
        .next()
        .ok_or("missing buffs")?
        .split('#')
        .map(|value| value.parse::<i32>().ok().filter(|id| *id > 0))
        .collect::<Option<Vec<_>>>()
        .filter(|buffs| !buffs.is_empty())
        .ok_or("invalid buffs")?;
    if fields.next().is_some() {
        return Err("unexpected field");
    }
    Ok((Some(skill), buffs))
}

pub(super) fn parse_magic_circle_power_maintenance(raw: &str) -> Result<(i32, i32), &'static str> {
    let (power_id, amount) = raw.split_once('#').ok_or("missing power separator")?;
    let power_id = power_id
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|id| *id > 0)
        .ok_or("invalid power id")?;
    let amount = amount
        .trim()
        .parse::<i32>()
        .ok()
        .filter(|amount| *amount > 0)
        .ok_or("invalid power amount")?;
    Ok((power_id, amount))
}

fn parse_attribute_pairs(raw: &str) -> Vec<(i32, i32)> {
    parse_integers(raw)
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

fn parse_positive_ids(raw: &str) -> Vec<i32> {
    parse_integers(raw)
        .into_iter()
        .filter(|id| *id > 0)
        .collect()
}

pub(super) fn parse_upgrade_ids(raw: &str) -> Vec<i32> {
    raw.split(['|', '#', ','])
        .filter_map(|value| value.trim().parse().ok())
        .filter(|value| *value > 0)
        .collect()
}

pub(super) fn parse_upgrade_pairs(raw: &str) -> Vec<(i32, i32)> {
    raw.split('|')
        .filter_map(|pair| {
            let mut values = pair.split('#').filter_map(|value| value.parse().ok());
            Some((values.next()?, values.next()?))
        })
        .collect()
}

fn parse_integers(raw: &str) -> Vec<i32> {
    raw.split(['|', '#'])
        .filter_map(|value| value.trim().parse().ok())
        .collect()
}

fn resolve_trigger_actions(
    game_data: &config::GameDB,
    battle_id: i32,
    trigger: &config::trigger::Trigger,
) -> Result<
    Vec<crate::engine::fight::trigger::TriggerAction>,
    crate::engine::fight::trigger::BattleTriggerError,
> {
    use crate::engine::fight::trigger::{BattleTriggerError, TriggerAction, TriggerActionKind};

    let mut actions = Vec::new();
    for value in trigger
        .action_list
        .split(['#', '|', ','])
        .filter(|value| !value.is_empty())
    {
        let action_id = value
            .parse::<i32>()
            .map_err(|_| BattleTriggerError::InvalidActionId {
                trigger_id: trigger.id,
                value: value.to_owned(),
            })?;
        let action =
            game_data
                .trigger_action
                .get(action_id)
                .ok_or(BattleTriggerError::MissingAction {
                    trigger_id: trigger.id,
                    action_id,
                })?;
        let kind = match action.action_type.as_str() {
            "Prompt" => {
                let prompt_id = action.param1.parse::<i32>().map_err(|_| {
                    BattleTriggerError::InvalidPromptId {
                        action_id,
                        value: action.param1.clone(),
                    }
                })?;
                if game_data.fight_prompt.get(prompt_id).is_none() {
                    return Err(BattleTriggerError::MissingPrompt {
                        action_id,
                        prompt_id,
                    });
                }
                TriggerActionKind::Prompt
            }
            unsupported => {
                tracing::warn!(
                    target: "battle::engine::fight::trigger",
                    battle_id,
                    trigger_type = trigger.trigger_type,
                    trigger_id = trigger.id,
                    action_id,
                    action_type = unsupported,
                    "unsupported battle trigger action"
                );
                continue;
            }
        };
        actions.push(TriggerAction { action_id, kind });
    }
    Ok(actions)
}

pub(crate) fn configured_wave_start_actions(
    game_data: &config::GameDB,
    battle_id: i32,
    wave: i32,
) -> Result<
    Vec<crate::engine::fight::trigger::WaveStartAction>,
    crate::engine::fight::trigger::BattleTriggerError,
> {
    use crate::engine::fight::trigger::{BattleTriggerError, WaveStartAction};

    let mut actions = Vec::new();
    for trigger in game_data
        .trigger
        .iter()
        .filter(|trigger| trigger.battle_id == battle_id && trigger.trigger_type == "WaveStart")
    {
        let configured_wave =
            trigger
                .param2
                .parse::<i32>()
                .map_err(|_| BattleTriggerError::InvalidWave {
                    trigger_id: trigger.id,
                    value: trigger.param2.clone(),
                })?;
        if configured_wave != wave {
            continue;
        }
        for action in resolve_trigger_actions(game_data, battle_id, trigger)? {
            actions.push(WaveStartAction {
                trigger_id: trigger.id,
                action_id: action.action_id,
                kind: action.kind,
            });
        }
    }
    Ok(actions)
}

pub(crate) fn configured_round_start_actions(
    game_data: &config::GameDB,
    battle_id: i32,
    round: i32,
) -> Result<
    Vec<crate::engine::fight::trigger::RoundStartAction>,
    crate::engine::fight::trigger::BattleTriggerError,
> {
    use crate::engine::fight::trigger::{BattleTriggerError, RoundStartAction};

    let mut actions = Vec::new();
    for trigger in game_data
        .trigger
        .iter()
        .filter(|trigger| trigger.battle_id == battle_id && trigger.trigger_type == "RoundStart")
    {
        let configured_round =
            trigger
                .param1
                .parse::<i32>()
                .map_err(|_| BattleTriggerError::InvalidRound {
                    trigger_id: trigger.id,
                    value: trigger.param1.clone(),
                })?;
        if configured_round != round {
            continue;
        }
        for action in resolve_trigger_actions(game_data, battle_id, trigger)? {
            actions.push(RoundStartAction {
                trigger_id: trigger.id,
                action_id: action.action_id,
                kind: action.kind,
            });
        }
    }
    Ok(actions)
}

pub(crate) fn configured_get_buff_triggers(
    game_data: &config::GameDB,
    battle_id: i32,
) -> Result<
    Vec<crate::engine::fight::trigger::GetBuffTrigger>,
    crate::engine::fight::trigger::BattleTriggerError,
> {
    use crate::engine::fight::trigger::{BattleTriggerError, GetBuffTrigger};

    let mut triggers = Vec::new();
    for trigger in game_data
        .trigger
        .iter()
        .filter(|trigger| trigger.battle_id == battle_id && trigger.trigger_type == "GetBuff")
    {
        let target_model = trigger
            .param1
            .parse::<i32>()
            .ok()
            .filter(|&value| value >= 0)
            .ok_or_else(|| BattleTriggerError::InvalidTargetModel {
                trigger_id: trigger.id,
                value: trigger.param1.clone(),
            })?;
        let buff_id = trigger
            .param2
            .parse::<i32>()
            .ok()
            .filter(|&value| value > 0)
            .ok_or_else(|| BattleTriggerError::InvalidBuffId {
                trigger_id: trigger.id,
                value: trigger.param2.clone(),
            })?;
        let required_layers = trigger
            .param3
            .parse::<i32>()
            .ok()
            .filter(|&value| value >= 1)
            .ok_or_else(|| BattleTriggerError::InvalidRequiredLayers {
                trigger_id: trigger.id,
                value: trigger.param3.clone(),
            })?;
        let actions = resolve_trigger_actions(game_data, battle_id, trigger)?;
        if actions.is_empty() {
            continue;
        }
        triggers.push(GetBuffTrigger {
            trigger_id: trigger.id,
            target_model,
            buff_id,
            required_layers,
            limit: trigger.limit,
            limit_one_turn: trigger.limit_one_turn,
            actions,
        });
    }
    Ok(triggers)
}

pub(crate) fn configured_teaching_cards(
    game_data: &config::GameDB,
    episode_id: i32,
) -> Option<ConfiguredTeachingCards> {
    if let Some(row) = common::tutorial_card(episode_id) {
        return Some(ConfiguredTeachingCards {
            opening_cards: row.opening_cards.clone(),
            refill_cards: row.refill_cards.clone(),
        });
    }
    let row = game_data.teaching_card.get(episode_id)?;
    Some(ConfiguredTeachingCards {
        opening_cards: row.opening_cards.clone(),
        refill_cards: row.refill_cards.clone(),
    })
}

pub(super) fn configured_fight_version(raw: Option<&str>) -> ConfiguredFightVersion {
    let Some(raw) = raw else {
        return ConfiguredFightVersion::Missing;
    };
    raw.parse()
        .map(ConfiguredFightVersion::Value)
        .unwrap_or(ConfiguredFightVersion::Invalid)
}

pub(crate) fn impromptu_definition(game_data: &config::GameDB) -> Option<ImpromptuDefinition> {
    Some(ImpromptuDefinition::new(
        game_data.fight_asfd_const.get(5)?.value.parse().ok()?,
        game_data.buff_act.iter().find_map(|act| {
            let definition = crate::engine::skill::buff_act::registry::find(act.id, &act.r#type)?;
            (definition.kind
                == crate::engine::skill::buff_act::registry::BuffActKind::EmitterDamageUp)
                .then_some(definition.key.opcode)
        })?,
        game_data.fight_asfd_const.get(6)?.value.parse().ok()?,
    ))
}

pub(super) fn lingering_glow_attribute_buff(
    game_data: &config::GameDB,
) -> Option<LingeringGlowAttributeBuff> {
    let buff_id = game_data
        .fight_jgz_const
        .get(2)?
        .value
        .parse::<i32>()
        .ok()?;
    let buff = game_data.skill_buff.get(buff_id)?;
    let origin = lingering_glow_attribute_origin(game_data, &buff.features)?;
    Some(LingeringGlowAttributeBuff { buff_id, origin })
}

pub(super) fn lingering_glow_attribute_origin(
    game_data: &config::GameDB,
    features: &str,
) -> Option<CommandOrigin> {
    features.split('|').find_map(|feature| {
        let values = feature
            .split('#')
            .map(|value| value.trim().parse::<i32>())
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        let (&act_id, args) = values.split_first()?;
        let act = game_data.buff_act.get(act_id)?;
        let definition = crate::engine::skill::buff_act::registry::find(act_id, &act.r#type)?;
        (definition.kind == crate::engine::skill::buff_act::registry::BuffActKind::AttrByHeatScale
            && definition.supports.is_some_and(|supports| supports(args)))
        .then_some(CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: definition.key,
        })
    })
}

impl BattleCatalog {
    pub(crate) fn try_global() -> Option<Self> {
        config::try_get().map(Self::new)
    }
}
