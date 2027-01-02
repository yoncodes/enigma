use crate::{
    GameDB, character_cosume::CharacterCosume, character_data::CharacterData,
    character_destiny::CharacterDestiny,
    character_destiny_facets_consume::CharacterDestinyFacetsConsume,
    character_destiny_slots::CharacterDestinySlots, character_level::CharacterLevel,
    character_rank::CharacterRank, character_talent::CharacterTalent,
    character_voice::CharacterVoice, fight_eziozhuangbei::FightEziozhuangbei,
    hero3124_skill_talent::Hero3124SkillTalent, skin::Skin, talent_scheme::TalentScheme,
    talent_style_cost::TalentStyleCost,
};

// Server-authored (facets_id, level, skill_id): passives a Euphoria level adds that no client table
// links to it. Levels come from matching each skill's text to the level text; live start replies
// carry them except 309501511. Inferred: 307001743 (dev-note text). Numbers differ from the level
// text: 30090144, 30090145, 303901441, 31000421.
const DESTINY_LEVEL_PASSIVES: &[(i32, i32, i32)] = &[
    (300901, 2, 30090144),
    (300901, 3, 30090145),
    (300901, 4, 30090146),
    (303201, 1, 30320201),
    (303902, 1, 303901441),
    (304101, 1, 30410241),
    (304301, 3, 30430144),
    (304301, 4, 30430145),
    (304701, 2, 30470161),
    (304701, 3, 30470171),
    (304801, 1, 30480241),
    (304801, 3, 30480242),
    (305101, 1, 30510144),
    (305101, 2, 30510145),
    (305101, 3, 30510146),
    (305101, 4, 30510147),
    (305601, 1, 30560151),
    (305601, 3, 30560152),
    (305601, 4, 30560153),
    (306201, 1, 30620144),
    (306201, 4, 30620147),
    (306301, 1, 30630151),
    (306301, 2, 30630161),
    (306301, 3, 30630171),
    (306501, 3, 30650202),
    (306501, 4, 30650203),
    (307001, 1, 307001743),
    (307001, 2, 307001742),
    (307301, 1, 30730201),
    (307301, 4, 30730202),
    (307402, 1, 30740203),
    (307402, 1, 30740213),
    (307402, 3, 30740253),
    (307402, 4, 30740263),
    (307901, 3, 307903033),
    (308101, 1, 30810201),
    (308101, 2, 30810251),
    (308101, 4, 30810301),
    (308601, 1, 30864111),
    (308601, 2, 30864112),
    (308601, 3, 30864113),
    (308701, 1, 30870301),
    (308701, 2, 30870302),
    (308801, 1, 308801911),
    (308801, 1, 308801921),
    (308801, 3, 308802111),
    (309401, 3, 30941181),
    (309501, 2, 309501511),
    (309701, 1, 30970201),
    (310001, 4, 31000421),
    (311001, 1, 31100511),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CharacterVoiceType {
    GetSkin = 9,
    Summon = 11,
}

impl CharacterVoiceType {
    const fn id(self) -> i32 {
        self as i32
    }
}

impl TalentScheme {
    pub fn placements(&self) -> Option<Vec<(i32, i32, i32, i32)>> {
        self.talen_scheme
            .split('#')
            .map(|cube| {
                let mut parts = cube.split(',');
                let placement = (
                    parts.next()?.parse().ok()?,
                    parts.next()?.parse().ok()?,
                    parts.next()?.parse().ok()?,
                    parts.next()?.parse().ok()?,
                );
                parts.next().is_none().then_some(placement)
            })
            .collect()
    }
}

impl GameDB {
    pub fn max_faith(&self) -> i32 {
        self.friendless.iter().map(|row| row.friendliness).sum()
    }

    pub fn faith_percent(&self, faith: i32) -> i32 {
        let mut accumulated = 0;
        let mut percent = 0;

        for level in self.friendless.iter() {
            accumulated += level.friendliness;
            if faith < accumulated {
                return percent;
            }
            percent = level.percentage;
            if faith == accumulated {
                return percent;
            }
        }

        100
    }

    pub fn talent_scheme(&self, talent_id: i32, talent_mould: i32) -> Option<&TalentScheme> {
        self.talent_scheme
            .iter()
            .find(|row| row.talent_id == talent_id && row.talent_mould == talent_mould)
    }

    pub fn default_talent_scheme(&self, talent: &CharacterTalent) -> Option<&TalentScheme> {
        let star_mould = talent.exclusive.split('#').next()?.parse::<i32>().ok()?;
        self.talent_scheme.iter().find(|row| {
            row.talent_id == talent.talent_id
                && row.talent_mould == talent.talent_mould
                && row.star_mould == star_mould
        })
    }

    pub fn starting_character_level(&self, hero_id: i32) -> Option<&CharacterLevel> {
        self.character_level
            .iter()
            .filter(|row| row.hero_id == hero_id)
            .min_by_key(|row| row.level)
    }

    pub fn character_level(&self, hero_id: i32, level: i32) -> Option<&CharacterLevel> {
        self.character_level
            .iter()
            .find(|row| row.hero_id == hero_id && row.level == level)
    }

    pub fn character_rank_level_limit(&self, hero_id: i32, rank: i32) -> Option<i32> {
        self.character_rank(hero_id, rank)?
            .effect
            .split('|')
            .filter_map(|entry| entry.split_once('#'))
            .find_map(|(kind, value)| (kind == "1").then(|| value.parse().ok()).flatten())
    }

    pub fn character_rank_passive_level(&self, hero_id: i32, rank: i32) -> Option<i32> {
        self.character_rank(hero_id, rank)?
            .effect
            .split('|')
            .filter_map(|entry| entry.split_once('#'))
            .find_map(|(kind, value)| (kind == "2").then(|| value.parse().ok()).flatten())
    }

    pub fn character_rank_passives(&self, hero_id: i32, rank: i32) -> impl Iterator<Item = i32> {
        self.character_rank
            .iter()
            .filter(move |row| row.hero_id == hero_id && row.rank <= rank)
            .flat_map(|row| row.effect.split('|'))
            .filter_map(|entry| entry.split_once('#'))
            .filter_map(|(kind, value)| (kind == "5").then(|| value.parse().ok()).flatten())
    }

    pub fn destiny_level_passives(
        &self,
        facets_id: i32,
        rank: i32,
    ) -> impl Iterator<Item = i32> + use<> {
        DESTINY_LEVEL_PASSIVES
            .iter()
            .filter(move |(id, level, _)| *id == facets_id && *level <= rank)
            .map(|(_, _, skill_id)| *skill_id)
    }

    pub fn character_rank(&self, hero_id: i32, rank: i32) -> Option<&CharacterRank> {
        self.character_rank
            .iter()
            .find(|row| row.hero_id == hero_id && row.rank == rank)
    }

    pub fn character_level_cost(&self, rare: i32, level: i32) -> Option<&CharacterCosume> {
        self.character_cosume
            .iter()
            .find(|row| row.rare == rare && row.level == level)
    }

    pub fn max_character_level(&self) -> i32 {
        self.character_level
            .iter()
            .map(|row| row.level)
            .max()
            .unwrap_or_default()
    }

    pub fn starting_character_rank(&self, hero_id: i32) -> Option<&CharacterRank> {
        self.character_rank
            .iter()
            .filter(|row| row.hero_id == hero_id)
            .min_by_key(|row| row.rank)
    }

    pub fn character_talent(&self, hero_id: i32, talent_id: i32) -> Option<&CharacterTalent> {
        self.character_talent
            .iter()
            .find(|row| row.hero_id == hero_id && row.talent_id == talent_id)
    }

    pub fn character_voices(&self, hero_id: i32) -> impl Iterator<Item = &CharacterVoice> {
        self.character_voice
            .iter()
            .filter(move |row| row.hero_id == hero_id)
    }

    pub fn character_voices_of_type(
        &self,
        hero_id: i32,
        voice_type: CharacterVoiceType,
    ) -> impl Iterator<Item = &CharacterVoice> {
        self.character_voices(hero_id)
            .filter(move |row| row.r#type == voice_type.id())
    }

    pub fn character_unlock_item(&self, hero_id: i32, item_id: i32) -> Option<&CharacterData> {
        self.character_data.iter().find(|row| {
            row.hero_id == hero_id
                && row.id == item_id
                && matches!(row.r#type, 2 | 3)
                && !row.unlock_rewards.is_empty()
        })
    }

    pub fn character_destiny(&self, hero_id: i32) -> Option<&CharacterDestiny> {
        self.character_destiny
            .iter()
            .find(|row| row.hero_id == hero_id)
    }

    pub fn character_destiny_slot(
        &self,
        slots_id: i32,
        stage: i32,
        node: i32,
    ) -> Option<&CharacterDestinySlots> {
        self.character_destiny_slots
            .iter()
            .find(|row| row.slots_id == slots_id && row.stage == stage && row.node == node)
    }

    pub fn character_destiny_stone_cost(
        &self,
        stone_id: i32,
    ) -> Option<&CharacterDestinyFacetsConsume> {
        self.character_destiny_facets_consume
            .iter()
            .find(|row| row.facets_id == stone_id)
    }

    pub fn has_character_weapon(
        &self,
        hero_id: i32,
        main_id: i32,
        sub_id: i32,
        skill_level: i32,
    ) -> bool {
        self.gear_rows(hero_id).any(|row| {
            row.first_id == main_id && row.second_id == sub_id && row.skill_level == skill_level
        })
    }

    /// Gear rows a hero can equip. The table has no hero column and the
    /// resource kind in `uniqueSkill_point` is not an owner; like the client,
    /// the table belongs to Ezio.
    pub fn gear_rows(&self, hero_id: i32) -> impl Iterator<Item = &FightEziozhuangbei> {
        const GEAR_HERO: i32 = 3123;
        self.fight_eziozhuangbei
            .iter()
            .filter(move |_| hero_id == GEAR_HERO)
    }

    /// Gear row selected by a hero's `extraStr` ("first#second").
    pub fn equipped_gear(
        &self,
        hero_id: i32,
        extra_str: &str,
        skill_level: i32,
    ) -> Option<&FightEziozhuangbei> {
        let mut ids = extra_str.split('#').map(|id| id.trim().parse::<i32>().ok());
        let first = ids.next().flatten().filter(|id| *id > 0)?;
        let second = ids.next().flatten().unwrap_or(0);
        self.gear_rows(hero_id).find(|row| {
            row.first_id == first && row.second_id == second && row.skill_level == skill_level
        })
    }

    /// Talent-tree rows a hero can light. Like the client, the table belongs
    /// to Kassandra.
    pub fn talent_tree_rows(&self, hero_id: i32) -> impl Iterator<Item = &Hero3124SkillTalent> {
        const TALENT_TREE_HERO: i32 = 3124;
        self.hero3124_skill_talent
            .iter()
            .filter(move |_| hero_id == TALENT_TREE_HERO)
    }

    /// Talents lit in a hero's `extraStr` ("sub#id,id|sub#id"), in talent-id
    /// order, which is the order the client applies their skill exchanges.
    pub fn lit_talents(&self, hero_id: i32, extra_str: &str) -> Vec<&Hero3124SkillTalent> {
        let lit = extra_str
            .split('|')
            .filter_map(|group| group.split_once('#'))
            .flat_map(|(_, ids)| ids.split(','))
            .filter_map(|id| id.trim().parse::<i32>().ok())
            .collect::<std::collections::BTreeSet<_>>();
        let mut rows = self
            .talent_tree_rows(hero_id)
            .filter(|row| lit.contains(&row.talent_id))
            .collect::<Vec<_>>();
        rows.sort_by_key(|row| row.talent_id);
        rows
    }

    pub fn talent_skills_at(row: &Hero3124SkillTalent, skill_level: i32) -> (&str, &str) {
        match skill_level {
            0 => (&row.new_skills0, &row.exchange_skills0),
            1 => (&row.new_skills1, &row.exchange_skills1),
            2 => (&row.new_skills2, &row.exchange_skills2),
            3 => (&row.new_skills3, &row.exchange_skills3),
            4 => (&row.new_skills4, &row.exchange_skills4),
            5 => (&row.new_skills5, &row.exchange_skills5),
            _ => ("", ""),
        }
    }

    pub fn talent_exchanges(
        &self,
        hero_id: i32,
        extra_str: &str,
        skill_level: i32,
    ) -> Vec<(i32, i32)> {
        self.lit_talents(hero_id, extra_str)
            .into_iter()
            .flat_map(|row| Self::talent_skills_at(row, skill_level).1.split('|'))
            .filter_map(|pair| {
                let (from, to) = pair.split_once('#')?;
                Some((from.trim().parse().ok()?, to.trim().parse().ok()?))
            })
            .collect()
    }

    pub fn talent_new_skills(&self, hero_id: i32, extra_str: &str, skill_level: i32) -> Vec<i32> {
        self.lit_talents(hero_id, extra_str)
            .into_iter()
            .flat_map(|row| Self::talent_skills_at(row, skill_level).0.split('#'))
            .filter_map(|id| id.trim().parse().ok())
            .collect()
    }

    /// Talent points a hero has at a rank; `fight_const` 52 lists "rank#points".
    pub fn talent_points(&self, rank: i32) -> i32 {
        const TALENT_POINTS: i32 = 52;
        self.fight_const
            .get(TALENT_POINTS)
            .map(|row| {
                row.value
                    .split('|')
                    .filter_map(|entry| entry.split_once('#'))
                    .filter_map(|(at, points)| {
                        Some((at.parse::<i32>().ok()?, points.parse::<i32>().ok()?))
                    })
                    .filter(|(at, _)| *at <= rank)
                    .map(|(_, points)| points)
                    .sum()
            })
            .unwrap_or_default()
    }

    /// Rank that unlocks a gear slot; `fight_const` 53 (first) and 54 (second).
    pub fn gear_slot_unlock_rank(&self, second: bool) -> Option<i32> {
        let id = if second { 54 } else { 53 };
        self.fight_const.get(id)?.value.trim().parse().ok()
    }

    pub fn hero_skill_talent(&self, sub_id: i32, level: i32) -> Option<&Hero3124SkillTalent> {
        self.hero3124_skill_talent
            .iter()
            .find(|row| row.sub == sub_id && row.level == level)
    }

    pub fn hero_skill_talent_level(&self, sub_id: i32, talent_id: i32) -> Option<i32> {
        self.hero3124_skill_talent
            .iter()
            .find(|row| row.sub == sub_id && row.talent_id == talent_id)
            .map(|row| row.level)
    }

    pub fn default_character_skin(&self, hero_id: i32) -> Option<&Skin> {
        self.skin
            .iter()
            .filter(|row| row.character_id == hero_id)
            .min_by_key(|row| row.id)
    }

    pub fn talent_style_cost(&self, hero_id: i32, style_id: i32) -> Option<&TalentStyleCost> {
        self.talent_style_cost
            .iter()
            .find(|row| row.hero_id == hero_id && row.style_id == style_id)
    }
}
