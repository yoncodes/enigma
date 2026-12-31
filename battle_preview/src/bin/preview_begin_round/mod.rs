use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use anyhow::Context;
use battle::tooling::{
    damage_tracing_enabled,
    replay::{
        ClothSkillType, QteAllyBuffChoice, ReplayBattle, resync_observed_state,
        seed_observed_redeal,
    },
    scan::effect_catalog,
};
use battle_preview::{
    StartRequestSource, array_len_diff_lines, atomic_side_skills, begin_round_inputs,
    build_metadata_source, canonical_comparison, comparable_json, expand_compressed_fight_steps,
    first_diff_path, normalize_live_json, opening_determinism, preview_attributes,
    preview_output_text, render_json_with_capture_conventions, reply_output_path,
    rouge2_side_skills, seed_action_determinism, seed_round_determinism, solve_ai_hand,
    take_output_dir, take_wire_schema, terminal_output_path, tower_plan_id_from_request,
    value_at_diff_path,
};
use sonettobuf::{
    AutoRoundReply, AutoRoundRequest, BeginRoundReply, BeginRoundRequest, Fight, FightRound,
    FightStep, UseClothSkillReply, UseClothSkillRequest, UseQteSkillRequest,
    effect_type_enum::EffectType,
};

mod ally_aim;
mod capture;
mod card_roll;
mod damage_comparison;
mod damage_export;
mod end_fight;

use capture::CapturedBattle;
use card_roll::CardRoll;
use damage_export::DamageExport;

fn main() -> anyhow::Result<()> {
    std::thread::Builder::new()
        .name("begin-round-preview".to_owned())
        .stack_size(32 * 1024 * 1024)
        .spawn(run)?
        .join()
        .map_err(|_| io::Error::other("begin-round preview thread panicked"))?
}

fn run() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let input_root = root.join("battles");
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let output_root = take_output_dir(&mut args, root.join("battles_gen"))?;
    let wire_schema = take_wire_schema(&mut args)?;
    let db = init_config()?;
    let mut damage_export = DamageExport::from_args(&mut args)?;
    let end_fight = end_fight::from_args(&mut args)?;
    let resync = take_flag(&mut args, "--resync");
    let card_roll = CardRoll::from_args(&mut args)?;
    let mut battles = Vec::new();
    let mut fixture_args = Vec::new();
    let mut session_replies = Vec::new();
    let mut has_session_input = false;
    for arg in args {
        let path = Path::new(&arg);
        if capture::is_session_dir(path) {
            has_session_input = true;
            for battle in CapturedBattle::from_session(path)? {
                let inputs = battle
                    .rounds
                    .iter()
                    .map(|round| (round.index, round.reply.clone()))
                    .collect::<Vec<_>>();
                battles.push((Ok(battle), inputs));
            }
        } else if capture::is_session_round_reply(path) {
            has_session_input = true;
            session_replies.push(path.to_path_buf());
        } else {
            fixture_args.push(arg);
        }
    }
    battles.extend(
        CapturedBattle::from_session_replies(&session_replies)?
            .into_iter()
            .map(|selection| (Ok(selection.battle), selection.replies)),
    );
    // Session directories alone select only their own battles.
    if !has_session_input || !fixture_args.is_empty() {
        for (through, inputs) in battle_groups(begin_round_inputs(&input_root, fixture_args)?) {
            battles.push((CapturedBattle::from_folder(&through), inputs));
        }
    }

    if battles.is_empty() {
        println!("no battles found in the given inputs");
    }
    anyhow::ensure!(
        card_roll.is_none() || matches!(battles.as_slice(), [(_, inputs)] if !inputs.is_empty()),
        "--auto-card-roll requires one battle with a round reply"
    );
    anyhow::ensure!(
        end_fight.is_none()
            || (!resync && matches!(battles.as_slice(), [(_, inputs)] if !inputs.is_empty())),
        "--end-fight requires one battle replayed without --resync"
    );
    for (battle, inputs) in battles {
        let Some(&(through, _)) = inputs.last() else {
            continue;
        };
        let run = battle.and_then(|mut battle| {
            battle.wire_schema = wire_schema;
            println!("battle start={}", battle.start.display());
            replay_rounds(
                db,
                &battle,
                through,
                resync,
                damage_export.as_mut(),
                card_roll,
                end_fight.is_some(),
            )
        });
        if let Some(export) = &mut damage_export {
            match &run {
                Err(error) => export.warning(&format!("through round {through}: {error:#}"))?,
                Ok(run) => {
                    if let Some(error) = &run.stopped {
                        export.warning(error)?;
                    }
                    if let Some(last) = run.outcomes.last()
                        && let Err(error) = &last.result
                    {
                        export.warning(&format!("round {}: {error}", last.index))?;
                    }
                }
            }
        }
        if let Ok(run) = run.as_ref() {
            for outcome in &run.auto_outcomes {
                if let Some(error) = &outcome.observation_error {
                    println!("{} auto=ERROR {error:#}", outcome.captured.display());
                    continue;
                }
                if let Err(error) = report_auto_input(
                    &input_root,
                    &output_root,
                    &outcome.captured,
                    &outcome.generated,
                    outcome.observed_aims,
                    outcome.observed_card,
                ) {
                    if outcome.observed_card.is_some() {
                        return Err(error);
                    }
                    println!("{} auto=ERROR {error:#}", outcome.captured.display());
                }
            }
            for outcome in &run.cloth_outcomes {
                if let Err(error) = report_cloth_input(
                    &input_root,
                    &output_root,
                    &outcome.captured,
                    &outcome.generated,
                ) {
                    println!("{} cloth=ERROR {error:#}", outcome.captured.display());
                }
            }
        }
        for (index, input) in inputs {
            let reported = run
                .as_ref()
                .map_err(|error| anyhow::anyhow!("{error:#}"))
                .and_then(|run| report_input(&input_root, &output_root, &input, index, run));
            if let Err(error) = reported {
                println!("{} round=ERROR {error:#}", input.display());
            }
        }
        if card_roll.is_some() {
            let run = run.as_ref().map_err(|error| anyhow::anyhow!("{error:#}"))?;
            if let Some(error) = &run.stopped {
                anyhow::bail!("{error}");
            }
            anyhow::ensure!(
                run.auto_outcomes
                    .iter()
                    .any(|outcome| outcome.observed_card.is_some()),
                "no directly submitted auto plan reached the requested card roll"
            );
        }
        if let Some(capture) = &end_fight {
            let run = run.as_ref().map_err(|error| anyhow::anyhow!("{error:#}"))?;
            let terminal = run
                .terminal
                .as_ref()
                .context("replay did not finish the selected round")?;
            let output = terminal_output_path(&input_root, &output_root, capture)?;
            end_fight::report(capture, &output, terminal)?;
        }
    }

    if let Some(export) = damage_export {
        export.finish()?;
    }

    Ok(())
}

