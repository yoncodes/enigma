use super::*;

fn configured_unique_skill_point(
    game_data: &config::GameDB,
    hero_id: i32,
    rank: i32,
) -> Option<&str> {
    game_data
        .character_rank_replace
        .get(hero_id)
        .filter(|_| rank > 2)
        .map(|row| row.unique_skill_point.as_str())
        .or_else(|| {
            game_data
                .character
                .get(hero_id)
                .map(|row| row.unique_skill_point.as_str())
        })
}

pub(crate) fn configured_hero_ex_point(
    game_data: &config::GameDB,
    hero_id: i32,
    rank: i32,
    destiny_stone: i32,
    destiny_rank: i32,
) -> anyhow::Result<Option<(crate::engine::manager::ex_point::ExPointKind, i32)>> {
    crate::engine::entity::destiny::Destiny::unique_skill_point(
        game_data,
        destiny_stone,
        destiny_rank,
    )
    .or_else(|| configured_unique_skill_point(game_data, hero_id, rank))
    .filter(|spec| !spec.trim().is_empty())
    .map(crate::engine::manager::ex_point::parse_unique_skill_point)
    .transpose()
}

pub(crate) fn configured_ex_point_max(
    game_data: &config::GameDB,
    explicit_max: Option<i32>,
    model_id: Option<i32>,
    level: i32,
) -> Option<i32> {
    if let Some(max) = explicit_max.filter(|max| *max > 0) {
        return Some(max);
    }

    let model_id = model_id?;
    let rank = crate::engine::entity::stats::configured_rank(game_data, model_id, level);
    if let Some(spec) = configured_unique_skill_point(game_data, model_id, rank) {
        let (_, maximum) = crate::engine::manager::ex_point::parse_unique_skill_point(spec)
            .expect("configured unique skill point must be type#positive_maximum");
        return Some(maximum);
    }

    let monster = game_data.monster.get(model_id)?;
    let max = game_data
        .monster_skill_template
        .get(monster.skill_template)?
        .unique_skill_point;
    Some(max.max(0))
}

pub(crate) fn configured_monster_toughness(
    game_data: &config::GameDB,
    model_id: i32,
    max_hp: i32,
) -> Option<(i32, i32)> {
    let raw = &game_data.monster.get(model_id)?.toughness;
    let mut parts = raw.split('#').filter_map(|value| value.parse::<i32>().ok());
    let amount = parts.next()?;
    let points = parts.next()?.max(0);
    let show_type = parts.next().unwrap_or_default();
    let segment = match show_type {
        0 => amount,
        1 => (i64::from(max_hp.max(0)) * i64::from(amount) / 1000).clamp(0, i64::from(i32::MAX))
            as i32,
        _ => return None,
    };
    (segment > 0 && points > 0).then_some((segment, points))
}

pub(crate) fn configured_defender_reservation_count(
    game_data: &config::GameDB,
    fight: &sonettobuf::Fight,
) -> usize {
    defender_wave_offsets(game_data, fight).end
}

// Wave entry and summons must agree on the whole occupied range, including
// negative aid IDs, waiting reserves, special entities and later waves.
fn defender_wave_offsets(
    game_data: &config::GameDB,
    fight: &sonettobuf::Fight,
) -> std::ops::Range<usize> {
    let Some(battle) = game_data.battle.get(fight.battle_id.unwrap_or_default()) else {
        return 0..0;
    };
    let wave = fight.cur_wave.unwrap_or(1).max(1) as usize;
    let mut dealt = 0;
    let mut pending = 0;
    for (index, id) in battle.monster_group_ids.split('#').enumerate() {
        let Some(group) = id
            .parse()
            .ok()
            .and_then(|id| game_data.monster_group.get(id))
        else {
            continue;
        };
        let count = group
            .monster
            .split('#')
            .filter(|id| id.parse::<i32>().is_ok())
            .count();
        if index < wave {
            dealt += count;
        } else {
            pending += count;
        }
    }
    fn indices(team: &sonettobuf::FightTeam) -> impl Iterator<Item = usize> + '_ {
        team.entitys
            .iter()
            .chain(&team.sub_entitys)
            .chain(&team.sp_entitys)
            .chain(&team.sp_fight_entities)
            .filter_map(|entity| entity.uid.filter(|uid| *uid < 0))
            .map(|uid| uid.unsigned_abs() as usize)
    }
    let mut offset = fight
        .defender
        .iter()
        .flat_map(indices)
        .max()
        .unwrap_or_default()
        .max(dealt);
    // A supporter beyond the final wave must not shift otherwise free slots.
    let mut allies = fight.attacker.iter().flat_map(indices).collect::<Vec<_>>();
    allies.sort_unstable();
    for index in allies {
        if index > offset && index <= offset + pending {
            offset = index;
        }
    }
    offset..offset + pending
}

