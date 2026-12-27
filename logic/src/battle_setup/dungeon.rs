use anyhow::{Result, ensure};
use battle::dungeon::{
    BattleFighter, BattleRoster, BattleRosterPlan, BuiltFight, EquipmentBuildInput, FightOptions,
    HeroBuildInput,
};
use database::models::game::{
    equipment::{Equipment, EquipmentModel, UserEquipmentModel},
    heros::{HeroData, HeroModel, UserHeroModel, get_hero_by_uid},
};
use sonettobuf::FightGroup;
use sqlx::SqlitePool;

pub async fn build_fight(
    db: &SqlitePool,
    player_id: i64,
    episode_id: i32,
    battle_id: i32,
    fight_group: &FightGroup,
    options: FightOptions,
    params: Option<&str>,
) -> Result<BuiltFight> {
    let catalog = battle::catalog::BattleCatalog::new(config::configs::get());
    let plan = BattleRosterPlan::configured(
        catalog,
        episode_id,
        battle_id,
        options.is_balance,
        fight_group,
        params,
    )?;
    let roster = load_roster(db, player_id, &plan, fight_group).await?;
    battle::dungeon::build_fight(
        catalog,
        &roster,
        episode_id,
        battle_id,
        fight_group,
        options,
        params,
    )
}

async fn load_roster(
    db: &SqlitePool,
    player_id: i64,
    plan: &BattleRosterPlan,
    fight_group: &FightGroup,
) -> Result<BattleRoster> {
    let (_, player_level, _) =
        database::db::game::player_infos::get_user_basic_info(db, player_id).await?;
    let assist_hero_uid = fight_group.assist_hero_uid.filter(|uid| *uid > 0);
    let assist_user_id = fight_group.assist_user_id.filter(|uid| *uid > 0);
    let heroes = UserHeroModel::new(player_id, db.clone());
    let mut fighters = Vec::new();
    for uid in plan.hero_uids().iter().copied() {
        let hero = if assist_hero_uid == Some(uid)
            && let Some(owner_id) = assist_user_id
            && owner_id != player_id
        {
            UserHeroModel::new(owner_id, db.clone())
                .get_uid(uid)
                .await?
        } else {
            heroes.get_uid(uid).await?
        };
        let equips = load_equips(db, player_id, &hero, fight_group).await?;
        fighters.push(BattleFighter {
            hero: hero_build_input(&hero),
            equips: equips.iter().map(equipment_build_input).collect(),
        });
    }

    Ok(BattleRoster {
        user_id: player_id,
        player_level,
        fighters,
        compose_support: load_compose_support(db, &heroes, plan).await?,
    })
}

async fn load_equips(
    db: &SqlitePool,
    player_id: i64,
    hero: &HeroData,
    fight_group: &FightGroup,
) -> Result<Vec<Equipment>> {
    let requested = fight_group
        .equips
        .iter()
        .find(|equip| equip.hero_uid == Some(hero.record.uid))
        .map(|equip| equip.equip_uid.as_slice())
        .unwrap_or_default();
    let mut requested = requested.iter().copied().filter(|uid| *uid != 0);
    let requested_uid = requested.next();
    let selected_uid = requested_uid.unwrap_or(hero.record.default_equip_uid);
    ensure!(
        requested.all(|uid| uid == selected_uid),
        "multiple primary psychubes selected for hero {}",
        hero.record.uid
    );

    let owner_model = UserEquipmentModel::new(hero.record.user_id, db.clone());
    let mut equips = Vec::new();
    let equip_owner_model = if selected_uid != 0 {
        if requested_uid.is_some() && hero.record.user_id != player_id {
            let caller_model = UserEquipmentModel::new(player_id, db.clone());
            match caller_model.get_equip(selected_uid).await {
                Ok(equip) => {
                    equips.push(equip);
                    caller_model
                }
                Err(_) => {
                    equips.push(owner_model.get_equip(selected_uid).await?);
                    owner_model
                }
            }
        } else {
            equips.push(owner_model.get_equip(selected_uid).await?);
            owner_model
        }
    } else {
        owner_model
    };
    let companions = equips
        .iter()
        .filter_map(|equip| {
            config::configs::get().linked_psychube_id(hero.record.hero_id, equip.equip_id)
        })
        .collect::<Vec<_>>();
    if !companions.is_empty() {
        let owned = EquipmentModel::get_all(&equip_owner_model).await?;
        for equip_id in companions {
            if !equips.iter().any(|equip| equip.equip_id == equip_id)
                && let Some(equip) = owned.iter().find(|equip| equip.equip_id == equip_id)
            {
                equips.push(equip.clone());
            }
        }
    }
    Ok(equips)
}

async fn load_compose_support(
    db: &SqlitePool,
    heroes: &UserHeroModel,
    plan: &BattleRosterPlan,
) -> Result<Option<HeroBuildInput>> {
    let Some(selection) = plan.compose_support() else {
        return Ok(None);
    };
    let hero = if let Some(uid) = selection.hero_uid {
        get_hero_by_uid(db, uid).await?
    } else {
        heroes.get_hero(selection.hero_id).await?
    };
    Ok(Some(hero_build_input(&hero)))
}

fn hero_build_input(hero: &HeroData) -> HeroBuildInput {
    let record = &hero.record;
    let template = hero
        .talent_templates
        .iter()
        .find(|(template, _)| template.template_id == record.use_talent_template_id)
        .or_else(|| hero.talent_templates.first());
    let cubes = template
        .filter(|(_, cubes)| !cubes.is_empty())
        .map(|(_, cubes)| cubes.as_slice())
        .unwrap_or(&hero.talent_cubes);
    HeroBuildInput {
        uid: record.uid,
        user_id: record.user_id,
        hero_id: record.hero_id,
        skin: record.skin,
        level: record.level,
        rank: record.rank,
        ex_skill_level: record.ex_skill_level,
        talent: record.talent,
        talent_style: template
            .map(|(template, _)| template.style)
            .unwrap_or_default(),
        talent_placements: cubes.iter().map(|cube| cube.cube_id).collect(),
        destiny_rank: record.destiny_rank,
        destiny_stone: record.destiny_stone,
        extra_str: record.extra_str.clone(),
    }
}

fn equipment_build_input(equip: &Equipment) -> EquipmentBuildInput {
    EquipmentBuildInput {
        uid: equip.uid,
        equip_id: equip.equip_id,
        level: equip.level,
        break_level: equip.break_lv,
        refine_level: equip.refine_lv,
    }
}

#[cfg(test)]
mod tests;