fn report_auto_input(
    input_root: &Path,
    output_root: &Path,
    input: &Path,
    generated: &AutoRoundReply,
    observed_aims: usize,
    observed_card: Option<usize>,
) -> anyhow::Result<()> {
    let original_text = fs::read_to_string(input)?;
    let original: serde_json::Value = serde_json::from_str(&original_text)?;
    let generated = serde_json::to_value(generated)?;
    let output_value = render_json_with_capture_conventions(&generated, &original);
    let generated_compare = comparable_json(generated);
    let original_compare = comparable_json(original.clone());
    let matches = generated_compare == original_compare;
    if !matches {
        for path in auto_reply_diff_paths(&generated_compare, &original_compare) {
            eprintln!("  auto diff: {path}");
            let array_lines =
                array_len_diff_lines(&generated_compare, &original_compare, &path, "");
            if array_lines.is_empty() {
                eprintln!(
                    "    generated={} captured={}",
                    value_at_diff_path(&generated_compare, &path, "")
                        .map_or_else(|| "-".to_owned(), serde_json::Value::to_string),
                    value_at_diff_path(&original_compare, &path, "")
                        .map_or_else(|| "-".to_owned(), serde_json::Value::to_string),
                );
            } else {
                for line in array_lines {
                    eprintln!("    {line}");
                }
            }
        }
    }
    let assisted_root = observed_card.map(|pick| {
        output_root
            .join("observed-auto-cards")
            .join(pick.to_string())
    });
    let output = reply_output_path(
        input_root,
        assisted_root.as_deref().unwrap_or(output_root),
        input,
    )?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        &output,
        preview_output_text(&output_value, &original, original_text)?,
    )?;
    println!(
        "{} auto={}{}{}",
        output.display(),
        if matches { "MATCH" } else { "DIFF" },
        if observed_aims > 0 {
            format!(" observed_aim_inputs={observed_aims}")
        } else {
            String::new()
        },
        observed_card
            .map(|pick| format!(" observed_card_pick={pick}"))
            .unwrap_or_default(),
    );
    Ok(())
}

fn auto_reply_diff_paths(
    generated: &serde_json::Value,
    captured: &serde_json::Value,
) -> Vec<String> {
    let (serde_json::Value::Object(generated), serde_json::Value::Object(captured)) =
        (generated, captured)
    else {
        return first_diff_path(generated, captured, "")
            .into_iter()
            .collect();
    };
    let mut fields = generated.keys().chain(captured.keys()).collect::<Vec<_>>();
    fields.sort_unstable();
    fields.dedup();
    fields
        .into_iter()
        .filter_map(|field| {
            let path = format!("/{field}");
            match (generated.get(field), captured.get(field)) {
                (Some(generated), Some(captured)) if generated != captured => {
                    first_diff_path(generated, captured, &path).or(Some(path))
                }
                (None, Some(_)) | (Some(_), None) => Some(path),
                _ => None,
            }
        })
        .collect()
}

fn report_cloth_input(
    input_root: &Path,
    output_root: &Path,
    input: &Path,
    generated: &UseClothSkillReply,
) -> anyhow::Result<()> {
    let original_text = fs::read_to_string(input)?;
    let original = captured_original(input)?;
    let generated = serde_json::to_value(generated)?;
    let output_value = render_json_with_capture_conventions(&generated, &original);
    let (generated_compare, original_compare) = canonical_comparison(generated, original.clone());
    let matches = generated_compare == original_compare;
    if !matches && let Some(path) = first_diff_path(&generated_compare, &original_compare, "") {
        eprintln!("  first cloth diff: {path}");
    }
    let output = reply_output_path(input_root, output_root, input)?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        &output,
        preview_output_text(&output_value, &original, original_text)?,
    )?;
    println!(
        "{} cloth={}",
        output.display(),
        if matches { "MATCH" } else { "DIFF" },
    );
    Ok(())
}

fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let before = args.len();
    args.retain(|arg| arg != flag);
    args.len() != before
}