impl BattleCatalog {
    pub(crate) fn monster_toughness(self, model_id: i32, max_hp: i32) -> Option<(i32, i32)> {
        configured_monster_toughness(self.game_data, model_id, max_hp)
    }

    pub(crate) fn entity_ex_point_max(
        self,
        explicit_max: Option<i32>,
        model_id: Option<i32>,
        level: i32,
    ) -> Option<i32> {
        configured_ex_point_max(self.game_data, explicit_max, model_id, level)
    }

    pub(crate) fn career_multiplier(self, source: i32, target: i32) -> i32 {
        let Some(row) = self.game_data.fight_effect.get(source) else {
            return 1000;
        };
        match target {
            1 => row.career1,
            2 => row.career2,
            3 => row.career3,
            4 => row.career4,
            5 => row.career5,
            6 => row.career6,
            7 => row.career7,
            8 => row.career8,
            _ => 1000,
        }
    }

    pub(crate) fn strongest_career_multiplier(self, source: i32) -> i32 {
        let Some(row) = self.game_data.fight_effect.get(source) else {
            return 1000;
        };
        [
            row.career1,
            row.career2,
            row.career3,
            row.career4,
            row.career5,
            row.career6,
            row.career7,
            row.career8,
        ]
        .into_iter()
        .max()
        .unwrap_or(1000)
    }

    pub(crate) fn next_wave_uid_offset(self, fight: &sonettobuf::Fight) -> usize {
        defender_wave_offsets(self.game_data, fight).start
    }

    pub(crate) fn defender_reservation_count(self, fight: &sonettobuf::Fight) -> usize {
        configured_defender_reservation_count(self.game_data, fight)
    }

    pub(crate) fn careers(self, career: i32) -> Vec<i32> {
        self.game_data
            .fight_effect_group
            .get(career)
            .map(|group| {
                group
                    .career
                    .split('#')
                    .filter_map(|value| value.parse().ok())
                    .collect::<Vec<_>>()
            })
            .filter(|careers| !careers.is_empty())
            .unwrap_or_else(|| vec![career])
    }

    pub(crate) fn model_label(self, model_id: i32) -> i32 {
        self.game_data
            .monster
            .get(model_id)
            .map(|monster| monster.label)
            .unwrap_or_default()
    }

    pub(crate) fn entity_damage_type(self, model_id: i32, entity_type: Option<i32>) -> i32 {
        match entity_type {
            Some(1) => self
                .game_data
                .character
                .get(model_id)
                .map(|row| row.dmg_type)
                .unwrap_or_default(),
            Some(5) => self
                .game_data
                .tower_assist_boss
                .all()
                .iter()
                .find(|row| row.boss_id == model_id)
                .map(|row| row.dmg_type)
                .unwrap_or_default(),
            _ => self
                .game_data
                .monster
                .get(model_id)
                .and_then(|monster| {
                    self.game_data
                        .monster_skill_template
                        .get(monster.skill_template)
                })
                .map(|row| row.dmg_type)
                .unwrap_or_default(),
        }
    }

    pub(crate) fn resistance_id_for_act(self, act_type: &str) -> Option<i32> {
        self.game_data.resistances_const.iter().find_map(|row| {
            let (name, id) = row.value.split_once('#')?;
            // Upstream `resistances_const` row 9 spells `Pertrified#403` while `buff_act` 402 is `Petrified`.
            let matched = name == act_type || (name == "Pertrified" && act_type == "Petrified");
            matched.then(|| id.parse().ok()).flatten()
        })
    }

