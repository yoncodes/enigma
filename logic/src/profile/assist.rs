use super::ProfileManager;
use crate::error::AppError;
use database::{
    db::game::{
        player_infos::{self, PlayerInfoData},
        role_badge,
    },
    models::game::heros::{HeroData, UserHeroModel},
};
use sonettobuf::AssistHeroInfo;
use sqlx::SqlitePool;
use std::collections::BTreeMap;

impl ProfileManager {
    pub async fn assist_hero(
        &self,
        db: &SqlitePool,
        hero_id: i32,
        is_friend: bool,
    ) -> Result<Option<(i32, AssistHeroInfo)>, AppError> {
        let hero = match UserHeroModel::new(self.player_id, db.clone())
            .get_hero(hero_id)
            .await
        {
            Ok(hero) => hero,
            Err(_) => return Ok(None),
        };
        let Some(player) = player_infos::get_player_info_data(db, self.player_id).await? else {
            return Ok(None);
        };
        build_assist_hero_info(db, self.player_id, &player, hero, is_friend).await
    }

    pub async fn assist_roster(
        &self,
        db: &SqlitePool,
        is_friend: bool,
    ) -> Result<Vec<(i32, AssistHeroInfo)>, AppError> {
        let Some(player) = player_infos::get_player_info_data(db, self.player_id).await? else {
            return Ok(Vec::new());
        };
        let heroes = UserHeroModel::new(self.player_id, db.clone())
            .get_all_heroes()
            .await?;
        let mut best_by_career = BTreeMap::<i32, HeroData>::new();
        for hero in heroes {
            let Some(character) = config::configs::get().character.get(hero.record.hero_id) else {
                continue;
            };
            let replace = best_by_career.get(&character.career).is_none_or(|current| {
                (hero.record.rank, hero.record.level, hero.record.uid)
                    > (
                        current.record.rank,
                        current.record.level,
                        current.record.uid,
                    )
            });
            if replace {
                best_by_career.insert(character.career, hero);
            }
        }
        let mut roster = Vec::with_capacity(best_by_career.len());
        for hero in best_by_career.into_values() {
            if let Some(entry) =
                build_assist_hero_info(db, self.player_id, &player, hero, is_friend).await?
            {
                roster.push(entry);
            }
        }
        Ok(roster)
    }
}

async fn build_assist_hero_info(
    db: &SqlitePool,
    player_id: i64,
    player: &PlayerInfoData,
    hero: HeroData,
    is_friend: bool,
) -> Result<Option<(i32, AssistHeroInfo)>, AppError> {
    let Some(character) = config::configs::get().character.get(hero.record.hero_id) else {
        return Ok(None);
    };
    let template = hero
        .talent_templates
        .iter()
        .find(|(template, _)| template.template_id == hero.record.use_talent_template_id)
        .or_else(|| hero.talent_templates.first());
    let cubes = template
        .filter(|(_, cubes)| !cubes.is_empty())
        .map(|(_, cubes)| cubes.as_slice())
        .unwrap_or(&hero.talent_cubes);
    let talent_cube_infos = cubes.iter().cloned().map(Into::into).collect();
    let style = template
        .map(|(template, _)| template.style)
        .unwrap_or_default();

    let role_badge_ids = role_badge::get_wears_for_hero(db, player_id, hero.record.uid)
        .await?
        .into_iter()
        .filter_map(|wear| wear.badge_id.filter(|id| *id > 0))
        .collect();

    Ok(Some((
        character.career,
        AssistHeroInfo {
            hero_uid: Some(hero.record.uid),
            user_id: Some(player_id),
            name: Some(player.user_info.username.clone()),
            user_level: Some(player.user_info.level),
            portrait: Some(player.player_info.portrait),
            bg: Some(player.player_info.bg),
            is_friend: Some(is_friend),
            hero_id: Some(hero.record.hero_id),
            level: Some(hero.record.level),
            rank: Some(hero.record.rank),
            skin: Some(hero.record.skin),
            passive_skill_level: hero.passive_skill_levels,
            ex_skill_level: Some(hero.record.ex_skill_level),
            talent: Some(hero.record.talent),
            talent_cube_infos,
            balance_level: Some(hero.record.level),
            is_open_talent: Some(hero.record.talent > 0),
            style: Some(style),
            destiny_rank: Some(hero.record.destiny_rank),
            destiny_level: Some(hero.record.destiny_level),
            destiny_stone: Some(hero.record.destiny_stone),
            extra_str: Some(hero.record.extra_str),
            role_badge_ids,
        },
    )))
}