// One replay per battle directory, through the latest requested round.
fn battle_groups(inputs: Vec<PathBuf>) -> Vec<(PathBuf, Vec<(i32, PathBuf)>)> {
    let mut groups = std::collections::BTreeMap::<PathBuf, Vec<(i32, PathBuf)>>::new();
    for input in inputs {
        let index = round_index(&input).unwrap_or(i32::MAX);
        groups
            .entry(input.parent().map(Path::to_path_buf).unwrap_or_default())
            .or_default()
            .push((index, input));
    }
    groups
        .into_values()
        .filter_map(|mut inputs| {
            inputs.sort();
            let through = inputs.last()?.1.clone();
            Some((through, inputs))
        })
        .collect()
}

fn report_input(
    input_root: &Path,
    output_root: &Path,
    input: &Path,
    index: i32,
    run: &ReplayRun,
) -> anyhow::Result<()> {
    let Some(outcome) = run.outcomes.iter().find(|outcome| outcome.index == index) else {
        let reason = match run.outcomes.last() {
            Some(RoundOutcome {
                index,
                result: Err(error),
                ..
            }) => format!("round {index}: {error}"),
            _ => run
                .stopped
                .clone()
                .unwrap_or_else(|| "round was not replayed".to_owned()),
        };
        println!("{} round=BLOCKED {reason}", input.display());
        return Ok(());
    };
    let generated_round = match &outcome.result {
        Ok(round) => round.clone(),
        Err(error) => {
            println!("{} round=ERROR {error}", input.display());
            return Ok(());
        }
    };
    let original_text = fs::read_to_string(input)?;
    let original = captured_original(input)?;
    damage_comparison::report(&generated_round, &captured_round(input)?);
    let generated = BeginRoundReply {
        round: Some(generated_round),
    };
    let generated_value = serde_json::to_value(&generated)?;
    let output_value = render_json_with_capture_conventions(&generated_value, &original);
    let (generated_compare, original_compare) =
        canonical_comparison(generated_value, original.clone());
    let round_matches = generated_compare.get("round") == original_compare.get("round");
    if !round_matches
        && let (Some(generated_round), Some(original_round)) = (
            generated_compare.get("round"),
            original_compare.get("round"),
        )
        && let Some(path) = first_diff_path(generated_round, original_round, "/round")
    {
        eprintln!("  first round diff: {path}");
        if let (Some(generated), Some(captured)) = (
            value_at_diff_path(generated_round, &path, "/round"),
            value_at_diff_path(original_round, &path, "/round"),
        ) {
            eprintln!("    generated={generated} captured={captured}");
        }
        for line in array_len_diff_lines(generated_round, original_round, &path, "/round") {
            eprintln!("    {line}");
        }
    }
    let output = reply_output_path(input_root, output_root, input)?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        &output,
        preview_output_text(&output_value, &original, original_text)?,
    )?;
    println!(
        "{} round={}{} build={}",
        output.display(),
        if round_matches { "MATCH" } else { "DIFF" },
        if outcome.resynced { " resynced" } else { "" },
        run.build,
    );
    Ok(())
}

fn init_config() -> anyhow::Result<&'static config::GameDB> {
    let data = env::var_os("ENIGMA_BATTLE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/excel2json"));
    config::init(data.to_str().unwrap())?;
    Ok(config::configs::get())
}

fn read_start_reply(path: &Path) -> anyhow::Result<serde_json::Value> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    if let Some(start) = value.get("startDungeonReply").cloned() {
        value = start;
    }
    expand_compressed_fight_steps(&mut value)?;
    normalize_live_json(&mut value);
    Ok(value)
}

fn captured_original(path: &Path) -> anyhow::Result<serde_json::Value> {
    let mut original: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    expand_compressed_fight_steps(&mut original)?;
    Ok(original)
}

#[cfg(all(test, feature = "private-fixtures"))]
fn generate_reply(
    db: &'static config::GameDB,
    path: &Path,
) -> anyhow::Result<(BeginRoundReply, serde_json::Value)> {
    let original = captured_original(path)?;
    let round = replay_to_round(db, path)?;

    Ok((BeginRoundReply { round: Some(round) }, original))
}

#[cfg(all(test, feature = "private-fixtures"))]
fn replay_to_round(db: &'static config::GameDB, path: &Path) -> anyhow::Result<FightRound> {
    let battle = CapturedBattle::from_folder(path)?;
    let outcome = replay_rounds(db, &battle, round_index(path)?, false, None, None, false)?
        .outcomes
        .pop()
        .ok_or_else(|| io::Error::other(format!("{} has no replayed round", path.display())))?;
    outcome
        .result
        .map_err(|error| io::Error::other(error).into())
}

struct RoundOutcome {
    index: i32,
    result: Result<FightRound, String>,
    resynced: bool,
}

struct ClothOutcome {
    captured: PathBuf,
    generated: UseClothSkillReply,
}

struct AutoOutcome {
    captured: PathBuf,
    generated: AutoRoundReply,
    observed_aims: usize,
    observed_card: Option<usize>,
    observation_error: Option<anyhow::Error>,
}

struct ReplayRun {
    outcomes: Vec<RoundOutcome>,
    auto_outcomes: Vec<AutoOutcome>,
    cloth_outcomes: Vec<ClothOutcome>,
    stopped: Option<String>,
    build: &'static str,
    terminal: Option<end_fight::Summary>,
}

