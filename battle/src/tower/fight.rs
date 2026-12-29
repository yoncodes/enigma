use std::collections::HashSet;

use crate::{
    catalog::BattleCatalog,
    dungeon::BuiltFight,
    engine::{entity::attr::AttrId, manager::eureka::PowerType},
};
use sonettobuf::{
    AssistBossInfo, AssistBossSkillInfo, EnhanceInfoBox, EquipRecord, FightEntityInfo,
    HeroAttribute, HeroExAttribute, PowerInfo,
};

use super::{ExtraRules, TowerRuleError};

pub fn system_plan_talents(
    tables: &config::GameDB,
    boss_id: i32,
    boss_level: i32,
    configured_ids: &str,
) -> Vec<i32> {
    let budget: i32 = tables
        .tower_assist_develop
        .iter()
        .filter(|row| row.boss_id == boss_id && row.level <= boss_level)
        .map(|row| row.talent_point)
        .sum();
    let mut spent = 0;
    configured_ids
        .split('#')
        .filter_map(|value| value.parse().ok())
        .map_while(|id| {
            let talent = tables
                .tower_assist_talent
                .iter()
                .find(|row| row.boss_id == boss_id && row.node_id == id)?;
            spent += talent.consume;
            (spent <= budget).then_some(id)
        })
        .collect()
}

pub(crate) fn system_plan_rules(
    tables: &config::GameDB,
    fight: &sonettobuf::Fight,
    plan_id: i32,
) -> Result<ExtraRules, TowerRuleError> {
    let Some(assist_boss) = fight
        .attacker
        .as_ref()
        .and_then(|team| team.assist_boss.as_ref())
    else {
        return Ok(ExtraRules::default());
    };
    let boss_id = assist_boss.model_id.unwrap_or_default();
    let boss_level = assist_boss.level.unwrap_or_default();
    let Some(plan) = tables
        .tower_talent_plan
        .iter()
        .find(|plan| plan.boss_id == boss_id && plan.plan_id == plan_id)
    else {
        return Ok(ExtraRules::default());
    };
    let talent_ids = system_plan_talents(tables, boss_id, boss_level, &plan.talent_ids);
    let active_talents = talent_ids.into_iter().collect::<HashSet<_>>();
    extra_rules(tables, boss_id, boss_level, &active_talents)
}

