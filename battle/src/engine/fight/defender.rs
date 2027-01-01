use anyhow::Result;
use sonettobuf::{EquipRecord, FightEntityInfo, FightTeam, PowerInfo};

use super::team::Team;
use crate::engine::entity::{
    builder::{EntityBuilder, parse_power_specs},
    skill::parse_skill_group,
};

pub struct Defender;

pub struct DefenderSetup {
    pub max_round: i32,
    pub team: FightTeam,
    pub attacker_sp_entitys: Vec<FightEntityInfo>,
    pub attacker_sp_fight_entities: Vec<FightEntityInfo>,
}

impl Defender {
    #[cfg(test)]
    pub fn get(battle_id: i32, uid_offset: usize) -> Result<DefenderSetup> {
        Self::configured(
            crate::catalog::BattleCatalog::global(),
            battle_id,
            uid_offset,
        )
    }

    pub(crate) fn configured(
        catalog: crate::catalog::BattleCatalog,
        battle_id: i32,
        uid_offset: usize,
    ) -> Result<DefenderSetup> {
        let game_data = catalog.game_data();
        let battle = game_data
            .battle
            .get(battle_id)
            .ok_or_else(|| anyhow::anyhow!("Battle {} not found", battle_id))?;

        let monster_max = battle.monster_max as usize;
        let player_max = battle.player_max as usize;
        let group_id = battle
            .monster_group_ids
            .split('#')
            .next()
            .and_then(|id| id.parse::<i32>().ok())
            .ok_or_else(|| anyhow::anyhow!("No monster group in battle {}", battle_id))?;
        let group = game_data
            .monster_group
            .get(group_id)
            .ok_or_else(|| anyhow::anyhow!("MonsterGroup {} not found", group_id))?;
        let (entitys, sub_entitys) =
            Self::build_wave(catalog, group_id, monster_max, 2, uid_offset)?;
        // Reserve the full opening roster, including enemies waiting off the field.
        let mut next_uid_index = uid_offset + monster_max.max(entitys.len() + sub_entitys.len());
        let mut build_specials =
            |raw: &str, team_type: i32, position_offset: usize| -> Result<Vec<FightEntityInfo>> {
                monster_ids(raw)
                    .into_iter()
                    .enumerate()
                    .map(|(index, monster_id)| {
                        let entity = Self::build_enemy(
                            catalog,
                            monster_id,
                            next_uid_index,
                            (position_offset + index + 1) as i32,
                            team_type,
                        )?;
                        next_uid_index += 1;
                        Ok(entity)
                    })
                    .collect()
            };
        let defender_sp_entitys = build_specials(&group.sp_monster, 2, monster_max)?;
        let attacker_sp_entitys = build_specials(&group.sp_supporter, 1, player_max)?;
        let defender_sp_fight_entities = build_specials(&group.sp2_monster, 2, monster_max)?;
        let attacker_sp_fight_entities = build_specials(&group.sp2_supporter, 1, player_max)?;
        let mut team = Team::build(
            entitys,
            sub_entitys,
            EntityBuilder::player(0, 2),
            Some(0),
            Some(0),
            vec![],
        );
        team.sp_entitys = defender_sp_entitys;
        team.sp_fight_entities = defender_sp_fight_entities;
        Ok(DefenderSetup {
            max_round: battle.max_round,
            team,
            attacker_sp_entitys,
            attacker_sp_fight_entities,
        })
    }

    #[cfg(test)]
    pub(crate) fn build_wave_entities(
        group_id: i32,
        monster_max: usize,
        team_type: i32,
        uid_offset: usize,
    ) -> Result<(Vec<FightEntityInfo>, Vec<FightEntityInfo>)> {
        Self::build_wave(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            group_id,
            monster_max,
            team_type,
            uid_offset,
        )
    }

    pub(crate) fn build_wave(
        catalog: crate::catalog::BattleCatalog,
        group_id: i32,
        monster_max: usize,
        team_type: i32,
        uid_offset: usize,
    ) -> Result<(Vec<FightEntityInfo>, Vec<FightEntityInfo>)> {
        let game_data = catalog.game_data();
        let group = game_data
            .monster_group
            .get(group_id)
            .ok_or_else(|| anyhow::anyhow!("MonsterGroup {} not found", group_id))?;
        let monster_ids = monster_ids(&group.monster);

        let mut entitys = Vec::new();
        for (idx, monster_id) in monster_ids.iter().take(monster_max).enumerate() {
            entitys.push(Self::build_enemy(
                catalog,
                *monster_id,
                uid_offset + idx,
                (idx + 1) as i32,
                team_type,
            )?);
        }

        let mut sub_entitys = Vec::new();
        for (i, monster_id) in monster_ids.iter().skip(monster_max).enumerate() {
            let idx = monster_max + i;
            sub_entitys.push(Self::build_enemy(
                catalog,
                *monster_id,
                uid_offset + idx,
                -((i + 1) as i32),
                team_type,
            )?);
        }

        Ok((entitys, sub_entitys))
    }

    fn build_enemy(
        catalog: crate::catalog::BattleCatalog,
        monster_id: i32,
        idx: usize,
        position: i32,
        team_type: i32,
    ) -> Result<FightEntityInfo> {
        let uid = -((idx + 1) as i64);
        Self::build_monster(catalog, monster_id, uid, position, team_type)
    }