/// Replays captured requests through `ReplayBattle` from the captured start-state fixture,
/// once, through the round at `path`. Later captured replies are comparison evidence; with
/// `resync` they also reset observed HP, ex points, and the hand between rounds so later
/// rounds can run past an earlier divergence. The first failing round ends the replay.
fn replay_rounds(
    db: &'static config::GameDB,
    battle: &CapturedBattle,
    through: i32,
    resync: bool,
    mut export: Option<&mut DamageExport>,
    mut card_roll: Option<CardRoll>,
    compare_end_fight: bool,
) -> anyhow::Result<ReplayRun> {
    let value = read_start_reply(&battle.start)?;
    let fight = value.get("fight").cloned().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} has no captured start fight", battle.start.display()),
        )
    })?;
    let fight: Fight = serde_json::from_value(fight)?;
    if let Some(export) = export.as_deref_mut() {
        export.battle(&battle.start, &fight, through, resync)?;
    }
    let captured_start_round: FightRound = serde_json::from_value(
        value
            .get("round")
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "capture has no round"))?,
    )?;
    let (ex_attributes, sp_attributes) = preview_attributes(
        &fight,
        &battle.metadata,
        StartRequestSource::Captured(battle.start_request.as_deref()),
    )?;
    let tower_rules = battle
        .start_request
        .as_deref()
        .and_then(tower_plan_id_from_request)
        .map(|plan_id| battle::tooling::system_plan_rules(db, &fight, plan_id))
        .transpose()?
        .unwrap_or_default();
    let rouge2_rule_skills = rouge2_side_skills(db, &fight, &battle.start)?;
    let atomic_rule_skills = atomic_side_skills(db, &fight, &battle.start)?;
    let mut opening_determinism =
        opening_determinism(db, &fight, &captured_start_round).map_err(anyhow::Error::msg)?;
    let ai_hand_plan = {
        let mut captured_rounds = Vec::new();
        for round in battle.rounds.iter().filter(|round| round.index <= through) {
            match captured_round(&round.reply) {
                Ok(captured) => captured_rounds.push(captured),
                Err(_) => break,
            }
        }
        solve_ai_hand(&fight, &captured_start_round, &captured_rounds)
    };
    if let Some(plan) = ai_hand_plan.as_ref() {
        opening_determinism.enqueue_opening_ai_hand(plan.opening_hand.clone());
        opening_determinism.enqueue_ai_play_indices(plan.opening_play_indices.clone());
    }
    let mut runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(db),
        fight,
        battle::tooling::replay::RuntimeOptions {
            ex_attributes,
            sp_attributes,
            wire_schema: battle.wire_schema,
            ..Default::default()
        },
    )
    .map_err(anyhow::Error::msg)
    .context("initialize replay from captured setup")?;
    runtime
        .inherit_absorb_hurt_map_layout(&captured_start_round)
        .map_err(anyhow::Error::msg)?;
    runtime.extend_tower_rules(tower_rules);
    runtime.extend_battle_rule_skills(rouge2_rule_skills.into_iter().chain(atomic_rule_skills));
    let start_round = DamageExport::phase(
        &mut export,
        "opening",
        0,
        &battle.start,
        |round| Some(round),
        || runtime.start_round(Some(opening_determinism)),
    )?
    .map_err(io::Error::other)?;
    if damage_tracing_enabled() {
        eprintln!("  start-round damage:");
    }
    damage_comparison::report(&start_round, &captured_start_round);
    let mut run = ReplayRun {
        outcomes: Vec::new(),
        auto_outcomes: Vec::new(),
        cloth_outcomes: Vec::new(),
        stopped: None,
        build: build_metadata_source(&battle.metadata)?,
        terminal: None,
    };
    let mut resynced = false;
    if resync {
        match resync_round(&mut runtime, 0, &captured_start_round) {
            Ok(changed) => resynced |= changed,
            Err(error) => {
                run.stopped = Some(format!("resync after start: {error:#}"));
                return Ok(run);
            }
        }
    }
    // Captured replies in wire order; dropped once a reply is missing, because a gap could hide
    // a resource change.
    let mut captured_history = Some(vec![captured_start_round.clone()]);
    let mut previous_captured_round = captured_start_round;
    match replay_cloth_input(
        &battle.start_cloth,
        &mut runtime,
        resync,
        &mut resynced,
        &mut run.cloth_outcomes,
        &mut export,
        0,
    ) {
        Ok(replies) => record_captured(&mut captured_history, replies),
        Err(error) => {
            run.stopped = Some(format!("cloth before round 1: {error:#}"));
            return Ok(run);
        }
    }

    for (round_pos, round) in battle
        .rounds
        .iter()
        .filter(|round| round.index <= through)
        .enumerate()
    {
        let index = round.index;
        let evidence = (|| -> anyhow::Result<(BeginRoundRequest, FightRound)> {
            let request = begin_round_request(&round.request)?;
            let captured = captured_round(&round.reply)?;
            validate_captured_round_continuity(
                &previous_captured_round,
                &captured,
                captured_extra_round(&round.cloth)?,
                runtime.uses_absolute_round_numbers(),
            )?;
            Ok((request, captured))
        })();
        let observed_round = evidence.as_ref().is_ok_and(|(_, captured)| {
            previous_captured_round.cur_round.is_some() && captured.cur_round.is_some()
        });
        // Capture problems block this round and every later one, never the earlier results.
        let prepared = (|| -> anyhow::Result<(BeginRoundRequest, FightRound)> {
            replay_auto_inputs(
                round,
                0,
                &runtime,
                evidence
                    .as_ref()
                    .ok()
                    .filter(|_| observed_round)
                    .map(|(request, captured)| (request, captured)),
                &mut run.auto_outcomes,
                &mut card_roll,
            )?;
            let (request, captured) = evidence?;
            let qte_replies = replay_qte_inputs(
                &round.qtes,
                0,
                &mut runtime,
                resync,
                &mut resynced,
                &mut export,
                index,
            )?;
            record_captured(&mut captured_history, qte_replies);
            for (offset, cloth) in round.cloth.iter().enumerate() {
                let replies = replay_cloth_input(
                    std::slice::from_ref(cloth),
                    &mut runtime,
                    resync,
                    &mut resynced,
                    &mut run.cloth_outcomes,
                    &mut export,
                    index,
                )?;
                record_captured(&mut captured_history, replies);
                let qte_replies = replay_qte_inputs(
                    &round.qtes,
                    offset + 1,
                    &mut runtime,
                    resync,
                    &mut resynced,
                    &mut export,
                    index,
                )?;
                record_captured(&mut captured_history, qte_replies);
                replay_auto_inputs(
                    round,
                    offset + 1,
                    &runtime,
                    observed_round.then_some((&request, &captured)),
                    &mut run.auto_outcomes,
                    &mut card_roll,
                )?;
            }
            Ok((request, captured))
        })();
        let (request, captured) = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                run.stopped = Some(format!("round {index} capture: {error:#}"));
                break;
            }
        };
        report_rule_issues(&captured);
        seed_round_determinism(
            &mut runtime,
            effect_catalog::global(),
            &captured,
            captured_history.as_deref().unwrap_or_default(),
        );
        if let Some(round_plan) = ai_hand_plan
            .as_ref()
            .and_then(|plan| plan.rounds.get(round_pos))
        {
            runtime.seed_ai_card_draws(round_plan.draws.clone());
            runtime.seed_ai_play_indices(round_plan.next_play_indices.clone());
        }
        let result = DamageExport::phase(
            &mut export,
            "round",
            index,
            &round.reply,
            |round| Some(round),
            || runtime.advance_round(request),
        )?;
        let failed = result.is_err();
        run.outcomes.push(RoundOutcome {
            index,
            result,
            resynced,
        });
        if failed {
            break;
        }
        if resync {
            match resync_round(&mut runtime, index, &captured) {
                Ok(changed) => resynced |= changed,
                Err(error) => {
                    run.stopped = Some(format!("resync after round {index}: {error:#}"));
                    break;
                }
            }
        }
        record_captured(&mut captured_history, [Some(captured.clone())]);
        previous_captured_round = captured;
    }

    let trailing_round = battle.rounds.last().map_or(1, |round| round.index + 1);
    let reached_trailing_cloth = battle.rounds.last().is_none_or(|last| {
        run.outcomes
            .last()
            .is_some_and(|outcome| outcome.index == last.index && outcome.result.is_ok())
    });
    if !battle.trailing_cloth.is_empty() && run.stopped.is_none() && reached_trailing_cloth {
        match replay_cloth_input(
            &battle.trailing_cloth,
            &mut runtime,
            resync,
            &mut resynced,
            &mut run.cloth_outcomes,
            &mut export,
            trailing_round,
        ) {
            Ok(replies) => record_captured(&mut captured_history, replies),
            Err(error) => {
                run.stopped = Some(format!("cloth before round {trailing_round}: {error:#}"));
            }
        }
    }

    if compare_end_fight
        && run.stopped.is_none()
        && run
            .outcomes
            .last()
            .is_some_and(|round| round.index == through && round.result.is_ok())
    {
        run.terminal = Some(end_fight::Summary::from_runtime(&runtime));
    }
    Ok(run)
}

