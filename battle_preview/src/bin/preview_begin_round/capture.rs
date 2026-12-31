use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use battle::tooling::replay::FightWireSchema;
use battle_preview::capture_timeline_packet;

/// The capture files of one battle, in replay order.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CapturedBattle {
    pub start: PathBuf,
    pub start_request: Option<PathBuf>,
    // The packet the build metadata is resolved against.
    pub metadata: PathBuf,
    pub start_cloth: Vec<CapturedCloth>,
    pub rounds: Vec<CapturedRound>,
    pub trailing_cloth: Vec<CapturedCloth>,
    pub wire_schema: FightWireSchema,
}

pub(super) struct SessionSelection {
    pub battle: CapturedBattle,
    pub replies: Vec<(i32, PathBuf)>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CapturedRound {
    pub index: i32,
    pub request: PathBuf,
    pub reply: PathBuf,
    pub autos: Vec<CapturedAuto>,
    pub cloth: Vec<CapturedCloth>,
    pub qtes: Vec<CapturedQte>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct CapturedQte {
    pub enter_request: PathBuf,
    pub enter_reply: Option<PathBuf>,
    pub skills: Vec<CapturedQteSkill>,
    pub after_cloth: usize,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct CapturedQteSkill {
    pub request: PathBuf,
    pub reply: Option<PathBuf>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CapturedAuto {
    pub request: PathBuf,
    pub reply: PathBuf,
    pub after_cloth: usize,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CapturedCloth {
    pub request: PathBuf,
    pub reply: Option<PathBuf>,
}

impl CapturedBattle {
    /// A battle saved as its own folder with fixed file names.
    pub(super) fn from_folder(round_path: &Path) -> anyhow::Result<Self> {
        let parent = round_path.parent().unwrap_or_else(|| Path::new("."));
        let start = [
            "StartDungeonReply.json",
            "StartTowerBattleReply.json",
            "StartAct229BattleReply.json",
        ]
        .map(|name| parent.join(name))
        .into_iter()
        .find(|path| path.exists())
        .unwrap_or_else(|| parent.join("StartTowerBattleReply.json"));
        let start_request = [
            "StartDungeonRequest.json",
            "StartTowerBattleRequest.json",
            "StartAct229BattleRequest.json",
        ]
        .map(|name| parent.join(name))
        .into_iter()
        .find(|path| path.exists());
        let legacy = super::uses_legacy_round_names(round_path);
        let mut rounds = super::round_indices(round_path, i32::MAX)?
            .into_iter()
            .map(|index| {
                let (request, reply) = if legacy {
                    (
                        format!("BeginRoundRequest_{index}.json"),
                        format!("BeginRoundReply_{index}.json"),
                    )
                } else {
                    (
                        format!("begin_round_{index}_request.json"),
                        format!("begin_round_{index}.json"),
                    )
                };
                Ok(CapturedRound {
                    index,
                    request: parent.join(request),
                    reply: parent.join(reply),
                    autos: auto_input(parent, index).into_iter().collect(),
                    cloth: cloth_inputs(parent, index)?,
                    qtes: Vec::new(),
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        if let Some(session) = common_session_battle(parent, &start)?
            && session.rounds.iter().any(|round| !round.qtes.is_empty())
        {
            for round in &mut rounds {
                if let Some(session_round) = session
                    .rounds
                    .iter()
                    .find(|candidate| candidate.index == round.index && !candidate.qtes.is_empty())
                    && round.reply.exists()
                    && session_round.reply.exists()
                    && files_equal(&session_round.reply, &round.reply)?
                {
                    round.qtes = session_round
                        .qtes
                        .iter()
                        .cloned()
                        .map(|mut qte| {
                            qte.after_cloth = qte.after_cloth.min(round.cloth.len());
                            qte
                        })
                        .collect();
                }
            }
        }
        let trailing_round = rounds.last().map_or(1, |round| round.index + 1);
        Ok(Self {
            start,
            start_request,
            metadata: round_path.to_path_buf(),
            start_cloth: cloth_inputs(parent, 0)?,
            rounds,
            trailing_cloth: cloth_inputs(parent, trailing_round)?,
            wire_schema: FightWireSchema::default(),
        })
    }

    pub(super) fn from_session(dir: &Path) -> anyhow::Result<Vec<Self>> {
        let mut files = fs::read_dir(dir)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .collect::<Vec<_>>();
        files.sort();
        Ok(split_session(&files))
    }

    pub(super) fn from_session_replies(paths: &[PathBuf]) -> anyhow::Result<Vec<SessionSelection>> {
        let mut battles = BTreeMap::new();
        for path in paths {
            let (battle, index) = Self::from_session_reply(path)?;
            battles
                .entry(fs::canonicalize(&battle.start)?)
                .or_insert_with(|| SessionSelection {
                    battle,
                    replies: Vec::new(),
                })
                .replies
                .push((index, path.clone()));
        }
        for selection in battles.values_mut() {
            selection.replies.sort();
            selection.replies.dedup_by_key(|(index, _)| *index);
        }
        Ok(battles.into_values().collect())
    }

    fn from_session_reply(path: &Path) -> anyhow::Result<(Self, i32)> {
        let parent = path.parent().unwrap_or_else(|| Path::new("."));
        Self::from_session(parent)?
            .into_iter()
            .find_map(|battle| {
                battle
                    .rounds
                    .iter()
                    .find(|round| round.reply == path)
                    .map(|round| round.index)
                    .map(|index| (battle, index))
            })
            .ok_or_else(|| anyhow::anyhow!("{} is not paired in a captured battle", path.display()))
    }
}

impl CapturedRound {
    pub(super) fn directly_submitted(&self, auto: &CapturedAuto) -> bool {
        if self.autos.last() != Some(auto) || auto.after_cloth != self.cloth.len() {
            return false;
        }
        let paths = [&auto.request, &auto.reply, &self.request, &self.reply];
        let sequence =
            paths.map(|path| capture_timeline_packet(path).map(|packet| packet.sequence));
        let [Some(start), Some(planned), Some(submitted), Some(finished)] = sequence else {
            return false;
        };
        start.checked_add(1) == Some(planned)
            && planned.checked_add(1) == Some(submitted)
            && submitted.checked_add(1) == Some(finished)
    }
}

pub(super) fn is_session_dir(path: &Path) -> bool {
    path.is_dir()
        && fs::read_dir(path).is_ok_and(|entries| {
            entries
                .filter_map(Result::ok)
                .any(|entry| command(&entry.path()).is_some_and(is_start_reply))
        })
}

pub(super) fn is_session_round_reply(path: &Path) -> bool {
    path.is_file() && command(path) == Some("BeginRoundReply")
}

fn split_session(files: &[PathBuf]) -> Vec<CapturedBattle> {
    let mut battles = Vec::new();
    let mut current: Option<CapturedBattle> = None;
    let mut last_start_request = None;
    let mut cloth = Vec::new();
    let mut request = None;
    let mut auto_request = None;
    let mut autos = Vec::new();
    let mut qtes: Vec<CapturedQte> = Vec::new();
    for file in files {
        let Some(command) = command(file) else {
            continue;
        };
        match command {
            "StartDungeonRequest" | "StartTowerBattleRequest" | "StartAct229BattleRequest" => {
                last_start_request = Some(file.clone());
            }
            command if is_start_reply(command) => {
                if let Some(battle) = current.as_mut() {
                    battle.trailing_cloth = std::mem::take(&mut cloth);
                }
                battles.extend(current.take());
                cloth.clear();
                request = None;
                auto_request = None;
                autos.clear();
                qtes.clear();
                current = Some(CapturedBattle {
                    start: file.clone(),
                    start_request: last_start_request.take(),
                    metadata: file.clone(),
                    ..Default::default()
                });
            }
            "UseClothSkillRequest" if current.is_some() => cloth.push(CapturedCloth {
                request: file.clone(),
                reply: None,
            }),
            "UseClothSkillReply" if current.is_some() => {
                if let Some(input) = cloth.iter_mut().rev().find(|input| input.reply.is_none()) {
                    input.reply = Some(file.clone());
                }
            }
            "AutoRoundRequest" if current.is_some() => {
                auto_request = Some((file.clone(), cloth.len()));
            }
            "AutoRoundReply" if current.is_some() => {
                if let Some((request, after_cloth)) = auto_request.take() {
                    autos.push(CapturedAuto {
                        request,
                        reply: file.clone(),
                        after_cloth,
                    });
                }
            }
            "EnterQTERoundRequest" if current.is_some() => qtes.push(CapturedQte {
                enter_request: file.clone(),
                enter_reply: None,
                skills: Vec::new(),
                after_cloth: cloth.len(),
            }),
            "EnterQTERoundReply" if current.is_some() => {
                if let Some(qte) = qtes.iter_mut().rev().find(|qte| qte.enter_reply.is_none()) {
                    qte.enter_reply = Some(file.clone());
                }
            }
            "UseQTESkillRequest" if current.is_some() => {
                if let Some(active) = qtes.last_mut() {
                    active.skills.push(CapturedQteSkill {
                        request: file.clone(),
                        reply: None,
                    });
                }
            }
            "UseQTESkillReply" if current.is_some() => {
                if let Some(active) = qtes.last_mut()
                    && let Some(skill) = active
                        .skills
                        .iter_mut()
                        .rev()
                        .find(|skill| skill.reply.is_none())
                {
                    skill.reply = Some(file.clone());
                }
            }
            "BeginRoundRequest" if current.is_some() => request = Some(file.clone()),
            "BeginRoundReply" => {
                if let (Some(battle), Some(request)) = (current.as_mut(), request.take()) {
                    let index = battle.rounds.len() as i32 + 1;
                    battle.rounds.push(CapturedRound {
                        index,
                        request,
                        reply: file.clone(),
                        autos: std::mem::take(&mut autos),
                        cloth: std::mem::take(&mut cloth),
                        qtes: std::mem::take(&mut qtes),
                    });
                }
                auto_request = None;
                autos.clear();
                qtes.clear();
            }
            "EndFightRequest" | "EndFightPush" | "EndFightReply" => {
                if let Some(battle) = current.as_mut() {
                    battle.trailing_cloth = std::mem::take(&mut cloth);
                }
                battles.extend(current.take());
            }
            _ => {}
        }
    }
    if let Some(battle) = current.as_mut() {
        battle.trailing_cloth = std::mem::take(&mut cloth);
    }
    battles.extend(current);
    battles
}

fn auto_input(parent: &Path, round_index: i32) -> Option<CapturedAuto> {
    let request = parent.join(format!("AutoRoundRequest_{round_index}.json"));
    let reply = parent.join(format!("AutoRoundReply_{round_index}.json"));
    (request.exists() && reply.exists()).then_some(CapturedAuto {
        request,
        reply,
        after_cloth: 0,
    })
}

fn cloth_inputs(parent: &Path, round_index: i32) -> io::Result<Vec<CapturedCloth>> {
    let mut requests = super::cloth_input_paths(parent, round_index)?;
    let reply_name = format!("UseClothSkillReply_{round_index}");
    let mut replies = fs::read_dir(parent)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| super::is_cloth_input(path, &reply_name))
        .collect::<Vec<_>>();
    replies.sort();
    if requests.is_empty() && !replies.is_empty() {
        let recovered = replies
            .iter()
            .map(|reply| common_cloth_request(parent, reply))
            .collect::<io::Result<Vec<_>>>()?;
        if recovered.iter().all(Option::is_some) {
            requests = recovered.into_iter().flatten().collect();
        }
    }
    if !replies.is_empty() && replies.len() != requests.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                "round {round_index} has {} cloth requests but {} replies",
                requests.len(),
                replies.len()
            ),
        ));
    }
    Ok(requests
        .into_iter()
        .enumerate()
        .map(|(index, request)| CapturedCloth {
            request,
            reply: replies.get(index).cloned(),
        })
        .collect())
}

fn common_session_battle(parent: &Path, start: &Path) -> io::Result<Option<CapturedBattle>> {
    let Some(common) = parent
        .parent()
        .and_then(Path::parent)
        .map(|root| root.join("common"))
        .filter(|path| path.is_dir())
    else {
        return Ok(None);
    };
    if !start.exists() {
        return Ok(None);
    }
    let mut files = fs::read_dir(common)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect::<Vec<_>>();
    files.sort();
    let mut matched = None;
    for candidate in split_session(&files) {
        if candidate.start.exists()
            && files_equal(&candidate.start, start)?
            && matched.replace(candidate).is_some()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("ambiguous common start reply: {}", start.display()),
            ));
        }
    }
    Ok(matched)
}

fn files_equal(a: &Path, b: &Path) -> io::Result<bool> {
    Ok(fs::metadata(a)?.len() == fs::metadata(b)?.len() && fs::read(a)? == fs::read(b)?)
}

fn common_cloth_request(parent: &Path, reply: &Path) -> io::Result<Option<PathBuf>> {
    let Some(common) = parent
        .parent()
        .and_then(Path::parent)
        .map(|root| root.join("common"))
        .filter(|path| path.is_dir())
    else {
        return Ok(None);
    };
    let expected = fs::read(reply)?;
    let mut files = fs::read_dir(common)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    files.sort();
    let mut request = None;
    let mut matched = None;
    for path in files {
        match command(&path) {
            Some("UseClothSkillRequest") => request = Some(path),
            Some("UseClothSkillReply") => {
                let candidate = request.take();
                if fs::read(&path)? == expected
                    && let Some(candidate) = candidate
                    && matched.replace(candidate).is_some()
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("ambiguous common cloth reply: {}", reply.display()),
                    ));
                }
            }
            _ => {}
        }
    }
    Ok(matched)
}

fn is_start_reply(command: &str) -> bool {
    matches!(
        command,
        "StartDungeonReply" | "StartTowerBattleReply" | "StartAct229BattleReply"
    )
}

fn command(path: &Path) -> Option<&str> {
    Some(capture_timeline_packet(path)?.command)
}

#[cfg(test)]
mod tests;