pub fn apply_assist_boss(
    tables: &'static config::GameDB,
    player_id: i64,
    boss_id: i32,
    boss_level: i32,
    talent_ids: &[i32],
    built: &mut BuiltFight,
) -> anyhow::Result<()> {
    let boss = tables
        .tower_assist_boss
        .iter()
        .find(|row| row.boss_id == boss_id)
        .ok_or_else(|| anyhow::anyhow!("unknown assist boss {boss_id}"))?;
    let active_talents = talent_ids.iter().copied().collect::<HashSet<_>>();
    let talents = tables
        .tower_assist_talent
        .iter()
        .filter(|row| row.boss_id == boss_id && active_talents.contains(&row.node_id))
        .collect::<Vec<_>>();
    built.tower_rules = extra_rules(tables, boss_id, boss_level, &active_talents)?;
    built
        .tower_rules
        .apply_defenders(BattleCatalog::new(tables), &mut built.fight)?;
    let attacker = built
        .fight
        .attacker
        .as_mut()
        .ok_or_else(|| anyhow::anyhow!("fight has no attacker team"))?;
    let hero_count = attacker.entitys.len();
    if hero_count == 0 {
        anyhow::bail!("tower fight has no attacker entities");
    }
    let team_level = attacker
        .entitys
        .iter()
        .filter_map(|entity| entity.level)
        .sum::<i32>()
        / hero_count as i32;
    let base = tables
        .tower_assist_attribute
        .iter()
        .find(|row| row.boss_id == boss_id && row.team_level == team_level)
        .ok_or_else(|| {
            anyhow::anyhow!(
                "missing assist boss attributes for boss {boss_id} and team level {team_level}"
            )
        })?;
    let attack_rate: i32 = tables
        .tower_assist_develop
        .iter()
        .filter(|row| row.boss_id == boss_id && row.level <= boss_level)
        .flat_map(|row| pairs(&row.attribute))
        .filter(|(id, _)| AttrId::from_raw(*id) == Some(AttrId::Attack))
        .map(|(_, value)| value)
        .sum();
    let attr = HeroAttribute {
        hp: Some(base.hp),
        attack: Some(base.attack * (1000 + attack_rate) / 1000),
        defense: Some(0),
        mdefense: Some(0),
        technic: Some(0),
        multi_hp_idx: Some(0),
        multi_hp_num: Some(0),
    };
    for hero in attacker.entitys.iter_mut().chain(&mut attacker.sub_entitys) {
        let career = hero.career.unwrap_or_default();
        hero.passive_skill.extend(
            talents
                .iter()
                .filter_map(|talent| career_passive(&talent.hero_passive_skills, career)),
        );
    }

    let mut passives = ids(&boss.passive_skills);
    for row in tables
        .tower_assist_develop
        .iter()
        .filter(|row| row.boss_id == boss_id && row.level <= boss_level)
    {
        passives.extend(ids(&row.passive_skills));
    }
    passives.extend(
        talents
            .iter()
            .flat_map(|talent| ids(&talent.boss_passive_skills)),
    );
    passives.extend(ids(&boss.teach_skills));

    let aid_offset = attacker
        .entitys
        .iter()
        .chain(&attacker.sub_entitys)
        .filter_map(|entity| entity.uid)
        .filter(|uid| *uid < 0)
        .filter_map(|uid| usize::try_from(uid.unsigned_abs()).ok())
        .max()
        .unwrap_or_default();
    let assist_boss_uid = -i64::try_from(aid_offset + 1)?;

    attacker.assist_boss = Some(FightEntityInfo {
        uid: Some(assist_boss_uid),
        model_id: Some(boss_id),
        skin: Some(boss.skin_id),
        position: Some(0),
        entity_type: Some(5),
        user_id: Some(player_id),
        ex_point: Some(0),
        level: Some(boss_level),
        current_hp: Some(base.hp),
        attr: Some(attr),
        passive_skill: passives,
        ex_skill: Some(0),
        shield_value: Some(0),
        expoint_max_add: Some(0),
        buff_harm_statistic: Some(0),
        equip_uid: Some(0),
        trial_equip: Some(EquipRecord::default()),
        ex_skill_level: Some(0),
        power_infos: vec![PowerInfo {
            power_id: Some(PowerType::AssistBoss.id()),
            num: Some(boss.res_init_val),
            max: Some(boss.res_max_val),
        }],
        base_attr: Some(attr),
        ex_skill_point_change: Some(0),
        team_type: Some(1),
        enhance_info_box: Some(EnhanceInfoBox {
            uid: Some(assist_boss_uid),
            ..Default::default()
        }),
        trial_id: Some(0),
        career: Some(boss.career),
        status: Some(0),
        guard: Some(-1),
        sub_cd: Some(0),
        ex_point_type: Some(0),
        destiny_stone: Some(0),
        destiny_rank: Some(0),
        custom_unit_id: Some(0),
        ..Default::default()
    });
    attacker.assist_boss_info = Some(AssistBossInfo {
        skills: active_skills(&boss.active_skills),
        curr_cd: Some(0),
        cd_cfg: Some(boss.cold_time),
        form_id: Some(0),
        round_use_limit: Some(1),
        exceed_use_free: Some(0),
        params: None,
        r#type: Some(0),
    });
    built.ex_attributes.push((
        assist_boss_uid,
        HeroExAttribute {
            cri: Some(base.cri),
            cri_dmg: Some(base.cri_dmg),
            ..Default::default()
        },
    ));
    Ok(())
}

fn ids(value: &str) -> Vec<i32> {
    value
        .split(['#', '|'])
        .filter_map(|value| value.parse().ok())
        .collect()
}

fn pairs(value: &str) -> impl Iterator<Item = (i32, i32)> + '_ {
    value.split('|').filter_map(|pair| {
        let (id, value) = pair.split_once('#')?;
        Some((id.parse().ok()?, value.parse().ok()?))
    })
}

fn extra_rules(
    tables: &config::GameDB,
    boss_id: i32,
    boss_level: i32,
    active_talents: &HashSet<i32>,
) -> Result<ExtraRules, TowerRuleError> {
    ExtraRules::parse(
        tables
            .tower_assist_develop
            .iter()
            .filter(|row| row.boss_id == boss_id && row.level <= boss_level)
            .map(|row| row.extra_rule.as_str())
            .chain(
                tables
                    .tower_assist_talent
                    .iter()
                    .filter(|row| row.boss_id == boss_id && active_talents.contains(&row.node_id))
                    .map(|row| row.extra_rule.as_str()),
            ),
    )
}

fn career_passive(value: &str, career: i32) -> Option<i32> {
    value.split('|').find_map(|entry| {
        let (target_career, skill_id) = entry.split_once(':')?;
        (target_career.parse::<i32>().ok()? == career)
            .then(|| skill_id.parse().ok())
            .flatten()
    })
}

fn active_skills(value: &str) -> Vec<AssistBossSkillInfo> {
    value
        .split('|')
        .filter_map(|entry| {
            let values = entry
                .split('#')
                .map(str::parse::<i32>)
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
            Some(AssistBossSkillInfo {
                skill_id: values.first().copied(),
                need_power: values.get(1).copied(),
                power_low: values.get(2).copied(),
                power_high: values.get(3).copied(),
            })
        })
        .collect()
}