fn replay_auto_inputs(
    round: &capture::CapturedRound,
    after_cloth: usize,
    runtime: &ReplayBattle,
    played: Option<(&BeginRoundRequest, &FightRound)>,
    outcomes: &mut Vec<AutoOutcome>,
    card_roll: &mut Option<CardRoll>,
) -> anyhow::Result<()> {
    let round_index = round.index;
    for input in round
        .autos
        .iter()
        .filter(|input| input.after_cloth == after_cloth)
    {
        let request = auto_round_request(&input.request)
            .with_context(|| format!("read auto request {}", input.request.display()))?;
        let mut aims = Vec::new();
        let mut observation_error = None;
        let mut observed_pick = None;
        let mut expected_pick = None;
        if request.opers.is_empty()
            && round.directly_submitted(input)
            && let Some((submitted, round)) = played
        {
            match ally_aim::read_reply(&input.reply) {
                Ok(captured) => {
                    aims = ally_aim::observed(&captured, submitted, round);
                    aims.retain(|aim| {
                        battle::tooling::replay::rolls_auto_ally_aim(runtime, aim.skill_id)
                    });
                    if card_roll
                        .as_ref()
                        .is_some_and(|roll| roll.round == round_index)
                    {
                        let roll = card_roll.take().expect("card roll was selected");
                        observed_pick = Some(roll.observe(&captured, submitted, round)?);
                        expected_pick = Some(captured.opers[..roll.pick].to_vec());
                    }
                }
                Err(error) => observation_error = Some(error),
            }
        }
        let generated = battle::tooling::replay::plan_auto_with_observations(
            runtime,
            &request,
            &aims,
            observed_pick.as_ref(),
        )
        .map_err(anyhow::Error::msg)?;
        let observed_card = expected_pick.as_ref().map(Vec::len);
        if let Some(expected) = expected_pick {
            let pick = expected.len();
            anyhow::ensure!(
                generated.opers.get(..pick).is_some_and(|actual| actual
                    .iter()
                    .zip(&expected)
                    .all(|(a, b)| { battle::tooling::replay::same_play(a, b) })),
                "round {round_index} card {pick}: observed choice did not match the legal planned prefix and candidates"
            );
            println!("round {round_index} auto card {pick}: applied observed replay choice");
        }
        outcomes.push(AutoOutcome {
            captured: input.reply.clone(),
            observed_aims: aims.len(),
            observed_card,
            observation_error,
            generated,
        });
    }
    Ok(())
}

