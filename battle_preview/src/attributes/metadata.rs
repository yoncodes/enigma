use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use sonettobuf::{
    AssistHeroInfo, Equip, EquipDeletePush, EquipUpdatePush, GetEquipInfoReply, HeroInfo,
    HeroInfoListReply, HeroUpdatePush, RefreshAssistReply,
};

use super::{BuildMetadata, request::SelectedAssist};
use crate::{capture_timeline_packet, normalize_live_json};

pub(super) fn resolve_build_metadata(
    path: &Path,
    selected_assist: Option<SelectedAssist>,
) -> anyhow::Result<(BuildMetadata, &'static str)> {
    if let Some(captured) = capture_build_metadata(path, selected_assist)? {
        return Ok((captured, "timeline"));
    }
    let mut roster_files = Vec::new();
    let mut update_files = Vec::new();
    if let Some(parent) = path.parent() {
        for path in fs::read_dir(parent)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
        {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if name.starts_with("HeroInfoListReply") && name.ends_with(".json") {
                roster_files.push(path);
            } else if name.starts_with("HeroUpdatePush") && name.ends_with(".json") {
                update_files.push(path);
            }
        }
    }
    if !roster_files.is_empty() || !update_files.is_empty() {
        roster_files.sort();
        update_files.sort();
        let mut heroes = HashMap::new();
        for file in roster_files {
            apply_hero_roster(&file, &mut heroes)?;
        }
        for file in update_files {
            apply_hero_update(&file, &mut heroes)?;
        }
        return Ok((
            BuildMetadata {
                heroes,
                ..Default::default()
            },
            "local",
        ));
    }
    if let Some(files) = account_session_files(path)?
        && let Some(metadata) = replay_build_metadata(files, selected_assist)?
    {
        return Ok((metadata, "session"));
    }
    Ok((BuildMetadata::default(), "none"))
}

fn capture_build_metadata(
    path: &Path,
    selected_assist: Option<SelectedAssist>,
) -> anyhow::Result<Option<BuildMetadata>> {
    let Some(files) = capture_timeline_through(path)? else {
        return Ok(None);
    };
    replay_build_metadata(files, selected_assist)?
        .map(Some)
        .ok_or_else(|| anyhow::anyhow!("capture timeline has no hero roster before battle"))
}

/// Replays owned and assist build metadata in timeline order; `None` without a roster.
fn replay_build_metadata(
    files: Vec<PathBuf>,
    selected_assist: Option<SelectedAssist>,
) -> anyhow::Result<Option<BuildMetadata>> {
    let mut heroes = HashMap::new();
    let mut assists = BuildMetadata::default();
    let mut saw_roster = false;
    for file in files {
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.ends_with("_HeroInfoListReply.json") {
            saw_roster = true;
            heroes.clear();
            apply_hero_roster(&file, &mut heroes)?;
        } else if name.ends_with("_HeroUpdatePush.json") {
            apply_hero_update(&file, &mut heroes)?;
        } else if name.ends_with("_RefreshAssistReply.json") {
            assists = assist_build_metadata(&file, selected_assist)?;
        }
    }
    if !saw_roster {
        return Ok(None);
    }
    if let Some(selected) = selected_assist {
        let hero = assists.heroes.remove(&selected.hero_uid).ok_or_else(|| {
            anyhow::anyhow!(
                "selected assist {} is missing from the captured assist roster",
                selected.hero_uid
            )
        })?;
        if hero.user_id != selected.user_id {
            anyhow::bail!(
                "selected assist {} user mismatch: request={} metadata={}",
                selected.hero_uid,
                selected.user_id,
                hero.user_id,
            );
        }
        if heroes.contains_key(&selected.hero_uid) {
            anyhow::bail!(
                "selected assist {} conflicts with owned roster",
                selected.hero_uid
            );
        }
        let style = assists
            .talent_styles
            .remove(&selected.hero_uid)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "selected assist {} is missing talent style",
                    selected.hero_uid
                )
            })?;
        heroes.insert(selected.hero_uid, hero);
        assists.talent_styles.insert(selected.hero_uid, style);
    }
    Ok(Some(BuildMetadata {
        heroes,
        talent_styles: assists.talent_styles,
    }))
}

