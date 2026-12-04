use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, ensure};
use battle::BattleOutcome;
use battle::tooling::replay::ReplayBattle;
use battle_preview::{first_diff_path, normalize_live_json, value_at_diff_path};
use serde_json::json;
use sonettobuf::FightStatistics;

pub(super) struct Summary {
    outcome: BattleOutcome,
    statistics: Vec<FightStatistics>,
}

impl Summary {
    pub(super) fn from_runtime(runtime: &ReplayBattle) -> Self {
        Self {
            outcome: runtime.outcome(),
            statistics: runtime.attack_statistics(),
        }
    }
}

pub(super) fn from_args(args: &mut Vec<String>) -> anyhow::Result<Option<PathBuf>> {
    let Some(index) = args.iter().position(|arg| arg == "--end-fight") else {
        return Ok(None);
    };
    args.remove(index);
    ensure!(
        args.get(index).is_some_and(|arg| !arg.starts_with("--")),
        "--end-fight needs a captured EndFightPush file"
    );
    let path = PathBuf::from(args.remove(index));
    ensure!(
        !args.iter().any(|arg| arg == "--end-fight"),
        "--end-fight can only be provided once"
    );
    Ok(Some(path))
}

pub(super) fn report(path: &Path, output: &Path, replay: &Summary) -> anyhow::Result<()> {
    let mut value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut value);
    let record = value
        .get_mut("record")
        .context("captured EndFightPush has no record")?;
    let captured_outcome = match record
        .get("fightResult")
        .and_then(serde_json::Value::as_i64)
    {
        Some(0) => BattleOutcome::Defeat,
        Some(1) => BattleOutcome::Victory,
        Some(2) => BattleOutcome::OutOfRounds,
        value => anyhow::bail!("capture has no comparable terminal result: {value:?}"),
    };
    let statistics = record
        .get_mut("attackStatistics")
        .context("captured fight record has no attack statistics")?;
    for statistic in statistics
        .as_array_mut()
        .context("expected captured attack statistics array")?
    {
        for field in ["harm", "hurt", "heal"] {
            if let Some(value) = statistic.get_mut(field)
                && let Some(number) = value.as_str()
            {
                *value = number
                    .parse::<i64>()
                    .with_context(|| format!("invalid captured {field}"))?
                    .into();
            }
        }
    }
    let statistics: Vec<FightStatistics> = serde_json::from_value(statistics.take())?;
    let actual = json!({"outcome": format!("{:?}", replay.outcome), "attack_statistics": by_actor(&replay.statistics)?});
    let expected = json!({"outcome": format!("{captured_outcome:?}"), "attack_statistics": by_actor(&statistics)?});
    if let Some(field) = first_diff_path(&actual, &expected, "") {
        println!("{} end_fight=DIFF", path.display());
        eprintln!("  first terminal diff: {field}");
        let field = field.strip_suffix(".len").unwrap_or(&field);
        if let (Some(actual), Some(expected)) = (
            value_at_diff_path(&actual, field, ""),
            value_at_diff_path(&expected, field, ""),
        ) {
            eprintln!("    generated={actual} captured={expected}");
        }
    } else {
        println!("{} end_fight=MATCH", path.display());
    }
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        output,
        serde_json::to_vec_pretty(&json!({"generated": actual, "captured": expected}))?,
    )?;
    println!("terminal_comparison={}", output.display());
    Ok(())
}

fn by_actor(statistics: &[FightStatistics]) -> anyhow::Result<BTreeMap<i64, &FightStatistics>> {
    let mut by_actor = BTreeMap::new();
    for statistic in statistics {
        let uid = statistic
            .hero_uid
            .context("attack statistics have no actor UID")?;
        ensure!(
            by_actor.insert(uid, statistic).is_none(),
            "duplicate attack statistics for {uid}"
        );
    }
    Ok(by_actor)
}
