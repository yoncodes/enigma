use super::attacker::{Attacker, BattleRoster};
use crate::engine::fight::{defender::Defender, versions};
use anyhow::Result;
use sonettobuf::{Fight, FightGroup, fight::FightActType};

pub struct BuiltFight {
    pub fight: Fight,
    pub player_level: i32,
    pub ex_attributes: Vec<(i64, sonettobuf::HeroExAttribute)>,
    pub sp_attributes: Vec<(i64, sonettobuf::HeroSpAttribute)>,
    pub(crate) tower_rules: crate::tower::ExtraRules,
}

#[derive(Clone, Copy, Default)]
pub struct FightOptions {
    pub is_balance: bool,
    pub use_record: bool,
}

pub fn build_fight(
    catalog: crate::catalog::BattleCatalog,
    roster: &BattleRoster,
    episode_id: i32,
    battle_id: i32,
    fight_group: &FightGroup,
    options: FightOptions,
    params: Option<&str>,
) -> Result<BuiltFight> {
    let mut attacker = Attacker::get(
        catalog,
        roster,
        episode_id,
        battle_id,
        options.is_balance,
        fight_group,
        params,
    )?;
    let defender_uid_offset = attacker.reserved_uid_offset;
    let mut defender = Defender::configured(catalog, battle_id, defender_uid_offset)?;
    attacker.team.sp_entitys = defender.attacker_sp_entitys;
    attacker.team.sp_fight_entities = defender.attacker_sp_fight_entities;
    apply_battle_rules(
        catalog,
        episode_id,
        battle_id,
        &mut attacker.team,
        &mut defender.team,
    )?;

    Ok(BuiltFight {
        player_level: roster.player_level,
        fight: Fight {
            attacker: Some(attacker.team),
            defender: Some(defender.team),
            cur_round: Some(1),
            max_round: Some(defender.max_round),
            is_finish: Some(false),
            cur_wave: Some(1),
            battle_id: Some(battle_id),
            version: Some(versions::current(catalog)?.as_i32()),
            is_record: Some(options.use_record),
            episode_id: Some(episode_id),
            fight_act_type: Some(FightActType::Normal.into()),
            last_change_hero_uid: Some(0),
            progress: Some(0),
            progress_max: Some(0),
            fight_task_box: Some(crate::engine::manager::fight_task::configured_box(
                catalog, episode_id,
            )?),
            ..Default::default()
        },
        ex_attributes: attacker.ex_attributes,
        sp_attributes: attacker.sp_attributes,
        tower_rules: crate::tower::ExtraRules::default(),
    })
}

fn apply_battle_rules(
    catalog: crate::catalog::BattleCatalog,
    episode_id: i32,
    battle_id: i32,
    attacker: &mut sonettobuf::FightTeam,
    defender: &mut sonettobuf::FightTeam,
) -> Result<()> {
    let fight = sonettobuf::Fight {
        episode_id: Some(episode_id),
        battle_id: Some(battle_id),
        ..Default::default()
    };

    let rules = catalog.battle_rules(&fight);
    apply_rule_passives(&rules, attacker, defender);
    Ok(())
}

fn apply_rule_passives(
    rules: &[crate::engine::fight::rules::ConfiguredBattleRule],
    attacker: &mut sonettobuf::FightTeam,
    defender: &mut sonettobuf::FightTeam,
) {
    use crate::engine::fight::rules::{Side, roster_passives};

    for entity in attacker
        .entitys
        .iter_mut()
        .chain(&mut attacker.sub_entitys)
        .chain(&mut attacker.sp_entitys)
        .chain(&mut attacker.sp_fight_entities)
    {
        entity
            .passive_skill
            .extend(roster_passives(rules, Side::Attacker));
    }
    for entity in defender
        .entitys
        .iter_mut()
        .chain(&mut defender.sub_entitys)
        .chain(&mut defender.sp_fight_entities)
    {
        entity
            .passive_skill
            .splice(0..0, roster_passives(rules, Side::Defender));
    }
    for entity in &mut defender.sp_entitys {
        entity
            .passive_skill
            .extend(roster_passives(rules, Side::Defender));
    }
}