pub(super) fn captured_equipment_metadata(path: &Path) -> anyhow::Result<HashMap<i64, Equip>> {
    let Some(files) = capture_timeline_through(path)? else {
        return Ok(HashMap::new());
    };
    let mut equips = HashMap::new();
    let mut saw_inventory = false;
    for file in files {
        let Some(name) = file.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if name.ends_with("_GetEquipInfoReply.json") {
            let reply: GetEquipInfoReply = serde_json::from_value(read_capture_value(&file)?)?;
            equips.clear();
            saw_inventory = true;
            insert_captured_equipment(&mut equips, reply.equips)?;
        } else if saw_inventory && name.ends_with("_EquipUpdatePush.json") {
            let update: EquipUpdatePush = serde_json::from_value(read_capture_value(&file)?)?;
            insert_captured_equipment(&mut equips, update.equips)?;
        } else if saw_inventory && name.ends_with("_EquipDeletePush.json") {
            let deleted: EquipDeletePush = serde_json::from_value(read_capture_value(&file)?)?;
            for uid in deleted.uids {
                if uid <= 0 {
                    anyhow::bail!("capture equipment delete has invalid uid {uid}");
                }
                equips.remove(&uid);
            }
        }
    }
    Ok(equips)
}

pub(super) fn read_capture_value(path: &Path) -> anyhow::Result<serde_json::Value> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut value);
    Ok(value)
}

fn insert_captured_equipment(
    inventory: &mut HashMap<i64, Equip>,
    equips: Vec<Equip>,
) -> anyhow::Result<()> {
    for equip in equips {
        let uid = equip
            .uid
            .filter(|uid| *uid > 0)
            .ok_or_else(|| anyhow::anyhow!("capture equipment is missing a valid uid"))?;
        inventory.insert(uid, equip);
    }
    Ok(())
}

pub(super) fn start_request_in_timeline(path: &Path) -> anyhow::Result<Option<PathBuf>> {
    let Some(files) = capture_timeline_through(path)? else {
        return Ok(None);
    };
    let reply = read_capture_value(path)?;
    let fight = reply
        .get("startDungeonReply")
        .unwrap_or(&reply)
        .get("fight")
        .unwrap_or(&serde_json::Value::Null);
    let episode = start_episode(fight, path)?;
    let mut matching = None;
    let mut saw_request = false;
    for file in files.into_iter().rev().skip(1) {
        match capture_command(&file).as_deref() {
            Some("StartDungeonRequest") => {
                saw_request = true;
                if start_episode(&read_capture_value(&file)?, &file)? == episode
                    && matching.replace(file).is_some()
                {
                    anyhow::bail!(
                        "ambiguous start requests for episode {episode}: {}",
                        path.display()
                    );
                }
            }
            Some(command) if closes_opening(command) => break,
            _ => {}
        }
    }
    if saw_request && matching.is_none() {
        anyhow::bail!("no start request for episode {episode}: {}", path.display());
    }
    Ok(matching)
}

fn start_episode(value: &serde_json::Value, path: &Path) -> anyhow::Result<i64> {
    value
        .get("episodeId")
        .and_then(serde_json::Value::as_i64)
        .filter(|id| *id > 0)
        .ok_or_else(|| anyhow::anyhow!("missing start episode: {}", path.display()))
}

pub fn opening_card_push_path(path: &Path) -> anyhow::Result<Option<PathBuf>> {
    if !is_battle_start_packet(path) {
        let push = path.with_file_name("CardInfoPush_1.json");
        return Ok(push.is_file().then_some(push));
    }
    let Some(files) = session_files(path)? else {
        return Ok(None);
    };
    let Some(index) = timeline_position(&files, path) else {
        return Ok(None);
    };
    Ok(files
        .into_iter()
        .skip(index + 1)
        .find_map(|file| match capture_command(&file).as_deref()? {
            "CardInfoPush" => Some(Some(file)),
            command if closes_opening(command) => Some(None),
            _ => None,
        })
        .flatten())
}