fn qte_skill_request(path: &Path) -> anyhow::Result<UseQteSkillRequest> {
    let mut request: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut request);
    Ok(serde_json::from_value(request)?)
}

fn replay_qte_inputs(
    qtes: &[capture::CapturedQte],
    after_cloth: usize,
    runtime: &mut ReplayBattle,
    resync: bool,
    resynced: &mut bool,
    export: &mut Option<&mut DamageExport>,
    round: i32,
) -> anyhow::Result<Vec<Option<FightRound>>> {
    let mut replies = Vec::new();
    for qte in qtes.iter().filter(|qte| qte.after_cloth == after_cloth) {
        let enter_captured = qte.enter_reply.as_deref().map(captured_round).transpose()?;
        replies.push(enter_captured.clone());
        if let Some(captured) = enter_captured.as_ref() {
            seed_action_determinism(runtime, effect_catalog::global(), captured);
        }
        let _ = DamageExport::phase(
            export,
            "qte_enter",
            round,
            &qte.enter_request,
            |reply: &FightRound| Some(reply),
            || runtime.enter_qte_round(),
        )?
        .map_err(io::Error::other)?;
        if resync && let Some(captured) = enter_captured.as_ref() {
            let changes = resync_observed_state(runtime, captured).map_err(io::Error::other)?;
            for change in &changes {
                eprintln!(
                    "  resync after qte enter {}: {change}",
                    qte.enter_request.display()
                );
            }
            *resynced |= !changes.is_empty();
        }
        let mut decoded_skills = Vec::with_capacity(qte.skills.len());
        for skill in &qte.skills {
            let request = qte_skill_request(&skill.request)?;
            let from_id = request.from_id.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("{} missing fromId", skill.request.display()),
                )
            })?;
            let to_id = request.to_id.unwrap_or_default();
            let skill_captured = skill.reply.as_deref().map(captured_round).transpose()?;
            decoded_skills.push((from_id, to_id, &skill.request, skill_captured));
        }
        for (idx, (from_id, to_id, request_path, skill_captured)) in
            decoded_skills.iter().enumerate()
        {
            replies.push(skill_captured.clone());
            if let Some(captured) = skill_captured.as_ref() {
                seed_action_determinism(runtime, effect_catalog::global(), captured);
                let remaining = decoded_skills[idx + 1..]
                    .iter()
                    .map(|(next_from, next_to, _, next_captured)| {
                        (*next_from, *next_to, next_captured.as_ref())
                    })
                    .collect::<Vec<_>>();
                let choices =
                    resolve_qte_ally_buff_choices(runtime, *from_id, *to_id, captured, &remaining);
                runtime.seed_qte_ally_buff_choices(choices);
            } else {
                runtime.seed_qte_ally_buff_choices([]);
            }
            let _ = DamageExport::phase(
                export,
                "qte_skill",
                round,
                request_path,
                |reply: &FightRound| Some(reply),
                || runtime.use_qte_skill(*from_id, *to_id),
            )?
            .map_err(io::Error::other)?;
            if resync && let Some(captured) = skill_captured.as_ref() {
                let changes = resync_observed_state(runtime, captured).map_err(io::Error::other)?;
                for change in &changes {
                    eprintln!(
                        "  resync after qte skill {}: {change}",
                        request_path.display()
                    );
                }
                *resynced |= !changes.is_empty();
            }
        }
    }
    Ok(replies)
}

fn observed_qte_ally_buff_choices(
    runtime: &ReplayBattle,
    from_id: i64,
    captured: &FightRound,
) -> Vec<QteAllyBuffChoice> {
    runtime
        .active_qte_ally_buff_carriers(from_id)
        .into_iter()
        .map(|(owner_uid, buff_id)| QteAllyBuffChoice {
            owner_uid,
            buff_id,
            granted: nested_steps(captured).any(|step| {
                step.act_effect.iter().any(|effect| {
                    matches!(
                        effect.effect_type,
                        Some(kind)
                            if kind == EffectType::Buffadd as i32
                                || kind == EffectType::Buffupdate as i32
                    ) && effect.target_id == Some(owner_uid)
                        && effect.buff.as_ref().and_then(|buff| buff.buff_id) == Some(buff_id)
                })
            }),
        })
        .collect()
}

fn first_buff_add_uid(round: &FightRound) -> Option<i64> {
    nested_steps(round).find_map(|step| {
        step.act_effect.iter().find_map(|effect| {
            (effect.effect_type == Some(EffectType::Buffadd as i32))
                .then(|| effect.buff.as_ref().and_then(|buff| buff.uid))
                .flatten()
        })
    })
}

