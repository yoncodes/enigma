use crate::engine::manager::field::{FieldDefinition, FieldThreshold};
use crate::engine::mechanic::impromptu::ImpromptuDefinition;
use crate::engine::round::power::ClothPower;
use crate::engine::skill::rule::{CommandOrigin, RuleDomain};

mod battle_tag;
pub(crate) mod rouge2;

const CONTRACT_OWNER_BUFF_MAP: i32 = 30;
const CONTRACT_BOUND_BUFF_MAP: i32 = 31;
const MECHANIC_TUTORIAL_EPISODE_TYPE: i32 = 37;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MagicCircleDefinition {
    pub duration: i32,
    pub power_maintenance: Option<(i32, i32)>,
    pub allied_attributes: Vec<(i32, i32)>,
    pub enemy_attributes: Vec<(i32, i32)>,
    pub allied_buffs: Vec<i32>,
    pub enemy_buffs: Vec<i32>,
    pub linked_buffs: Vec<i32>,
    pub self_skills: Vec<i32>,
    pub enemy_skills: Vec<i32>,
    pub end_skills: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MagicCircleLevel {
    pub definition: FieldDefinition,
    pub level: i32,
    pub linked_buffs: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConfiguredBuffFeature {
    pub act_type: String,
    pub effect_time: i32,
    pub effect_condition: i32,
    pub raw: String,
    pub values: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConfiguredPlayerSkill {
    pub skill_id: i32,
    pub need_power: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConfiguredTeachingCards {
    pub opening_cards: String,
    pub refill_cards: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConfiguredSkillGroups {
    pub group1: Vec<i32>,
    pub group2: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EntityExAttributes {
    pub crit_rate: i32,
    pub crit_resist: i32,
    pub crit_dmg: i32,
    pub crit_def: i32,
    pub add_dmg: i32,
    pub drop_dmg: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfiguredWinTarget {
    Protect(i32),
    Indicator { id: i32, required: i32 },
    EnemyHp { model_id: i32, permille: i32 },
    AllSurvive,
    Immediate(i32),
    RoundEnd(i32),
}

impl ConfiguredWinTarget {
    pub(crate) const fn enemy_model_id(self) -> Option<i32> {
        match self {
            Self::Immediate(model_id)
            | Self::RoundEnd(model_id)
            | Self::EnemyHp { model_id, .. } => Some(model_id),
            Self::Protect(_) | Self::AllSurvive | Self::Indicator { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct MonsterResistances {
    pub dizzy: i32,
    pub sleep: i32,
    pub petrified: i32,
    pub frozen: i32,
    pub disarm: i32,
    pub forbid: i32,
    pub seal: i32,
    pub cant_get_exskill: i32,
    pub del_ex_point: i32,
    pub stress_up: i32,
    pub control_resilience: i32,
    pub del_ex_point_resilience: i32,
    pub stress_up_resilience: i32,
    pub charm: i32,
}

impl MonsterResistances {
    pub(crate) fn by_id(self, resistance_id: i32) -> Option<i32> {
        Some(match resistance_id {
            401 => self.dizzy,
            402 => self.sleep,
            403 => self.petrified,
            404 => self.frozen,
            405 => self.disarm,
            406 => self.forbid,
            407 => self.seal,
            408 => self.cant_get_exskill,
            409 => self.del_ex_point,
            410 => self.stress_up,
            411 => self.charm,
            _ => return None,
        })
    }
}

impl Default for EntityExAttributes {
    fn default() -> Self {
        Self {
            crit_rate: 0,
            crit_resist: 0,
            crit_dmg: 1000,
            crit_def: 0,
            add_dmg: 0,
            drop_dmg: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LingeringGlowAttributeBuff {
    pub buff_id: i32,
    pub origin: CommandOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConfiguredFightVersion {
    Missing,
    Invalid,
    Value(i32),
}

#[derive(Clone, Copy)]
pub struct BattleCatalog {
    game_data: &'static config::GameDB,
    fight_version: ConfiguredFightVersion,
    impromptu_definition: Option<ImpromptuDefinition>,
    lingering_glow_attribute_buff: Option<LingeringGlowAttributeBuff>,
}

impl PartialEq for BattleCatalog {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.game_data, other.game_data)
    }
}

impl Eq for BattleCatalog {}

impl BattleCatalog {
    pub fn new(game_data: &'static config::GameDB) -> Self {
        Self {
            game_data,
            fight_version: configured_fight_version(
                game_data.r#const.get(1707).map(|row| row.value.as_str()),
            ),
            impromptu_definition: impromptu_definition(game_data),
            lingering_glow_attribute_buff: lingering_glow_attribute_buff(game_data),
        }
    }

    pub(crate) fn game_data(self) -> &'static config::GameDB {
        self.game_data
    }

    pub(crate) fn fight_version(self) -> ConfiguredFightVersion {
        self.fight_version
    }

    pub(crate) fn is_special_power_card(self, skill_id: i32) -> bool {
        self.game_data.fight_device.iter().any(|device| {
            device.special_power_skill.split('|').any(|entry| {
                entry.split('#').next().and_then(|value| value.parse().ok()) == Some(skill_id)
            })
        })
    }

    pub(crate) fn is_energy_card(self, skill_id: i32) -> bool {
        self.game_data.skill_energy.get(skill_id).is_some()
    }

    pub(crate) fn target_count(self, code: i32) -> i32 {
        target_count(self.game_data, code)
    }

    pub(crate) fn damage_target_count_kind(self, code: i32) -> i32 {
        damage_target_count_kind(self.game_data, code)
    }

    pub(crate) fn contract_binding_buffs(
        self,
        ex_skill_level: i32,
        career: i32,
    ) -> Option<(i32, i32)> {
        contract_binding_buffs(self.game_data, ex_skill_level, career)
    }

    pub(crate) fn battle_selection_skill_id(self, selection_id: i32) -> Option<i32> {
        self.game_data.battle_selection_skill_id(selection_id)
    }

    pub(crate) fn summoned_unique_skills(self, summoned_id: i32) -> Vec<i32> {
        summoned_unique_skills(self.game_data, summoned_id)
    }

    pub(crate) fn has_summoned(self, summoned_id: i32) -> bool {
        self.game_data.summoned.get(summoned_id).is_some()
    }

    pub(crate) fn summoned_group(self, id: i32) -> Option<i32> {
        let row = self.game_data.summoned.get(id)?;
        (row.group > 0).then_some(row.group)
    }

    pub(crate) fn summoned_max_count(self, summoned_id: i32) -> i32 {
        self.game_data
            .summoned
            .get(summoned_id)
            .and_then(|row| row.include_types.split('#').nth(1))
            .and_then(|limit| limit.trim().parse::<i32>().ok())
            .filter(|limit| *limit > 0)
            .unwrap_or(1)
    }

    pub(crate) fn summoned_max_level(self, summoned_id: i32) -> i32 {
        self.game_data
            .summoned
            .get(summoned_id)
            .map(|row| row.max_level)
            .filter(|level| *level > 0)
            .unwrap_or(i32::MAX)
    }

    pub(crate) fn upgrade_selection(
        self,
        upgrade_id: i32,
        option_id: i32,
    ) -> Option<crate::engine::manager::upgrade::UpgradeSelection> {
        let upgrade = self.game_data.hero_upgrade.get(upgrade_id)?;
        parse_upgrade_ids(&upgrade.options)
            .contains(&option_id)
            .then_some(())?;
        let option = self.game_data.hero_upgrade_options.get(option_id)?;
        Some(crate::engine::manager::upgrade::UpgradeSelection {
            upgrade_id,
            option_id,
            add_buff_ids: parse_upgrade_ids(&option.add_buff),
            del_buff_ids: parse_upgrade_ids(&option.del_buff),
            replace_skill_group1: parse_upgrade_ids(&option.replace_skill_group1),
            replace_skill_group2: parse_upgrade_ids(&option.replace_skill_group2),
            replace_big_skill: option.replace_big_skill,
            replace_passive_skills: parse_upgrade_pairs(&option.replace_passive_skill),
            add_passive_skill_ids: parse_upgrade_ids(&option.add_passive_skill),
        })
    }

    pub(crate) fn upgrade_has_available_option(
        self,
        upgrade_id: i32,
        selected: &[i32],
    ) -> Option<bool> {
        let upgrade = self.game_data.hero_upgrade.get(upgrade_id)?;
        Some(
            parse_upgrade_ids(&upgrade.options)
                .into_iter()
                .any(|option_id| !selected.contains(&option_id)),
        )
    }

    pub(crate) fn fight_const_value(self, id: i32) -> i32 {
        self.game_data
            .fight_const
            .get(id)
            .and_then(|row| row.value.parse().ok())
            .unwrap_or_default()
    }

    pub(crate) fn boss_model_ids(self, fight: &sonettobuf::Fight) -> Vec<i32> {
        let Some(battle) = self.configured_battle(fight) else {
            return Vec::new();
        };
        let wave = fight.cur_wave.unwrap_or(1).max(1) as usize - 1;
        battle
            .monster_group_ids
            .split('#')
            .filter_map(|id| id.parse::<i32>().ok())
            .nth(wave)
            .and_then(|group_id| self.game_data.monster_group.get(group_id))
            .into_iter()
            .flat_map(|group| group.boss_id.split('#'))
            .filter_map(|id| id.parse().ok())
            .collect()
    }

    pub(crate) fn teaching_cards(self, episode_id: i32) -> Option<ConfiguredTeachingCards> {
        configured_teaching_cards(self.game_data, episode_id)
    }

    pub(crate) fn is_mechanic_tutorial(self, episode_id: i32) -> bool {
        self.game_data
            .episode
            .get(episode_id)
            .is_some_and(|episode| episode.r#type == MECHANIC_TUTORIAL_EPISODE_TYPE)
    }

    pub(crate) fn is_newbie_tutorial(self, episode_id: i32) -> bool {
        self.game_data.is_tutorial_episode(episode_id)
    }

    pub(crate) fn device_card_weights(
        self,
        entity: &sonettobuf::FightEntityInfo,
    ) -> Vec<(i32, usize)> {
        configured_device_card_weights(self.game_data, entity)
    }

    pub(crate) fn boss_rush_target_models(
        self,
        episode_id: i32,
        battle_id: i32,
    ) -> Option<Vec<i32>> {
        self.game_data
            .activity128_battle(episode_id, battle_id)
            .map(|route| route.target_model_ids)
    }

    pub(crate) fn battle_max_round(self, battle_id: i32) -> Option<i32> {
        self.game_data
            .battle
            .get(battle_id)
            .map(|battle| battle.max_round)
    }

    pub(crate) fn battle_win_target(self, battle_id: i32) -> Option<ConfiguredWinTarget> {
        let battle = self.game_data.battle.get(battle_id)?;
        Self::parse_win_target(&battle.win_condition)
    }

    fn parse_win_target(value: &str) -> Option<ConfiguredWinTarget> {
        let mut parts = value.split('#');
        let kind = parts.next()?.parse::<i32>().ok()?;
        if kind == 8 {
            let id = parts.next()?.parse::<i32>().ok()?;
            let required = parts.next()?.parse::<i32>().ok()?;
            return (id > 0 && required > 0 && parts.next().is_none())
                .then_some(ConfiguredWinTarget::Indicator { id, required });
        }
        if kind == 7 {
            return parts
                .next()
                .is_none()
                .then_some(ConfiguredWinTarget::AllSurvive);
        }
        let model_id = parts.next()?.parse::<i32>().ok().filter(|id| *id > 0)?;
        match kind {
            2 if parts.next().is_none() => Some(ConfiguredWinTarget::Protect(model_id)),
            3 if parts.next().is_none() => Some(ConfiguredWinTarget::Immediate(model_id)),
            5 => {
                let permille = parts.next()?.parse::<i32>().ok()?;
                (parts.next().is_none() && (1..=1000).contains(&permille))
                    .then_some(ConfiguredWinTarget::EnemyHp { model_id, permille })
            }
            9 if parts.next().is_none() => Some(ConfiguredWinTarget::RoundEnd(model_id)),
            _ => None,
        }
    }

    pub(crate) fn battle_win_target_model(self, battle_id: i32) -> Option<i32> {
        self.battle_win_target(battle_id)
            .and_then(ConfiguredWinTarget::enemy_model_id)
    }

    pub(crate) fn battle_win_survival_round(self, battle_id: i32) -> Option<i32> {
        let mut parts = self
            .game_data
            .battle
            .get(battle_id)?
            .win_condition
            .split('#');
        if parts.next().and_then(|value| value.parse::<i32>().ok()) != Some(6) {
            return None;
        }
        parts
            .next()
            .and_then(|value| value.parse::<i32>().ok())
            .filter(|round| *round > 0)
    }

    pub(crate) fn wave_start_actions(
        self,
        battle_id: i32,
        wave: i32,
    ) -> Result<
        Vec<crate::engine::fight::trigger::WaveStartAction>,
        crate::engine::fight::trigger::BattleTriggerError,
    > {
        configured_wave_start_actions(self.game_data, battle_id, wave)
    }

    pub(crate) fn round_start_actions(
        self,
        battle_id: i32,
        round: i32,
    ) -> Result<
        Vec<crate::engine::fight::trigger::RoundStartAction>,
        crate::engine::fight::trigger::BattleTriggerError,
    > {
        configured_round_start_actions(self.game_data, battle_id, round)
    }

    pub(crate) fn get_buff_triggers(
        self,
        battle_id: i32,
    ) -> Result<
        Vec<crate::engine::fight::trigger::GetBuffTrigger>,
        crate::engine::fight::trigger::BattleTriggerError,
    > {
        configured_get_buff_triggers(self.game_data, battle_id)
    }

    // `resistances_const` rows name the resisted buff act type and its resistance, e.g. `Dizzy#401`.

    pub(crate) fn battle_rules(
        self,
        fight: &sonettobuf::Fight,
    ) -> Vec<crate::engine::fight::rules::ConfiguredBattleRule> {
        let extra = weekwalk_v2_custom_rules(&fight.custom_data);
        let battle = self.configured_battle(fight);
        let base_entries = battle.into_iter().flat_map(|battle| {
            battle
                .addition_rule
                .split('|')
                .chain(battle.hidden_rule.split('|'))
        });
        let custom_entries = extra.iter().map(String::as_str);
        let mut rules = self.parse_rule_entries(base_entries.chain(custom_entries));
        rules.extend(act229_custom_rules(self.game_data, &fight.custom_data));
        rules
    }

    pub(crate) fn parse_rule_entries<'a>(
        self,
        entries: impl IntoIterator<Item = &'a str>,
    ) -> Vec<crate::engine::fight::rules::ConfiguredBattleRule> {
        entries
            .into_iter()
            .filter_map(|entry| {
                let (side, rule_id) = entry.split_once('#')?;
                let side =
                    crate::engine::fight::rules::BattleRuleSide::from_id(side.parse().ok()?)?;
                let rule_id = rule_id.parse().ok()?;
                let rule = self.game_data.rule.get(rule_id)?;
                let rule_type =
                    crate::engine::fight::rules::AdditionRuleType::from_id(rule.r#type)?;
                Some((side, rule_id, rule_type, rule.effect.as_str()))
            })
            .flat_map(|(side, rule_id, rule_type, effects)| {
                effects
                    .split(['#', '|'])
                    .filter_map(|skill_id| skill_id.parse::<i32>().ok())
                    .filter(|skill_id| self.game_data.skill.get(*skill_id).is_some())
                    .map(
                        move |skill_id| crate::engine::fight::rules::ConfiguredBattleRule {
                            rule_id,
                            skill_id,
                            side,
                            rule_type,
                        },
                    )
            })
            .collect()
    }

    fn configured_battle(
        self,
        fight: &sonettobuf::Fight,
    ) -> Option<&'static config::battle::Battle> {
        crate::engine::fight::configured_battle(self.game_data, fight)
    }

    pub(crate) fn global() -> Self {
        Self::new(config::configs::get())
    }
}

pub(crate) fn target_count(game_data: &config::GameDB, code: i32) -> i32 {
    game_data
        .ai_monster_target
        .get(code)
        .map(|row| row.target_number)
        .unwrap_or_default()
}

pub(crate) fn configured_device_card_weights(
    game_data: &config::GameDB,
    entity: &sonettobuf::FightEntityInfo,
) -> Vec<(i32, usize)> {
    let Some(device_id) = configured_conduit_device_id_for_rank(
        game_data,
        entity.model_id.unwrap_or_default(),
        entity.ex_skill_level.unwrap_or_default(),
        entity.destiny_stone.unwrap_or_default(),
        entity.destiny_rank.unwrap_or_default(),
    ) else {
        return Vec::new();
    };
    let Some(device) = game_data.fight_device.get(device_id) else {
        return Vec::new();
    };
    [&device.power_skill, &device.special_power_skill]
        .into_iter()
        .flat_map(|skills| skills.split('|'))
        .filter_map(|entry| {
            let mut parts = entry.split('#');
            let skill_id = parts.next().and_then(|value| value.parse::<i32>().ok());
            let count = parts.next().and_then(|value| value.parse::<usize>().ok());
            match (skill_id, count, parts.next()) {
                (Some(skill_id), Some(count), None) if skill_id > 0 => Some((skill_id, count)),
                _ => None,
            }
        })
        .collect()
}

pub(crate) fn damage_target_count_kind(game_data: &config::GameDB, code: i32) -> i32 {
    let count = target_count(game_data, code);
    if count == 1 {
        1
    } else if count > 1 {
        2
    } else {
        game_data
            .skill_target_type(&code.to_string())
            .filter(|define| matches!(define, 1 | 2))
            .unwrap_or_default()
    }
}

pub(crate) fn contract_binding_buffs(
    game_data: &config::GameDB,
    ex_skill_level: i32,
    career: i32,
) -> Option<(i32, i32)> {
    Some((
        mapped_contract_buff(game_data, CONTRACT_OWNER_BUFF_MAP, ex_skill_level, career)?,
        mapped_contract_buff(game_data, CONTRACT_BOUND_BUFF_MAP, ex_skill_level, career)?,
    ))
}

pub(crate) fn summoned_unique_skills(game_data: &config::GameDB, summoned_id: i32) -> Vec<i32> {
    game_data
        .summoned
        .get(summoned_id)
        .into_iter()
        .flat_map(|row| row.unique_skills.split(['#', '|', ',']))
        .filter_map(|value| value.trim().parse().ok())
        .filter(|value| *value > 0)
        .collect()
}

fn mapped_contract_buff(
    game_data: &config::GameDB,
    config_id: i32,
    ex_skill_level: i32,
    career: i32,
) -> Option<i32> {
    let value = &game_data.fight_const.get(config_id)?.value;
    let levels = value
        .split('|')
        .find_map(|entry| {
            entry
                .split_once('%')
                .filter(|(key, _)| key.parse() == Ok(career))
        })?
        .1;
    levels
        .split(',')
        .find_map(|entry| {
            entry
                .split_once(':')
                .filter(|(key, _)| key.parse() == Ok(ex_skill_level))
        })
        .or_else(|| {
            levels
                .split(',')
                .find_map(|entry| entry.split_once(':').filter(|(key, _)| *key == "0"))
        })?
        .1
        .parse()
        .ok()
}

impl BattleCatalog {
    pub(crate) fn hero_clue_id(&self, hero_id: i32, facets_id: i32) -> Option<i32> {
        self.game_data()
            .fight_move_clue
            .iter()
            .find(|row| {
                row.hero_id == hero_id && (row.facets_id == 0 || row.facets_id == facets_id)
            })
            .map(|row| row.clue_id)
    }
}

fn weekwalk_v2_custom_rules(custom_data: &[sonettobuf::CustomData]) -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct Payload {
        #[serde(rename = "ruleMap", default)]
        rule_map: RuleMap,
    }
    #[derive(Default, serde::Deserialize)]
    struct RuleMap {
        #[serde(rename = "defaultRule", default)]
        default_rule: Vec<String>,
        #[serde(rename = "chooseSkill", default)]
        choose_skill: Vec<String>,
    }
    let mut rules = Vec::new();
    for entry in custom_data {
        if entry.r#type != Some(sonettobuf::custom_data::CustomDataType::WeekwalkVer2 as i32) {
            continue;
        }
        let Some(raw) = entry.data.as_deref() else {
            continue;
        };
        let Ok(payload) = serde_json::from_str::<Payload>(raw) else {
            continue;
        };
        rules.extend(payload.rule_map.default_rule);
        rules.extend(payload.rule_map.choose_skill);
    }
    rules
}

pub(crate) fn act229_custom_rules(
    game_data: &config::GameDB,
    custom_data: &[sonettobuf::CustomData],
) -> Vec<crate::engine::fight::rules::ConfiguredBattleRule> {
    #[derive(serde::Deserialize)]
    struct Payload {
        #[serde(rename = "selectSkillIds", default)]
        select_skill_ids: Vec<i32>,
    }
    let mut rules = Vec::new();
    for entry in custom_data {
        if entry.r#type != Some(sonettobuf::custom_data::CustomDataType::Act229 as i32) {
            continue;
        }
        let Some(raw) = entry.data.as_deref() else {
            continue;
        };
        let Ok(payload) = serde_json::from_str::<Payload>(raw) else {
            continue;
        };
        for skill_entry_id in payload.select_skill_ids {
            let Some(row) = game_data.activity229_skill.get(skill_entry_id) else {
                continue;
            };
            let Some(side) = crate::engine::fight::rules::BattleRuleSide::from_id(row.rules_target)
            else {
                continue;
            };
            for spec in row.rules.split('|') {
                let Some((raw_type, raw_skill_id)) = spec.split_once('#') else {
                    continue;
                };
                let Some(rule_type) = raw_type
                    .parse()
                    .ok()
                    .and_then(crate::engine::fight::rules::AdditionRuleType::from_id)
                else {
                    continue;
                };
                let Some(skill_id) = raw_skill_id
                    .parse::<i32>()
                    .ok()
                    .filter(|id| game_data.skill.get(*id).is_some())
                else {
                    continue;
                };
                rules.push(crate::engine::fight::rules::ConfiguredBattleRule {
                    rule_id: row.id,
                    skill_id,
                    side,
                    rule_type,
                });
            }
        }
    }
    rules
}

impl std::fmt::Debug for BattleCatalog {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("BattleCatalog")
    }
}

#[cfg(test)]
mod tests;

pub(crate) mod atomic;
mod buff;
mod device;
mod entity;
mod load;
mod skill;

pub(crate) use device::configured_conduit_device;
pub use device::configured_conduit_device_id;
pub use device::configured_conduit_device_id_for_rank;
pub(crate) use device::configured_conduit_skill_ids;
pub(crate) use device::configured_conduit_skill_ids_for_rank;
pub(crate) use entity::configured_defender_reservation_count;
pub(crate) use entity::configured_ex_point_max;
pub(crate) use entity::configured_hero_ex_point;
pub(crate) use entity::configured_monster_toughness;
use load::configured_fight_version;
pub(crate) use load::configured_get_buff_triggers;
pub(crate) use load::configured_round_start_actions;
pub(crate) use load::configured_teaching_cards;
pub(crate) use load::configured_wave_start_actions;
pub(crate) use load::impromptu_definition;
use load::lingering_glow_attribute_buff;
#[cfg(test)]
use load::lingering_glow_attribute_origin;
use load::magic_circle_definition;
#[cfg(test)]
use load::parse_magic_circle_complex_effect;
use load::parse_upgrade_ids;
use load::parse_upgrade_pairs;
pub(crate) use rouge2::rouge2_entry_rule_skills;
#[cfg(test)]
pub(crate) use skill::card_enchant_current_hp_loss_permille;
pub use skill::configured_card_choices;
pub(crate) use skill::tuning_passive;

#[cfg(test)]
#[test]
fn win_targets_reject_trailing_fields_including_empty_fields() {
    for value in ["2#42", "3#42", "5#42#300", "7", "8#1#2", "9#42"] {
        assert!(BattleCatalog::parse_win_target(value).is_some(), "{value}");
        for suffix in ["#", "#1"] {
            assert!(BattleCatalog::parse_win_target(&format!("{value}{suffix}")).is_none());
        }
    }
}