fn closes_opening(command: &str) -> bool {
    matches!(
        command,
        "StartDungeonRequest"
            | "StartTowerBattleRequest"
            | "StartAct229BattleRequest"
            | "StartDungeonReply"
            | "StartTowerBattleReply"
            | "StartAct229BattleReply"
            | "BeginRoundRequest"
            | "BeginRoundReply"
            | "UseClothSkillRequest"
            | "UseClothSkillReply"
            | "AutoRoundRequest"
            | "AutoRoundReply"
            | "EnterQTERoundRequest"
            | "EnterQTERoundReply"
            | "UseQTESkillRequest"
            | "UseQTESkillReply"
            | "EndFightRequest"
            | "EndFightReply"
            | "EndFightPush"
            | "ReconnectFightRequest"
            | "ReconnectFightReply"
            | "EndDungeonRequest"
            | "EndDungeonReply"
            | "EndDungeonPush"
    )
}

fn session_files(path: &Path) -> anyhow::Result<Option<Vec<PathBuf>>> {
    // Mode-folder exports sit beside the decoded timeline, and a raw `common` of .bin
    // packets is checked before it.
    let Some(common) = capture_timeline_packet(path)
        .and_then(|_| path.parent())
        .map(Path::to_path_buf)
        .or_else(|| {
            path.ancestors()
                .flat_map(|ancestor| [ancestor.join("common"), ancestor.join("decoded/common")])
                .find(|candidate| has_json_packets(candidate))
        })
    else {
        return Ok(None);
    };
    let mut files = fs::read_dir(common)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .collect::<Vec<_>>();
    files.sort();
    Ok(Some(files))
}

// A session can hold several accounts' logins; a battle outside the timeline belongs to
// the latest login of its own account.
pub(super) fn account_session_files(path: &Path) -> anyhow::Result<Option<Vec<PathBuf>>> {
    let Some(files) = session_files(path)? else {
        return Ok(None);
    };
    let mut logins = vec![Vec::new()];
    let mut requested = false;
    for file in files {
        let starts = match capture_command(&file).as_deref() {
            Some("LoginRequest") => {
                requested = true;
                true
            }
            Some("LoginReply") => !std::mem::take(&mut requested),
            _ => false,
        };
        if starts && !logins.last().expect("current login").is_empty() {
            logins.push(Vec::new());
        }
        logins.last_mut().expect("current login").push(file);
    }
    let mut accounts = Vec::with_capacity(logins.len());
    for login in &logins {
        accounts.push(login_user_id(login)?);
    }
    if accounts.iter().flatten().collect::<HashSet<_>>().len() <= 1 {
        return Ok(Some(logins.concat()));
    }
    // An assist's account can sit beside the player's among the attackers.
    let user_ids = battle_user_ids(path)?;
    Ok(logins
        .into_iter()
        .zip(accounts)
        .rev()
        .find_map(|(login, account)| {
            account
                .is_some_and(|account| user_ids.contains(&account))
                .then_some(login)
        }))
}

fn battle_user_ids(path: &Path) -> anyhow::Result<Vec<u64>> {
    if let Some(user_ids) = fight_user_ids(path)? {
        return Ok(user_ids);
    }
    // Round packets carry no fight; their folder's setup reply names the accounts.
    let mut fights = Vec::new();
    if let Some(parent) = path.parent() {
        for sibling in fs::read_dir(parent)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|sibling| sibling.extension().is_some_and(|ext| ext == "json"))
        {
            if let Some(user_ids) = fight_user_ids(&sibling)?
                && !fights.contains(&user_ids)
            {
                fights.push(user_ids);
            }
        }
    }
    match fights.as_slice() {
        [user_ids] => Ok(user_ids.clone()),
        fights => anyhow::bail!(
            "{}: battle folder holds {} different attacker teams",
            path.display(),
            fights.len()
        ),
    }
}

fn fight_user_ids(path: &Path) -> anyhow::Result<Option<Vec<u64>>> {
    let value = read_capture_value(path)?;
    let Some(entities) = value["fight"]["attacker"]["entitys"].as_array() else {
        return Ok(None);
    };
    let mut user_ids = entities
        .iter()
        .filter_map(|entity| json_user_id(&entity["userId"]))
        .filter(|user_id| *user_id > 0)
        .collect::<Vec<_>>();
    user_ids.sort_unstable();
    user_ids.dedup();
    Ok((!user_ids.is_empty()).then_some(user_ids))
}

