use std::collections::HashMap;

use super::{
    destiny::Destiny,
    input::{EquipmentBuildInput, HeroBuildInput},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PassiveSourceKind {
    #[default]
    Unknown,
    Insight,
    Psychube,
    Destiny,
    BattleRule,
    Tuning,
    Extra,
    Rank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PassiveSource {
    pub kind: PassiveSourceKind,
    /// Insight/skill level for `Insight`, destiny rank for `Destiny`.
    pub rank: i32,
    /// Destiny stone id for `Destiny`, equip id for `Psychube`.
    pub source_id: i32,
}

impl PassiveSource {
    pub fn new(kind: PassiveSourceKind) -> Self {
        Self {
            kind,
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PassiveSkill {
    pub skill_id: i32,
    pub source: PassiveSource,
}

pub struct Passive;

impl Passive {
    pub fn get(
        hero: &HeroBuildInput,
        equips: &[EquipmentBuildInput],
        destiny: Option<&HashMap<i32, i32>>,
    ) -> Vec<PassiveSkill> {
        Self::for_build(
            crate::catalog::BattleCatalog::global().game_data(),
            hero,
            equips,
            destiny,
        )
    }

    pub(crate) fn for_build(
        game: &config::GameDB,
        hero: &HeroBuildInput,
        equips: &[EquipmentBuildInput],
        destiny: Option<&HashMap<i32, i32>>,
    ) -> Vec<PassiveSkill> {
        let mut passives = Self::at_rank(game, hero.hero_id, hero.rank);
        Self::apply_upgrades(
            game,
            &mut passives,
            hero.hero_id,
            hero.ex_skill_level,
            destiny,
            hero.destiny_rank,
            hero.destiny_stone,
        );
        passives.extend(Self::destiny_level_passives(
            game,
            hero.destiny_stone,
            hero.destiny_rank,
        ));
        Self::apply_ex_level_exchanges(
            game,
            &mut passives,
            hero.destiny_stone,
            hero.destiny_rank,
            hero.ex_skill_level,
        );
        if let Some(gear) = game.equipped_gear(hero.hero_id, &hero.extra_str, hero.ex_skill_level) {
            if !gear.exchange_skills.trim().is_empty() {
                tracing::warn!(
                    hero_id = hero.hero_id,
                    exchange_skills = %gear.exchange_skills,
                    "gear exchangeSkills are not supported"
                );
            }
            passives.extend(
                gear.passive_skill
                    .split('|')
                    .filter_map(|id| id.trim().parse().ok())
                    .map(|skill_id| PassiveSkill {
                        skill_id,
                        source: PassiveSource::new(PassiveSourceKind::Extra),
                    }),
            );
        }
        // Added skills go in first: a later talent can exchange one an earlier talent added.
        passives.extend(
            game.talent_new_skills(hero.hero_id, &hero.extra_str, hero.ex_skill_level)
                .into_iter()
                .map(|skill_id| PassiveSkill {
                    skill_id,
                    source: PassiveSource::new(PassiveSourceKind::Extra),
                }),
        );
        let talents = game.talent_exchanges(hero.hero_id, &hero.extra_str, hero.ex_skill_level);
        for passive in &mut passives {
            passive.skill_id = super::skill::talent_exchange(passive.skill_id, &talents);
        }
        Self::extend_qte_group_passives(
            game,
            &mut passives,
            Destiny::qte_group_id(
                game,
                hero.hero_id,
                hero.ex_skill_level,
                hero.destiny_stone,
                hero.destiny_rank,
            ),
        );
        for equip in equips {
            passives.extend(Self::psychube_from(
                game,
                equip.equip_id,
                Some(equip.refine_level),
            ));
        }
        passives
    }

    pub fn for_config(
        hero_id: i32,
        psychube: Option<(i32, i32)>,
        destiny: Option<(i32, i32)>,
    ) -> Vec<PassiveSkill> {
        Self::configured(
            crate::catalog::BattleCatalog::global().game_data(),
            hero_id,
            psychube,
            destiny,
        )
    }

    pub fn configured(
        game: &config::GameDB,
        hero_id: i32,
        psychube: Option<(i32, i32)>,
        destiny: Option<(i32, i32)>,
    ) -> Vec<PassiveSkill> {
        let ex_level = game
            .skill_ex_level
            .iter()
            .filter(|row| row.hero_id == hero_id)
            .map(|row| row.skill_level)
            .max()
            .unwrap_or_default();
        Self::loadout(game, hero_id, ex_level, psychube, destiny)
    }

    pub fn for_loadout(
        hero_id: i32,
        ex_level: i32,
        psychube: Option<(i32, i32)>,
        destiny: Option<(i32, i32)>,
    ) -> Vec<PassiveSkill> {
        Self::loadout(
            crate::catalog::BattleCatalog::global().game_data(),
            hero_id,
            ex_level,
            psychube,
            destiny,
        )
    }

    fn loadout(
        game: &config::GameDB,
        hero_id: i32,
        ex_level: i32,
        psychube: Option<(i32, i32)>,
        destiny: Option<(i32, i32)>,
    ) -> Vec<PassiveSkill> {
        let (destiny_stone, destiny_rank) = destiny.unwrap_or_default();
        let destiny = Destiny::exchanges(game, destiny_stone, destiny_rank);
        let mut passives = Self::configured_roots(game, hero_id)
            .map(|(_, passive)| passive)
            .collect::<Vec<_>>();
        Self::push_rank_passives(game, &mut passives, hero_id, i32::MAX);
        Self::apply_upgrades(
            game,
            &mut passives,
            hero_id,
            ex_level,
            destiny.as_ref(),
            destiny_rank,
            destiny_stone,
        );
        passives.extend(Self::destiny_level_passives(
            game,
            destiny_stone,
            destiny_rank,
        ));
        Self::apply_ex_level_exchanges(game, &mut passives, destiny_stone, destiny_rank, ex_level);
        Self::extend_qte_group_passives(
            game,
            &mut passives,
            Destiny::qte_group_id(game, hero_id, ex_level, destiny_stone, destiny_rank),
        );
        if let Some((psychube_id, psychube_level)) = psychube {
            passives.extend(Self::psychube_from(game, psychube_id, Some(psychube_level)));
        }
        passives
    }

    pub fn for_ranked_loadout(
        hero_id: i32,
        rank: i32,
        ex_level: i32,
        psychube: Option<(i32, i32)>,
        destiny: Option<(i32, i32)>,
    ) -> Vec<PassiveSkill> {
        Self::ranked(
            crate::catalog::BattleCatalog::global().game_data(),
            hero_id,
            rank,
            ex_level,
            psychube,
            destiny,
        )
    }

    pub(crate) fn ranked(
        game: &config::GameDB,
        hero_id: i32,
        rank: i32,
        ex_level: i32,
        psychube: Option<(i32, i32)>,
        destiny: Option<(i32, i32)>,
    ) -> Vec<PassiveSkill> {
        let mut passives = Self::at_rank(game, hero_id, rank);
        let (destiny_stone, destiny_rank) = destiny.unwrap_or_default();
        let destiny = Destiny::exchanges(game, destiny_stone, destiny_rank);
        Self::apply_upgrades(
            game,
            &mut passives,
            hero_id,
            ex_level,
            destiny.as_ref(),
            destiny_rank,
            destiny_stone,
        );
        passives.extend(Self::destiny_level_passives(
            game,
            destiny_stone,
            destiny_rank,
        ));
        Self::apply_ex_level_exchanges(game, &mut passives, destiny_stone, destiny_rank, ex_level);
        Self::extend_qte_group_passives(
            game,
            &mut passives,
            Destiny::qte_group_id(game, hero_id, ex_level, destiny_stone, destiny_rank),
        );
        if let Some((psychube_id, psychube_level)) = psychube {
            passives.extend(Self::psychube_from(game, psychube_id, Some(psychube_level)));
        }
        passives
    }

    fn extend_qte_group_passives(
        game: &config::GameDB,
        passives: &mut Vec<PassiveSkill>,
        qte_group_id: Option<i32>,
    ) {
        let Some(group_id) = qte_group_id else {
            return;
        };
        let Some(row) = game
            .fight_qte_skillgroup
            .iter()
            .find(|row| row.qte_goup_id == group_id)
        else {
            return;
        };
        for skill_id in [row.passive_id1, row.passive_id2] {
            if skill_id > 0 && !passives.iter().any(|passive| passive.skill_id == skill_id) {
                passives.push(PassiveSkill {
                    skill_id,
                    source: PassiveSource::new(PassiveSourceKind::Extra),
                });
            }
        }
    }

    fn apply_ex_level_exchanges(
        game: &config::GameDB,
        passives: &mut [PassiveSkill],
        destiny_stone: i32,
        destiny_rank: i32,
        ex_level: i32,
    ) {
        for exchanges in Destiny::ex_level_exchanges(game, destiny_stone, destiny_rank, ex_level) {
            for passive in passives.iter_mut() {
                if let Some(&exchanged) = exchanges.get(&passive.skill_id) {
                    passive.skill_id = exchanged;
                    passive.source = PassiveSource {
                        kind: PassiveSourceKind::Destiny,
                        rank: destiny_rank,
                        source_id: destiny_stone,
                    };
                }
            }
        }
    }

    fn destiny_level_passives(
        game: &config::GameDB,
        destiny_stone: i32,
        destiny_rank: i32,
    ) -> impl Iterator<Item = PassiveSkill> + use<> {
        game.destiny_level_passives(destiny_stone, destiny_rank)
            .map(move |skill_id| PassiveSkill {
                skill_id,
                source: PassiveSource {
                    kind: PassiveSourceKind::Destiny,
                    rank: destiny_rank,
                    source_id: destiny_stone,
                },
            })
    }

    fn at_rank(game: &config::GameDB, hero_id: i32, rank: i32) -> Vec<PassiveSkill> {
        let insight_level = game
            .character_rank_passive_level(hero_id, rank)
            .unwrap_or_default();
        let mut passives = Vec::new();
        let mut slots = HashMap::new();
        for (group, passive) in Self::configured_roots(game, hero_id) {
            if passive.source.kind == PassiveSourceKind::Insight {
                if passive.source.rank > insight_level {
                    continue;
                }
                if group > 0 {
                    let slot = *slots.entry(group).or_insert(passives.len());
                    if let Some(previous) = passives.get_mut(slot) {
                        *previous = passive;
                        continue;
                    }
                }
            }
            passives.push(passive);
        }
        Self::push_rank_passives(game, &mut passives, hero_id, rank);
        passives
    }

    fn push_rank_passives(
        game: &config::GameDB,
        passives: &mut Vec<PassiveSkill>,
        hero_id: i32,
        rank: i32,
    ) {
        // Newer heroes also list their rank passive as the level-0 root.
        for skill_id in game.character_rank_passives(hero_id, rank) {
            if !passives.iter().any(|passive| passive.skill_id == skill_id) {
                passives.push(PassiveSkill {
                    skill_id,
                    source: PassiveSource::new(PassiveSourceKind::Rank),
                });
            }
        }
    }

    fn configured_roots(
        game: &config::GameDB,
        hero_id: i32,
    ) -> impl Iterator<Item = (i32, PassiveSkill)> {
        let mut rows = game
            .skill_passive_level
            .iter()
            .filter(|row| row.hero_id == hero_id && row.skill_passive != 0)
            .flat_map(|row| {
                // uiFilterSkill passives come with the row; the client only hides them.
                let hidden = row
                    .ui_filter_skill
                    .split('|')
                    .filter_map(|skill_id| skill_id.trim().parse().ok())
                    .map(|skill_id| (row.skill_level, 0, skill_id));
                std::iter::once((row.skill_level, row.skill_group, row.skill_passive)).chain(hidden)
            })
            .collect::<Vec<_>>();
        rows.sort_by_key(|(level, _, _)| if *level == 0 { i32::MAX } else { *level });
        rows.into_iter().map(|(level, group, skill_id)| {
            (
                group,
                PassiveSkill {
                    skill_id,
                    source: PassiveSource {
                        kind: if level == 0 {
                            PassiveSourceKind::Rank
                        } else {
                            PassiveSourceKind::Insight
                        },
                        rank: level,
                        source_id: 0,
                    },
                },
            )
        })
    }

    fn apply_upgrades(
        game: &config::GameDB,
        passives: &mut [PassiveSkill],
        hero_id: i32,
        ex_level: i32,
        destiny: Option<&HashMap<i32, i32>>,
        destiny_rank: i32,
        destiny_stone: i32,
    ) {
        let ex_map = Self::build_ex_map(game, hero_id, ex_level);
        for passive in passives {
            let upgraded = ex_map.get(&passive.skill_id);
            // A facet exchanges the Portrait-upgraded passive when it lists one for it.
            let exchanged = destiny.and_then(|map| {
                upgraded
                    .and_then(|upgraded| map.get(upgraded))
                    .or_else(|| map.get(&passive.skill_id))
            });
            if let Some(&overridden) = exchanged {
                passive.skill_id = overridden;
                passive.source = PassiveSource {
                    kind: PassiveSourceKind::Destiny,
                    rank: destiny_rank,
                    source_id: destiny_stone,
                };
            } else if let Some(&upgraded) = upgraded {
                passive.skill_id = upgraded;
            }
        }
    }

    pub(crate) fn psychube_from(
        game: &config::GameDB,
        equip_id: i32,
        skill_level: Option<i32>,
    ) -> Vec<PassiveSkill> {
        let mut rows = game.equip_skill.iter().filter(|row| row.id == equip_id);
        let row = if let Some(skill_level) = skill_level {
            rows.find(|row| row.skill_lv == skill_level)
        } else {
            rows.next()
        };
        let Some(row) = row else { return Vec::new() };
        let source = PassiveSource {
            kind: PassiveSourceKind::Psychube,
            rank: row.skill_lv,
            source_id: equip_id,
        };
        [row.skill, row.skill2]
            .into_iter()
            .filter(|skill_id| *skill_id != 0)
            .map(|skill_id| PassiveSkill { skill_id, source })
            .collect()
    }

    fn build_ex_map(game: &config::GameDB, hero_id: i32, ex_level: i32) -> HashMap<i32, i32> {
        let mut map = HashMap::new();

        for lvl in 1..=ex_level {
            if let Some(ex) = game
                .skill_ex_level
                .iter()
                .find(|s| s.hero_id == hero_id && s.skill_level == lvl)
            {
                for pair in ex.passive_skill.split('|') {
                    if let Some((d, a)) = pair.split_once('#')
                        && let (Ok(d), Ok(a)) = (d.parse::<i32>(), a.parse::<i32>())
                    {
                        map.insert(d, a);
                    }
                }
            }
        }

        map
    }
}

#[cfg(test)]
mod tests;
