use std::collections::HashMap;

use sonettobuf::{Fight, custom_data::CustomDataType};

use crate::engine::fight::rules::{ATTACKER_SIDE_UID, OwnedBattleSkill};

#[derive(serde::Deserialize)]
struct AtomicTalents {
    #[serde(rename = "skillId2NodeIds", default)]
    nodes_by_skill: HashMap<i32, Vec<i32>>,
}

pub fn atomic_passive_skills(
    game: &config::GameDB,
    fight: &Fight,
    unlock_order: &[i32],
) -> Result<Vec<OwnedBattleSkill>, String> {
    let Some(data) = fight
        .custom_data
        .iter()
        .find(|data| data.r#type == Some(CustomDataType::Atomic as i32))
        .and_then(|data| data.data.as_deref())
    else {
        return Ok(Vec::new());
    };
    let talents: AtomicTalents = serde_json::from_str(data)
        .map_err(|error| format!("invalid Atomic talent selection: {error}"))?;
    let mut selected = HashMap::new();
    for node_id in talents.nodes_by_skill.into_values().flatten() {
        if let Some(skill_id) = passive_skill(game, node_id)? {
            selected.insert(node_id, skill_id);
        }
    }
    let skills: Vec<_> = if selected.len() <= 1 {
        selected.into_values().collect()
    } else {
        let ordered = unlock_order
            .iter()
            .filter_map(|node_id| selected.remove(node_id))
            .collect();
        if !selected.is_empty() {
            return Err("Atomic talent order is missing selected passive nodes".to_owned());
        }
        ordered
    };
    Ok(skills
        .into_iter()
        .map(|skill_id| OwnedBattleSkill {
            owner_uid: ATTACKER_SIDE_UID,
            skill_id,
        })
        .collect())
}

fn passive_skill(game: &config::GameDB, node_id: i32) -> Result<Option<i32>, String> {
    let node = game
        .atomic_talent
        .get(node_id)
        .ok_or_else(|| format!("missing Atomic talent node {node_id}"))?;
    let Some(passive) = node.effect.strip_prefix("2#") else {
        return Ok(None);
    };
    passive
        .parse::<i32>()
        .ok()
        .filter(|skill_id| game.skill.get(*skill_id).is_some())
        .map(Some)
        .ok_or_else(|| {
            format!("invalid Atomic passive talent effect for node {node_id}: {passive}")
        })
}