fn json_user_id(value: &serde_json::Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

fn login_user_id(login: &[PathBuf]) -> anyhow::Result<Option<u64>> {
    let Some(reply) = login
        .iter()
        .find(|file| capture_command(file).as_deref() == Some("GetPlayerInfoReply"))
    else {
        return Ok(None);
    };
    Ok(json_user_id(
        &read_capture_value(reply)?["playerInfo"]["userId"],
    ))
}

fn has_json_packets(directory: &Path) -> bool {
    fs::read_dir(directory).is_ok_and(|entries| {
        entries
            .filter_map(Result::ok)
            .any(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
    })
}

pub(super) fn capture_timeline_through(path: &Path) -> anyhow::Result<Option<Vec<PathBuf>>> {
    let Some(mut files) = session_files(path)? else {
        return Ok(None);
    };

    // A packet read in place from the timeline is its own position, even when an
    // identical packet repeats elsewhere in the session.
    if let Some(index) = timeline_position(&files, path) {
        files.truncate(index + 1);
        return Ok(Some(files));
    }
    let target = fs::read(path)?;
    let command = capture_command(path)
        .ok_or_else(|| anyhow::anyhow!("capture packet has no command name"))?;
    let matches = matching_packets(&files, &command, &target)?;
    let target_index = match matches.as_slice() {
        // Older captures keep a shared timeline without this battle; their
        // build comes from the roster files saved next to the battle.
        [] => return Ok(None),
        [index] => *index,
        _ => resolve_repeated_packet(path, &files, &matches)?,
    };
    files.truncate(target_index + 1);
    Ok(Some(files))
}

fn timeline_position(timeline: &[PathBuf], path: &Path) -> Option<usize> {
    let name = path.file_name()?;
    let directory = fs::canonicalize(path.parent()?).ok()?;
    let timeline_directory = fs::canonicalize(timeline.first()?.parent()?).ok()?;
    (directory == timeline_directory)
        .then(|| {
            timeline
                .iter()
                .position(|file| file.file_name() == Some(name))
        })
        .flatten()
}

fn resolve_repeated_packet(
    path: &Path,
    timeline: &[PathBuf],
    matches: &[usize],
) -> anyhow::Result<usize> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("capture packet has no parent directory"))?;
    let mut resolved = HashSet::new();
    for anchor in fs::read_dir(parent)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|candidate| candidate.is_file() && candidate != path)
    {
        let Some(command) = capture_command(&anchor) else {
            continue;
        };
        if matches!(
            command.as_str(),
            "StartDungeonRequest" | "StartAct229BattleRequest" | "StartTowerBattleRequest"
        ) {
            continue;
        }
        let bytes = fs::read(&anchor)?;
        let anchor_matches = matching_packets(timeline, &command, &bytes)?;
        let [anchor_index] = anchor_matches.as_slice() else {
            continue;
        };
        for target_index in matches.iter().copied() {
            let next_start = timeline
                .iter()
                .enumerate()
                .skip(target_index + 1)
                .find(|(_, path)| is_battle_start_packet(path))
                .map(|(index, _)| index);
            if target_index <= *anchor_index
                && next_start.is_none_or(|next_start| *anchor_index < next_start)
            {
                resolved.insert(target_index);
            }
        }
    }
    match resolved.into_iter().collect::<Vec<_>>().as_slice() {
        [index] => Ok(*index),
        _ => anyhow::bail!("capture packet matches multiple timeline positions"),
    }
}

pub(super) fn is_battle_start_packet(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.ends_with("_StartDungeonReply.json")
                || name.ends_with("_StartTowerBattleReply.json")
                || name.ends_with("_StartAct229BattleReply.json")
        })
}