    pub(crate) fn control_resilience_duration(self) -> i32 {
        self.game_data
            .resistances_const
            .get(6)
            .and_then(|row| row.value.parse().ok())
            .unwrap_or(2)
    }

    pub(crate) fn monster_resistances(self, model_id: i32) -> Option<MonsterResistances> {
        let monster = self.game_data.monster.get(model_id)?;
        let template = self
            .game_data
            .monster_skill_template
            .get(monster.skill_template)?;
        let resistance = self
            .game_data
            .resistances_attribute
            .get(template.resistance)?;
        Some(MonsterResistances {
            dizzy: resistance.dizzy,
            sleep: resistance.sleep,
            petrified: resistance.petrified,
            frozen: resistance.frozen,
            disarm: resistance.disarm,
            forbid: resistance.forbid,
            seal: resistance.seal,
            cant_get_exskill: resistance.cant_get_exskill,
            del_ex_point: resistance.del_ex_point,
            stress_up: resistance.stress_up,
            control_resilience: resistance.control_resilience,
            del_ex_point_resilience: resistance.del_ex_point_resilience,
            stress_up_resilience: resistance.stress_up_resilience,
            charm: resistance.charm,
        })
    }

    pub(crate) fn entity_base_technic(
        self,
        model_id: i32,
        level: i32,
        entity_type: Option<i32>,
        fallback: i32,
    ) -> i32 {
        if entity_type != Some(1) {
            return fallback;
        }
        self.game_data
            .character_level
            .iter()
            .find(|row| row.hero_id == model_id && row.level == level)
            .map(|row| row.technic)
            .unwrap_or(fallback)
    }

    pub(crate) fn assist_boss_ex_attributes(
        self,
        model_id: i32,
        entity_type: Option<i32>,
        team_level: i32,
    ) -> Option<EntityExAttributes> {
        if entity_type != Some(5) || team_level <= 0 {
            return None;
        }
        self.game_data
            .tower_assist_attribute
            .iter()
            .find(|row| row.boss_id == model_id && row.team_level == team_level)
            .map(|row| EntityExAttributes {
                crit_rate: row.cri,
                crit_dmg: row.cri_dmg,
                ..EntityExAttributes::default()
            })
    }

    pub(crate) fn entity_ex_attributes(
        self,
        model_id: i32,
        level: Option<i32>,
        entity_type: Option<i32>,
    ) -> EntityExAttributes {
        if entity_type == Some(1) {
            return self
                .game_data
                .character_level
                .iter()
                .find(|row| row.hero_id == model_id && row.level == level.unwrap_or_default())
                .map(|row| EntityExAttributes {
                    crit_rate: row.cri,
                    crit_resist: row.recri,
                    crit_dmg: row.cri_dmg,
                    crit_def: row.cri_def,
                    add_dmg: row.add_dmg,
                    drop_dmg: row.drop_dmg,
                })
                .unwrap_or_default();
        }
        let Some(monster) = self.game_data.monster.get(model_id) else {
            return EntityExAttributes::default();
        };
        if let Some(stats) = crate::engine::entity::stats::monster_instance_ex_stats(
            self.game_data,
            model_id,
            level.unwrap_or_default(),
        ) {
            return EntityExAttributes {
                crit_rate: stats.cri,
                crit_resist: stats.recri,
                crit_dmg: stats.cri_dmg,
                crit_def: stats.cri_def,
                add_dmg: stats.add_dmg,
                drop_dmg: stats.drop_dmg,
            };
        }
        let level = level.unwrap_or(monster.level_true);
        let template_id = if monster.template != 0 {
            monster.template
        } else {
            monster.id
        };
        self.game_data
            .monster_template
            .get(template_id)
            .map(|row| EntityExAttributes {
                crit_rate: row.cri + row.cri_grow * level,
                crit_resist: row.recri + row.recri_grow * level,
                crit_dmg: row.cri_dmg + row.cri_dmg_grow * level,
                crit_def: row.cri_def + row.cri_def_grow * level,
                add_dmg: row.add_dmg + row.add_dmg_grow * level,
                drop_dmg: row.drop_dmg + row.drop_dmg_grow * level,
            })
            .unwrap_or_default()
    }
}