    #[cfg(test)]
    pub(crate) fn test_monster(
        monster_id: i32,
        uid: i64,
        position: i32,
        team_type: i32,
    ) -> Result<FightEntityInfo> {
        Self::build_monster(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            monster_id,
            uid,
            position,
            team_type,
        )
    }

    pub(crate) fn build_monster(
        catalog: crate::catalog::BattleCatalog,
        monster_id: i32,
        uid: i64,
        position: i32,
        team_type: i32,
    ) -> Result<FightEntityInfo> {
        let game_data = catalog.game_data();
        let monster = game_data
            .monster
            .get(monster_id)
            .ok_or_else(|| anyhow::anyhow!("Monster {} not found", monster_id))?;
        let skill_template = game_data
            .monster_skill_template
            .get(monster.skill_template)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Monster skill template {} not found",
                    monster.skill_template
                )
            })?;
        let level = if monster.level_true != 0 {
            monster.level_true
        } else {
            monster.level
        };

        let stats =
            crate::engine::entity::stats::configured_monster_stats(game_data, monster_id, level)
                .ok_or_else(|| anyhow::anyhow!("Monster stats {} not found", monster_id))?;
        let mut attr = stats.base();
        attr.multi_hp_num = Some(monster_hp_segment_count(
            game_data.monster_instance.get(skill_template.instance),
            game_data.monster_template.get(monster.template),
        ));
        let career = if monster.career == 0 {
            skill_template.career
        } else {
            monster.career
        };
        let weak_careers = match monster_ids(&monster.career_weak) {
            ids if !ids.is_empty() => ids,
            _ => monster_ids(&skill_template.career_weak),
        };
        let (toughness_value, toughness_point) = catalog
            .monster_toughness(monster_id, attr.hp.unwrap_or_default())
            .map(|(value, point)| (Some(value), Some(point)))
            .unwrap_or_default();

        Ok(FightEntityInfo {
            uid: Some(uid),
            model_id: Some(monster.id),
            skin: Some(monster.skin_id),
            position: Some(position),
            entity_type: Some(2),
            user_id: Some(0),
            ex_point: Some(monster.initial_unique_skill_point),
            ex_point_max: Some(skill_template.unique_skill_point),
            level: Some(level),
            current_hp: attr.hp,
            attr: Some(attr),
            base_attr: Some(attr),
            skill_group1: parse_skill_group(&skill_template.active_skill, 1),
            skill_group2: parse_skill_group(&skill_template.active_skill, 2),
            passive_skill: parse_passives(&skill_template.passive_skill)
                .into_iter()
                .take(monster.passive_skill_count.max(0) as usize)
                .chain(parse_passives(&monster.passive_skills_ex))
                .chain(game_data.toughness_passive_skills(monster.toughness_skill))
                .collect(),
            ex_skill: Some(
                skill_template
                    .unique_skill
                    .split('#')
                    .next()
                    .and_then(|s| s.parse::<i32>().ok())
                    .unwrap_or(0),
            ),
            shield_value: Some(0),
            expoint_max_add: Some(0),
            buff_harm_statistic: Some(0),
            equip_uid: Some(0),
            trial_equip: Some(EquipRecord::default()),
            ex_skill_level: Some(0),
            power_infos: monster_power_infos(&skill_template.power_max),
            ex_skill_point_change: Some(0),
            team_type: Some(team_type),
            enhance_info_box: Some(sonettobuf::EnhanceInfoBox {
                uid: Some(uid),
                can_upgrade_ids: vec![],
                upgraded_options: vec![],
            }),
            trial_id: Some(0),
            career: Some(career),
            status: Some(0),
            guard: Some(-1),
            sub_cd: Some(0),
            ex_point_type: Some(0),
            destiny_stone: Some(0),
            destiny_rank: Some(0),
            custom_unit_id: Some(0),
            weak_careers,
            toughness_value,
            toughness_point,
            is_broken: toughness_value.map(|_| false),
            ..Default::default()
        })
    }
}

pub(crate) fn monster_ids(value: &str) -> Vec<i32> {
    value
        .split('#')
        .filter_map(|value| value.parse().ok())
        .collect()
}

fn monster_hp_segment_count(
    instance: Option<&config::monster_instance::MonsterInstance>,
    template: Option<&config::monster_template::MonsterTemplate>,
) -> i32 {
    if let Some(instance) = instance.filter(|row| row.multi_hp > 1) {
        return instance.multi_hp;
    }
    let count = template.map_or(0, |row| row.multi_hp.split('#').count() as i32);
    if count > 1 { count } else { 0 }
}

fn parse_passives(value: &str) -> Vec<i32> {
    value
        .split(['#', '|'])
        .filter_map(|s| s.trim().parse::<i32>().ok())
        .collect()
}

fn monster_power_infos(value: &str) -> Vec<PowerInfo> {
    parse_power_specs(value)
        .into_iter()
        .filter(|(_, max)| *max > 0)
        .map(|(power_id, max)| PowerInfo {
            power_id: Some(power_id),
            num: Some(0),
            max: Some(max),
        })
        .collect()
}

#[cfg(test)]
mod tests;
