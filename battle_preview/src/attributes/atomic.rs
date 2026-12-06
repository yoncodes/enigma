use std::path::{Path, PathBuf};

use battle::tooling::replay::{OwnedBattleSkill, atomic_passive_skills};
use sonettobuf::{AtomicGetInfoReply, Fight, custom_data::CustomDataType};

use super::metadata::{
    account_session_files, capture_command, capture_timeline_through, read_capture_value,
};

pub fn atomic_side_skills(
    game: &config::GameDB,
    fight: &Fight,
    start: &Path,
) -> anyhow::Result<Vec<OwnedBattleSkill>> {
    if !fight
        .custom_data
        .iter()
        .any(|data| data.r#type == Some(CustomDataType::Atomic as i32))
    {
        return Ok(Vec::new());
    }

    let sidecar = start.with_file_name("AtomicGetInfoReply.json");
    let snapshots: Vec<PathBuf> = if sidecar.is_file() {
        vec![sidecar]
    } else {
        match capture_timeline_through(start)? {
            Some(files) => talent_snapshot(files).into_iter().collect(),
            // Snapshots list nodes in a server order, not unlock order, so a battle outside
            // the timeline takes its account's earliest snapshot holding every selected node.
            None => account_session_files(start)?
                .unwrap_or_default()
                .into_iter()
                .filter(|file| capture_command(file).as_deref() == Some("AtomicGetInfoReply"))
                .collect(),
        }
    };
    let mut skills = atomic_passive_skills(game, fight, &[]);
    for snapshot in snapshots {
        if skills.is_ok() {
            break;
        }
        skills = atomic_passive_skills(game, fight, &unlock_order(&snapshot)?);
    }
    skills.map_err(|error| anyhow::anyhow!("{}: {error}", start.display()))
}

fn unlock_order(snapshot: &Path) -> anyhow::Result<Vec<i32>> {
    let info: AtomicGetInfoReply = serde_json::from_value(read_capture_value(snapshot)?)?;
    Ok(info
        .info
        .and_then(|info| info.talent_info)
        .map(|talents| talents.unlock_node_ids)
        .unwrap_or_default())
}

fn talent_snapshot(files: Vec<PathBuf>) -> Option<PathBuf> {
    for file in files.into_iter().rev() {
        match capture_command(&file).as_deref() {
            Some("AtomicGetInfoReply") => return Some(file),
            Some("LoginRequest" | "LoginReply") => break,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests;