fn resolve_qte_ally_buff_choices(
    runtime: &ReplayBattle,
    from_id: i64,
    to_id: i64,
    captured: &FightRound,
    remaining_skills: &[(i64, i64, Option<&FightRound>)],
) -> Vec<QteAllyBuffChoice> {
    let mut choices = observed_qte_ally_buff_choices(runtime, from_id, captured);
    let ambiguous = choices
        .iter()
        .enumerate()
        .filter_map(|(index, choice)| {
            (!choice.granted && runtime.buff_at_layer_limit(choice.owner_uid, choice.buff_id))
                .then_some(index)
        })
        .collect::<Vec<_>>();
    if ambiguous.is_empty() || remaining_skills.is_empty() {
        return choices;
    }
    let mut probe = runtime.clone();
    seed_action_determinism(&mut probe, effect_catalog::global(), captured);
    probe.seed_qte_ally_buff_choices(choices.clone());
    if probe.use_qte_skill(from_id, to_id).is_err() {
        return choices;
    }
    for (next_from, next_to, next_captured) in remaining_skills {
        if let Some(next_round) = next_captured {
            seed_action_determinism(&mut probe, effect_catalog::global(), next_round);
            probe.seed_qte_ally_buff_choices(observed_qte_ally_buff_choices(
                &probe, *next_from, next_round,
            ));
        } else {
            probe.seed_qte_ally_buff_choices([]);
        }
        let Ok(generated) = probe.use_qte_skill(*next_from, *next_to) else {
            break;
        };
        if let (Some(expected_uid), Some(generated_uid)) = (
            next_captured.and_then(first_buff_add_uid),
            first_buff_add_uid(&generated),
        ) {
            let delta = expected_uid.saturating_sub(generated_uid);
            if delta > 0 {
                for &index in ambiguous.iter().take(delta as usize) {
                    choices[index].granted = true;
                }
            }
            break;
        }
    }
    choices
}

fn cloth_request(path: &Path) -> anyhow::Result<UseClothSkillRequest> {
    let mut request: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut request);
    Ok(serde_json::from_value(request)?)
}

fn captured_extra_round(inputs: &[capture::CapturedCloth]) -> anyhow::Result<bool> {
    for input in inputs {
        if cloth_request(&input.request)?.r#type == Some(ClothSkillType::ExtraRound as i32) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn resync_round(
    runtime: &mut ReplayBattle,
    index: i32,
    captured: &FightRound,
) -> anyhow::Result<bool> {
    let changes = resync_observed_state(runtime, captured).map_err(io::Error::other)?;
    for change in &changes {
        eprintln!("  resync after round {index}: {change}");
    }
    Ok(!changes.is_empty())
}

fn replay_cloth_input(
    inputs: &[capture::CapturedCloth],
    runtime: &mut ReplayBattle,
    resync: bool,
    resynced: &mut bool,
    outcomes: &mut Vec<ClothOutcome>,
    export: &mut Option<&mut DamageExport>,
    round: i32,
) -> anyhow::Result<Vec<Option<FightRound>>> {
    let mut replies = Vec::new();
    for input in inputs {
        let request = cloth_request(&input.request)?;
        let captured = input
            .reply
            .as_deref()
            .map(captured_cloth_round)
            .transpose()?;
        replies.push(captured.clone());
        if let Some(captured) = captured.as_ref() {
            seed_action_determinism(runtime, effect_catalog::global(), captured);
            if let Some(cards) = captured_cloth_redeal(captured) {
                seed_observed_redeal(runtime, &cards).map_err(io::Error::other)?;
            } else if request.r#type == Some(ClothSkillType::ClothSkill as i32)
                && let Some(skill_id) = request.skill_id.filter(|id| *id > 0)
            {
                let draws = captured_cloth_draws(captured, skill_id);
                if !draws.is_empty() {
                    runtime.seed_card_draws(draws);
                }
            }
        }
        let generated = DamageExport::phase(
            export,
            "cloth",
            round,
            &input.request,
            |reply: &UseClothSkillReply| reply.round.as_ref(),
            || {
                runtime.use_cloth_skill(request).ok_or_else(|| {
                    io::Error::other(format!("invalid cloth input: {}", input.request.display()))
                })
            },
        )??;
        if let Some(captured) = input.reply.as_ref() {
            outcomes.push(ClothOutcome {
                captured: captured.clone(),
                generated,
            });
        }
        if resync && let Some(captured) = captured.as_ref() {
            let changes = resync_observed_state(runtime, captured).map_err(io::Error::other)?;
            for change in &changes {
                eprintln!("  resync after cloth {}: {change}", input.request.display());
            }
            *resynced |= !changes.is_empty();
        }
    }
    Ok(replies)
}

fn record_captured(
    history: &mut Option<Vec<FightRound>>,
    replies: impl IntoIterator<Item = Option<FightRound>>,
) {
    for reply in replies {
        match (reply, history.as_mut()) {
            (Some(reply), Some(history)) => history.push(reply),
            (None, _) => *history = None,
            (Some(_), None) => {}
        }
    }
}

fn captured_cloth_round(path: &Path) -> anyhow::Result<FightRound> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    expand_compressed_fight_steps(&mut value)?;
    normalize_live_json(&mut value);
    let reply: sonettobuf::UseClothSkillReply = serde_json::from_value(value)?;
    reply
        .round
        .ok_or_else(|| anyhow::anyhow!("{} has no cloth round", path.display()))
}

