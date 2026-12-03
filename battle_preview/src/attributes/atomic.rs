use std::path::{Path, PathBuf};

use battle::tooling::replay::{OwnedBattleSkill, atomic_passive_skills};
use sonettobuf::{AtomicGetInfoReply, Fight, custom_data::CustomDataType};

use super::metadata::{capture_command, capture_timeline_through, read_capture_value};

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
    let snapshot = if sidecar.is_file() {
        Some(sidecar)
    } else {
        capture_timeline_through(start)?.and_then(talent_snapshot)
    };
    let mut unlock_order = Vec::new();
    if let Some(snapshot) = snapshot {
        let info: AtomicGetInfoReply = serde_json::from_value(read_capture_value(&snapshot)?)?;
        if let Some(talents) = info.info.and_then(|info| info.talent_info) {
            unlock_order = talents.unlock_node_ids;
        }
    }
    atomic_passive_skills(game, fight, &unlock_order)
        .map_err(|error| anyhow::anyhow!("{}: {error}", start.display()))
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