fn matching_packets(
    timeline: &[PathBuf],
    command: &str,
    expected: &[u8],
) -> anyhow::Result<Vec<usize>> {
    let suffix = format!("_{command}.json");
    timeline
        .iter()
        .enumerate()
        .filter(|(_, path)| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(&suffix))
        })
        .filter_map(|(index, path)| match fs::read(path) {
            Ok(bytes) if bytes == expected => Some(Ok(index)),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(Into::into)
}

pub(super) fn capture_command(path: &Path) -> Option<String> {
    if let Some(packet) = capture_timeline_packet(path) {
        return Some(packet.command.to_owned());
    }
    let stem = path.file_stem()?.to_str()?;
    if stem.starts_with("begin_round_") {
        return Some("BeginRoundReply".to_owned());
    }
    Some(stem.split('_').next()?.to_owned())
}

fn apply_hero_roster(path: &Path, heroes: &mut HashMap<i64, HeroInfo>) -> anyhow::Result<()> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut value);
    let roster: HeroInfoListReply = serde_json::from_value(value)?;
    for hero in roster.heros {
        heroes.insert(hero.uid, hero);
    }
    Ok(())
}

fn apply_hero_update(path: &Path, heroes: &mut HashMap<i64, HeroInfo>) -> anyhow::Result<()> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut value);
    let update: HeroUpdatePush = serde_json::from_value(value)?;
    for hero in update.hero_updates {
        heroes.insert(hero.uid, hero);
    }
    Ok(())
}

fn assist_build_metadata(
    path: &Path,
    selected_assist: Option<SelectedAssist>,
) -> anyhow::Result<BuildMetadata> {
    let Some(selected) = selected_assist else {
        return Ok(BuildMetadata::default());
    };
    let reply: RefreshAssistReply = serde_json::from_value(read_capture_value(path)?)?;
    let mut metadata = BuildMetadata::default();
    let mut uid_match = false;
    let mut selected_hero = None;
    for assist in reply
        .assist_hero_careers
        .into_iter()
        .flat_map(|career| career.assist_hero_infos)
    {
        if assist.hero_uid != Some(selected.hero_uid) {
            continue;
        }
        uid_match = true;
        if assist.user_id == Some(selected.user_id) && selected_hero.replace(assist).is_some() {
            anyhow::bail!(
                "selected assist {} has duplicate metadata for user {}",
                selected.hero_uid,
                selected.user_id,
            );
        }
    }
    let Some(assist) = selected_hero else {
        if uid_match {
            anyhow::bail!(
                "selected assist {} user mismatch: request={}",
                selected.hero_uid,
                selected.user_id,
            );
        }
        return Ok(metadata);
    };
    let (hero, style) = assist_hero_build(assist)?;
    metadata.talent_styles.insert(hero.uid, style);
    metadata.heroes.insert(hero.uid, hero);
    Ok(metadata)
}

fn assist_hero_build(assist: AssistHeroInfo) -> anyhow::Result<(HeroInfo, i32)> {
    let uid = assist
        .hero_uid
        .filter(|uid| *uid > 0)
        .ok_or_else(|| anyhow::anyhow!("assist hero is missing a valid uid"))?;
    let user_id = assist
        .user_id
        .filter(|user_id| *user_id > 0)
        .ok_or_else(|| anyhow::anyhow!("assist hero {uid} is missing a valid user id"))?;
    let hero_id = assist
        .hero_id
        .filter(|hero_id| *hero_id > 0)
        .ok_or_else(|| anyhow::anyhow!("assist hero {uid} is missing a valid hero id"))?;
    let style = assist
        .style
        .filter(|style| *style >= 0)
        .ok_or_else(|| anyhow::anyhow!("assist hero {uid} is missing a valid talent style"))?;
    Ok((
        HeroInfo {
            uid,
            user_id,
            hero_id,
            level: assist.level,
            rank: assist.rank,
            skin: assist.skin,
            passive_skill_level: assist.passive_skill_level,
            ex_skill_level: assist.ex_skill_level,
            talent: assist.talent,
            talent_cube_infos: assist.talent_cube_infos,
            destiny_rank: assist.destiny_rank,
            destiny_level: assist.destiny_level,
            destiny_stone: assist.destiny_stone,
            extra_str: assist.extra_str,
            ..Default::default()
        },
        style,
    ))
}