fn captured_cloth_redeal(round: &FightRound) -> Option<Vec<sonettobuf::CardInfo>> {
    nested_steps(round).find_map(|step| {
        step.act_effect
            .iter()
            .find(|effect| {
                effect.effect_type
                    == Some(sonettobuf::effect_type_enum::EffectType::Afterredealcard as i32)
                    && !effect.card_info_list.is_empty()
            })
            .map(|effect| effect.card_info_list.clone())
    })
}

fn captured_cloth_draws(round: &FightRound, skill_id: i32) -> Vec<sonettobuf::CardInfo> {
    if skill_id <= 0 {
        return Vec::new();
    }
    nested_steps(round)
        .flat_map(|step| step.act_effect.iter())
        .filter(|effect| {
            effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32)
                && effect.effect_num == Some(skill_id)
        })
        .filter_map(|effect| effect.card_info.clone())
        .collect()
}

fn cloth_input_paths(parent: &Path, round_index: i32) -> io::Result<Vec<PathBuf>> {
    let base_name = format!("UseClothSkillRequest_{round_index}");
    let mut inputs = fs::read_dir(parent)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_cloth_input(path, &base_name))
        .collect::<Vec<_>>();
    inputs.sort();
    Ok(inputs)
}

fn is_cloth_input(path: &Path, base_name: &str) -> bool {
    path.file_stem()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name == base_name
                || name
                    .strip_prefix(base_name)
                    .is_some_and(|suffix| suffix.starts_with('_'))
        })
        && path
            .extension()
            .is_some_and(|extension| extension == "json")
}

fn report_rule_issues(round: &FightRound) {
    let mut skill_ids = nested_steps(round)
        .filter_map(|step| step.act_id)
        .filter(|skill_id| *skill_id != 0)
        .collect::<Vec<_>>();
    skill_ids.sort_unstable();
    skill_ids.dedup();

    for skill_id in skill_ids {
        for issue in effect_catalog::global().issues(skill_id) {
            eprintln!(
                "  unsupported rule: skill={skill_id} effect={} slot={} opcode={:?} type={:?} reason={:?} raw={:?}",
                issue.effect_id, issue.slot, issue.opcode, issue.type_name, issue.reason, issue.raw,
            );
        }
    }
}

fn nested_steps(round: &FightRound) -> impl Iterator<Item = &FightStep> {
    let mut pending = round.fight_step.iter().rev().collect::<Vec<_>>();
    std::iter::from_fn(move || {
        let step = pending.pop()?;
        pending.extend(
            step.act_effect
                .iter()
                .rev()
                .filter_map(|effect| effect.fight_step.as_ref()),
        );
        Some(step)
    })
}

fn begin_round_request(path: &Path) -> anyhow::Result<BeginRoundRequest> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut value);
    Ok(serde_json::from_value(value)?)
}

fn auto_round_request(path: &Path) -> anyhow::Result<AutoRoundRequest> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut value);
    Ok(serde_json::from_value(value)?)
}

fn captured_round(path: &Path) -> anyhow::Result<FightRound> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    expand_compressed_fight_steps(&mut value)?;
    normalize_live_json(&mut value);
    let round = value.get("round").cloned().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} has no round", path.display()),
        )
    })?;
    Ok(serde_json::from_value(round)?)
}

fn validate_captured_round_continuity(
    previous: &FightRound,
    next: &FightRound,
    extra_round: bool,
    absolute_round_numbers: bool,
) -> io::Result<()> {
    match (previous.cur_round, next.cur_round) {
        (Some(previous), Some(next_round))
            if i64::from(next_round) != i64::from(previous) + i64::from(!extra_round)
                && !(next_round == previous && next.is_finish == Some(true))
                && (extra_round
                    || !absolute_round_numbers
                    || !records_round_advance(next, previous, next_round)) =>
        {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "captured round sequence is misaligned: previous round {previous}, next round {next_round}"
                ),
            ))
        }
        _ => Ok(()),
    }
}

fn records_round_advance(round: &FightRound, previous: i32, next: i32) -> bool {
    let transitions = round
        .fight_step
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter(|effect| effect.effect_type == Some(EffectType::Changeround as i32))
        .map(|effect| effect.effect_num.map(i64::from));
    next > previous && transitions.eq((i64::from(previous) + 1..=i64::from(next)).map(Some))
}

fn round_index(path: &Path) -> anyhow::Result<i32> {
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} has no file stem", path.display()),
            )
        })?;
    let index = stem
        .strip_prefix("begin_round_")
        .or_else(|| stem.strip_prefix("BeginRoundReply_"))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} is not a begin-round capture", path.display()),
            )
        })?;
    Ok(index.parse()?)
}

fn uses_legacy_round_names(path: &Path) -> bool {
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .is_some_and(|stem| stem.starts_with("BeginRoundReply_"))
}

fn round_indices(path: &Path, through: i32) -> anyhow::Result<Vec<i32>> {
    let prefix = if uses_legacy_round_names(path) {
        "BeginRoundReply_"
    } else {
        "begin_round_"
    };
    let mut indices = fs::read_dir(path.parent().unwrap_or_else(|| Path::new(".")))?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            entry
                .path()
                .file_stem()?
                .to_str()?
                .strip_prefix(prefix)?
                .parse()
                .ok()
        })
        .filter(|index| *index <= through)
        .collect::<Vec<_>>();
    indices.sort_unstable();
    Ok(indices)
}

#[cfg(test)]
mod tests;