pub fn apply_weekwalk_v2(
    catalog: crate::catalog::BattleCatalog,
    built: &mut BuiltFight,
    layer_id: i32,
    fight_type: i32,
    default_rules: &[String],
    choose_skill_rules: &[String],
) -> Result<()> {
    let mut cups = catalog
        .game_data()
        .weekwalk_ver2_cup
        .iter()
        .filter(|cup| cup.layer_id == layer_id && cup.fight_type == fight_type)
        .collect::<Vec<_>>();
    cups.sort_by_key(|cup| (cup.cup_no, cup.id));
    let cup_ids = cups.iter().map(|cup| cup.id).collect::<Vec<_>>();
    let mut task_ids = Vec::new();
    for cup in &cups {
        for part in cup.cup_task.split('|') {
            if let Some((_, raw_task_id)) = part.split_once('#')
                && let Ok(task_id) = raw_task_id.parse::<i32>()
                && !task_ids.contains(&task_id)
            {
                task_ids.push(task_id);
            }
        }
    }
    if !task_ids.is_empty() {
        built.fight.fight_task_box = Some(
            crate::engine::manager::fight_task::configured_box_for_ids(catalog, &task_ids)?,
        );
    }

    let custom_payload = serde_json::json!({
        "cupIds": cup_ids,
        "ruleMap": {
            "chooseSkill": choose_skill_rules,
            "defaultRule": default_rules,
        }
    })
    .to_string();
    built.fight.custom_data.push(sonettobuf::CustomData {
        r#type: Some(sonettobuf::custom_data::CustomDataType::WeekwalkVer2 as i32),
        data: Some(custom_payload),
    });

    let extra_rules = catalog.parse_rule_entries(
        default_rules
            .iter()
            .chain(choose_skill_rules.iter())
            .map(String::as_str),
    );
    if !extra_rules.is_empty()
        && let (Some(attacker), Some(defender)) =
            (built.fight.attacker.as_mut(), built.fight.defender.as_mut())
    {
        apply_rule_passives(&extra_rules, attacker, defender);
    }
    Ok(())
}

pub fn apply_act229(
    catalog: crate::catalog::BattleCatalog,
    built: &mut BuiltFight,
    select_skill_ids: &[i32],
) -> Result<()> {
    let custom_payload = serde_json::json!({
        "selectSkillIds": select_skill_ids,
        "ruleMap": {}
    })
    .to_string();
    built.fight.custom_data.push(sonettobuf::CustomData {
        r#type: Some(sonettobuf::custom_data::CustomDataType::Act229 as i32),
        data: Some(custom_payload),
    });

    let extra_rules =
        crate::catalog::act229_custom_rules(catalog.game_data(), &built.fight.custom_data);
    if !extra_rules.is_empty()
        && let (Some(attacker), Some(defender)) =
            (built.fight.attacker.as_mut(), built.fight.defender.as_mut())
    {
        apply_rule_passives(&extra_rules, attacker, defender);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::apply_battle_rules;

    #[test]
    fn tower_battle_rules_keep_their_configured_side_and_order() {
        crate::test_support::init_config();
        let entity = || sonettobuf::FightEntityInfo {
            passive_skill: vec![99],
            ..Default::default()
        };
        let mut attacker = sonettobuf::FightTeam {
            entitys: vec![entity()],
            ..Default::default()
        };
        let mut defender = sonettobuf::FightTeam {
            entitys: vec![entity()],
            sp_entitys: vec![entity()],
            ..Default::default()
        };

        apply_battle_rules(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            90002501,
            9000303,
            &mut attacker,
            &mut defender,
        )
        .unwrap();

        assert_eq!(
            attacker.entitys[0].passive_skill,
            vec![99, 22_301_961, 90_120_002]
        );
        assert_eq!(
            defender.entitys[0].passive_skill,
            vec![370_003_003, 22_301_962, 370_003_013, 99]
        );
        assert_eq!(
            defender.sp_entitys[0].passive_skill,
            [99, 370_003_003, 22_301_962, 370_003_013]
        );
    }
}
