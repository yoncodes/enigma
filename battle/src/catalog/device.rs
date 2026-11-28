use super::*;

pub(crate) fn configured_conduit_device(
    game_data: &config::GameDB,
    entity: &sonettobuf::FightEntityInfo,
) -> Result<
    Option<Vec<Vec<crate::engine::manager::conduit::ConduitSkill>>>,
    crate::engine::manager::conduit::ConduitError,
> {
    let model_id = entity.model_id.unwrap_or_default();
    let skill_level = entity.ex_skill_level.unwrap_or_default();
    let destiny_stone = entity.destiny_stone.unwrap_or_default();
    let destiny_rank = entity.destiny_rank.unwrap_or_default();
    let Some(device_id) = configured_conduit_device_id_for_rank(
        game_data,
        model_id,
        skill_level,
        destiny_stone,
        destiny_rank,
    ) else {
        return Ok(None);
    };
    Ok(Some(parse_configured_conduit_device(game_data, device_id)?))
}

pub fn configured_conduit_device_id(
    game_data: &config::GameDB,
    model_id: i32,
    skill_level: i32,
    destiny_stone: i32,
) -> Option<i32> {
    configured_destiny_ex_level_device_id(game_data, destiny_stone, skill_level)
        .or_else(|| configured_character_device_id(game_data, model_id, skill_level))
}

pub fn configured_conduit_device_id_for_rank(
    game_data: &config::GameDB,
    model_id: i32,
    skill_level: i32,
    destiny_stone: i32,
    destiny_rank: i32,
) -> Option<i32> {
    let facet = game_data.character_destiny_facets.iter().find(|row| {
        destiny_stone > 0 && row.facets_id == destiny_stone && row.level == destiny_rank
    });
    facet
        .and_then(|facet| {
            let exchanged = if facet.ex_level_exchange {
                configured_destiny_ex_level_device_id(game_data, destiny_stone, skill_level)
            } else {
                None
            };
            exchanged.or_else(|| configured_facet_device_id(&facet.device_add, skill_level))
        })
        .or_else(|| configured_character_device_id(game_data, model_id, skill_level))
}

fn configured_destiny_ex_level_device_id(
    game_data: &config::GameDB,
    destiny_stone: i32,
    skill_level: i32,
) -> Option<i32> {
    game_data
        .destiny_facets_ex_level
        .iter()
        .find(|row| {
            destiny_stone > 0 && row.hero_id == destiny_stone && row.skill_level == skill_level
        })
        .map(|row| row.device_id)
        .filter(|device_id| *device_id != 0)
}

fn configured_character_device_id(
    game_data: &config::GameDB,
    model_id: i32,
    skill_level: i32,
) -> Option<i32> {
    game_data
        .skill_ex_level
        .iter()
        .find(|row| row.hero_id == model_id && row.skill_level == skill_level)
        .map(|row| row.device_id)
        .filter(|device_id| *device_id != 0)
        .or_else(|| {
            game_data
                .character
                .get(model_id)
                .map(|character| character.device_id)
                .filter(|device_id| *device_id != 0)
        })
}

fn configured_facet_device_id(spec: &str, skill_level: i32) -> Option<i32> {
    spec.split('|').find_map(|entry| {
        let (level, device_id) = entry.split_once('#')?;
        if level.parse::<i32>().ok()? != skill_level {
            return None;
        }
        device_id
            .parse::<i32>()
            .ok()
            .filter(|device_id| *device_id != 0)
    })
}

pub(crate) fn configured_conduit_skill_ids(
    game_data: &config::GameDB,
    model_id: i32,
    skill_level: i32,
    destiny_stone: i32,
) -> Result<Option<Vec<i32>>, crate::engine::manager::conduit::ConduitError> {
    configured_conduit_skill_ids_from_device(
        configured_conduit_device_id(game_data, model_id, skill_level, destiny_stone),
        game_data,
    )
}

pub(crate) fn configured_conduit_skill_ids_for_rank(
    game_data: &config::GameDB,
    model_id: i32,
    skill_level: i32,
    destiny_stone: i32,
    destiny_rank: i32,
) -> Result<Option<Vec<i32>>, crate::engine::manager::conduit::ConduitError> {
    configured_conduit_skill_ids_from_device(
        configured_conduit_device_id_for_rank(
            game_data,
            model_id,
            skill_level,
            destiny_stone,
            destiny_rank,
        ),
        game_data,
    )
}

fn configured_conduit_skill_ids_from_device(
    device_id: Option<i32>,
    game_data: &config::GameDB,
) -> Result<Option<Vec<i32>>, crate::engine::manager::conduit::ConduitError> {
    let Some(device_id) = device_id else {
        return Ok(None);
    };
    Ok(Some(
        parse_configured_conduit_device(game_data, device_id)?
            .into_iter()
            .flatten()
            .map(|skill| skill.skill_id)
            .collect(),
    ))
}

fn parse_configured_conduit_device(
    game_data: &config::GameDB,
    device_id: i32,
) -> Result<
    Vec<Vec<crate::engine::manager::conduit::ConduitSkill>>,
    crate::engine::manager::conduit::ConduitError,
> {
    use crate::engine::manager::conduit::{ConduitError, ConduitSkill, ConduitSkillGroup};

    let Some(definition) = game_data.fight_device.get(device_id) else {
        return Err(ConduitError::MissingDefinition(device_id));
    };
    let parse_group = |group, value: &str| {
        value
            .split('|')
            .map(|entry| {
                let parts = entry.split('#').collect::<Vec<_>>();
                if parts.len() != 3 {
                    return Err(ConduitError::InvalidSkill { device_id, group });
                }
                let parse = |part: &str| {
                    part.parse()
                        .map_err(|_| ConduitError::InvalidSkill { device_id, group })
                };
                Ok(ConduitSkill {
                    skill_id: parse(parts[0])?,
                    cost_type: parse(parts[1])?,
                    cost_value: parse(parts[2])?,
                    is_stopped: false,
                })
            })
            .collect::<Result<Vec<_>, _>>()
    };
    let parse_unique = || {
        definition
            .unique_skill
            .parse()
            .map(|skill_id| {
                vec![ConduitSkill {
                    skill_id,
                    cost_type: 999,
                    cost_value: 0,
                    is_stopped: false,
                }]
            })
            .map_err(|_| ConduitError::InvalidSkill {
                device_id,
                group: ConduitSkillGroup::Unique,
            })
    };

    Ok(vec![
        parse_group(ConduitSkillGroup::Primary, &definition.skill1)?,
        parse_group(ConduitSkillGroup::Secondary, &definition.skill2)?,
        parse_unique()?,
    ])
}

impl BattleCatalog {
    pub(crate) fn conduit_device(
        self,
        entity: &sonettobuf::FightEntityInfo,
    ) -> Result<
        Option<Vec<Vec<crate::engine::manager::conduit::ConduitSkill>>>,
        crate::engine::manager::conduit::ConduitError,
    > {
        configured_conduit_device(self.game_data, entity)
    }
}
