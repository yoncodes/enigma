use std::{
    collections::HashSet,
    env, fs, io,
    path::{Path, PathBuf},
};

use battle::tooling::replay::{FightWireSchema, ReplayBattle};
use battle_preview::{
    LoadoutDiffs, StartRequestSource, array_len_diff_lines, atomic_side_skills, battle_inputs,
    build_metadata_source, canonical_comparison, comparable_json, expand_compressed_fight_steps,
    first_diff_path, loadout_diffs, normalize_live_json, opening_card_push_path,
    opening_determinism, preview_attributes, preview_output_text,
    render_json_with_capture_conventions, reply_output_path, rouge2_side_skills, take_output_dir,
    take_wire_schema, tower_plan_id,
};
use sonettobuf::{CardInfoPush, Fight, FightRound, StartDungeonReply};

fn main() -> anyhow::Result<()> {
    std::thread::Builder::new()
        .name("start-dungeon-preview".to_owned())
        .stack_size(32 * 1024 * 1024)
        .spawn(run)?
        .join()
        .map_err(|_| io::Error::other("start-dungeon preview thread panicked"))?
}

fn run() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let input_root = root.join("battles");
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let output_root = take_output_dir(&mut args, root.join("battles_gen"))?;
    let wire_schema = take_wire_schema(&mut args)?;
    let db = init_config()?;
    let inputs = start_inputs(&input_root, args)?;
    let mut outputs = HashSet::new();

    for input in inputs {
        let output = output_path(&input_root, &output_root, &input, &mut outputs)?;
        let original_text = fs::read_to_string(&input)?;
        let original: serde_json::Value = serde_json::from_str(&original_text)?;
        let captured = captured_start_reply(&original);
        let mut decoded = captured.clone();
        expand_compressed_fight_steps(&mut decoded)?;
        normalize_live_json(&mut decoded);
        let (generated, cards, loadout) = generate_reply(db, &input, &decoded, wire_schema)?;
        for diff in &loadout.fields {
            eprintln!("  loadout diff: {diff}");
        }
        for diff in &loadout.extra_passives {
            eprintln!("  passive diff: {diff}");
        }
        for note in &loadout.live_only_passives {
            eprintln!("  passive note: {note}");
        }
        let generated_value = serde_json::to_value(&generated)?;
        let output_value = render_json_with_capture_conventions(&generated_value, captured);
        let (generated_compare, original_compare) = canonical_comparison(generated_value, decoded);
        let fight_matches = generated_compare.get("fight") == original_compare.get("fight");
        let round_matches = generated_compare.get("round") == original_compare.get("round");
        let card_matches = compare_card_push(&input, cards)?;
        if !round_matches
            && let (Some(generated_round), Some(original_round)) = (
                generated_compare.get("round"),
                original_compare.get("round"),
            )
            && let Some(path) = first_diff_path(generated_round, original_round, "/round")
        {
            eprintln!("  first round diff: {path}");
            for line in array_len_diff_lines(generated_round, original_round, &path, "/round") {
                eprintln!("    {line}");
            }
        }
        if let Some(parent) = output.parent() {
            fs::create_dir_all(parent)?;
        }
        let output_value = wrap_start_reply(&input, &original, output_value);
        fs::write(
            &output,
            preview_output_text(&output_value, &original, original_text)?,
        )?;
        println!(
            "{} fight={} round={} cards={} loadout={} passives={} passive-notes={} build={}",
            output.display(),
            if fight_matches { "MATCH" } else { "DIFF" },
            if round_matches { "MATCH" } else { "DIFF" },
            card_matches.map_or("N/A", |matches| if matches { "MATCH" } else { "DIFF" }),
            if loadout.fields.is_empty() {
                "MATCH"
            } else {
                "DIFF"
            },
            if loadout.extra_passives.is_empty() {
                "MATCH"
            } else {
                "DIFF"
            },
            loadout.live_only_passives.len(),
            build_metadata_source(&input)?,
        );
    }

    Ok(())
}

fn init_config() -> anyhow::Result<&'static config::GameDB> {
    let data = env::var_os("ENIGMA_BATTLE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/excel2json"));
    config::init(data.to_str().unwrap())?;
    Ok(config::configs::get())
}

fn start_inputs(root: &Path, args: Vec<String>) -> anyhow::Result<Vec<PathBuf>> {
    if args.is_empty() {
        let mut inputs = battle_inputs(root, Vec::new(), "StartDungeonReply.json")?;
        inputs.extend(battle_inputs(
            root,
            Vec::new(),
            "StartTowerBattleReply.json",
        )?);
        inputs.extend(battle_inputs(
            root,
            Vec::new(),
            "StartAct229BattleReply.json",
        )?);
        inputs.sort();
        return Ok(inputs);
    }

    Ok(args
        .into_iter()
        .map(|arg| {
            let directory = root.join(&arg);
            [
                "StartDungeonReply.json",
                "StartTowerBattleReply.json",
                "StartAct229BattleReply.json",
            ]
            .into_iter()
            .map(|name| directory.join(name))
            .find(|path| path.exists())
            .unwrap_or_else(|| PathBuf::from(arg))
        })
        .collect())
}

fn captured_start_reply(value: &serde_json::Value) -> &serde_json::Value {
    value.get("startDungeonReply").unwrap_or(value)
}

fn wrap_start_reply(
    input: &Path,
    original: &serde_json::Value,
    output_value: serde_json::Value,
) -> serde_json::Value {
    if original.get("startDungeonReply").is_none() {
        return output_value;
    }
    let mut wrapped = serde_json::Map::new();
    wrapped.insert("startDungeonReply".to_owned(), output_value);
    if let Ok(request_text) =
        fs::read_to_string(input.with_file_name("StartTowerBattleRequest.json"))
        && let Ok(request) = serde_json::from_str::<serde_json::Value>(&request_text)
    {
        for key in ["type", "towerId", "layerId", "difficulty", "talentPlanId"] {
            if let Some(value) = request.get(key).and_then(serde_json::Value::as_i64) {
                wrapped.insert(key.to_owned(), serde_json::json!(value));
            }
        }
    }
    serde_json::Value::Object(wrapped)
}

fn generate_reply(
    db: &'static config::GameDB,
    path: &Path,
    value: &serde_json::Value,
    wire_schema: FightWireSchema,
) -> anyhow::Result<(StartDungeonReply, CardInfoPush, LoadoutDiffs)> {
    let fight = value.get("fight").cloned().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{} has no fight", path.display()),
        )
    })?;
    let fight: Fight = serde_json::from_value(fight)?;
    let captured_round: FightRound = serde_json::from_value(
        value
            .get("round")
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "capture has no round"))?,
    )?;
    let tower_rules = tower_plan_id(path)
        .map(|plan_id| battle::tooling::system_plan_rules(db, &fight, plan_id))
        .transpose()?
        .unwrap_or_default();
    let rouge2_rule_skills = rouge2_side_skills(db, &fight, path)?;
    let atomic_rule_skills = atomic_side_skills(db, &fight, path)?;
    let (ex_attributes, sp_attributes) =
        preview_attributes(&fight, path, StartRequestSource::Discover)?;
    let loadout = loadout_diffs(&fight, path)?;
    let mut determinism =
        opening_determinism(db, &fight, &captured_round).map_err(io::Error::other)?;
    if let Some(opening_hand) = battle_preview::solve_opening_ai_hand(&fight, &captured_round) {
        determinism.enqueue_opening_ai_hand(opening_hand);
    }
    let mut runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(db),
        fight,
        battle::tooling::replay::RuntimeOptions {
            ex_attributes,
            sp_attributes,
            wire_schema,
            ..Default::default()
        },
    )
    .map_err(io::Error::other)?;
    runtime.extend_tower_rules(tower_rules);
    runtime.extend_battle_rule_skills(rouge2_rule_skills.into_iter().chain(atomic_rule_skills));
    runtime
        .start_round(Some(determinism))
        .map_err(io::Error::other)?;

    Ok((
        battle::tooling::start_reply(&runtime),
        runtime.card_info_push(),
        loadout,
    ))
}

fn compare_card_push(path: &Path, generated: CardInfoPush) -> anyhow::Result<Option<bool>> {
    let Some(capture) = opening_card_push_path(path)? else {
        return Ok(None);
    };
    let captured = comparable_json(serde_json::from_str(&fs::read_to_string(capture)?)?);
    let generated = comparable_json(serde_json::to_value(generated)?);
    let matches = generated == captured;
    if !matches && let Some(path) = first_diff_path(&generated, &captured, "/cardInfoPush") {
        eprintln!("  first card push diff: {path}");
        if path.ends_with(".len") {
            let field = path
                .trim_start_matches("/cardInfoPush/")
                .trim_end_matches(".len");
            let generated_len = generated
                .get(field)
                .and_then(serde_json::Value::as_array)
                .map(Vec::len);
            let captured_len = captured
                .get(field)
                .and_then(serde_json::Value::as_array)
                .map(Vec::len);
            eprintln!("  card push {field} generated={generated_len:?} captured={captured_len:?}");
            for line in array_len_diff_lines(&generated, &captured, &path, "/cardInfoPush") {
                eprintln!("    {line}");
            }
        }
    }
    Ok(Some(matches))
}

fn output_path(
    input_root: &Path,
    output_root: &Path,
    input: &Path,
    outputs: &mut HashSet<String>,
) -> anyhow::Result<PathBuf> {
    let output = reply_output_path(input_root, output_root, input)?;
    let collision_key = if cfg!(windows) {
        output.to_string_lossy().to_lowercase()
    } else {
        output.to_string_lossy().into_owned()
    };
    if !outputs.insert(collision_key) {
        anyhow::bail!("multiple inputs map to {}", output.display());
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output_test_paths(label: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "enigma-start-preview-{label}-{}",
            std::process::id()
        ));
        let input_root = root.join("fixtures/battles");
        let output_root = root.join("fixtures/battles_gen");
        fs::create_dir_all(&input_root).unwrap();
        (root, input_root, output_root)
    }

    fn write_input(root: &Path, capture: &str, battle: &str) -> PathBuf {
        let input = root
            .join(capture)
            .join(battle)
            .join("StartDungeonReply.json");
        fs::create_dir_all(input.parent().unwrap()).unwrap();
        fs::write(&input, b"capture").unwrap();
        input
    }

    #[test]
    fn external_captures_sharing_a_battle_name_get_separate_outputs() {
        let (root, input_root, output_root) = output_test_paths("collision");
        let first = write_input(&root, "capture-a", "Battle1");
        let second = write_input(&root, "capture-b", "Battle1");
        let mut outputs = HashSet::new();

        assert_ne!(
            output_path(&input_root, &output_root, &first, &mut outputs).unwrap(),
            output_path(&input_root, &output_root, &second, &mut outputs).unwrap()
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn repeated_external_input_fails_loudly_in_any_case_on_windows() {
        let (root, input_root, output_root) = output_test_paths("case-collision");
        let first = write_input(&root, "capture-a", "Battle1");
        let second = root
            .join("CAPTURE-A")
            .join("battle1")
            .join("StartDungeonReply.json");
        let mut outputs = HashSet::new();
        output_path(&input_root, &output_root, &first, &mut outputs).unwrap();

        assert!(
            output_path(&input_root, &output_root, &second, &mut outputs)
                .unwrap_err()
                .to_string()
                .contains("multiple inputs map")
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn parent_traversal_cannot_escape_the_output_root() {
        let (root, input_root, output_root) = output_test_paths("parent-traversal");
        let input = write_input(&input_root, "", "Battle1");
        let traversing = input_root
            .join("..")
            .join("battles/Battle1/StartDungeonReply.json");
        let output =
            output_path(&input_root, &output_root, &traversing, &mut HashSet::new()).unwrap();

        assert!(output.starts_with(&output_root));
        assert_ne!(fs::canonicalize(input).unwrap(), output);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn external_input_does_not_require_the_fixture_root() {
        let root = std::env::temp_dir().join(format!(
            "enigma-start-preview-missing-root-{}",
            std::process::id()
        ));
        let input = write_input(&root, "capture", "Battle1");
        let output_root = root.join("generated");

        assert!(
            output_path(
                &root.join("missing-fixtures"),
                &output_root,
                &input,
                &mut HashSet::new(),
            )
            .unwrap()
            .starts_with(output_root)
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn activity_battle_folder_resolves_its_start_reply() {
        let root = std::env::temp_dir().join(format!(
            "enigma-start-preview-activity-{}",
            std::process::id()
        ));
        let battle = root.join("Activity/Battle1");
        let reply = battle.join("StartAct229BattleReply.json");
        fs::create_dir_all(&battle).unwrap();
        fs::write(&reply, b"capture").unwrap();

        assert_eq!(
            start_inputs(&root, vec!["Activity/Battle1".to_owned()]).unwrap(),
            vec![reply]
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn tower_start_reply_wrapper_echoes_request_metadata() {
        let root = std::env::temp_dir().join(format!(
            "enigma-start-preview-tower-wrapper-{}",
            std::process::id()
        ));
        let battle = root.join("Tower/Battle1");
        let reply = battle.join("StartTowerBattleReply.json");
        let request = battle.join("StartTowerBattleRequest.json");
        fs::create_dir_all(&battle).unwrap();
        fs::write(
            &request,
            r#"{"startDungeonRequest":{"fightGroup":{"heroList":["263620440"]}},"type":1,"towerId":0,"layerId":22,"difficulty":0,"talentPlanId":302}"#,
        )
        .unwrap();

        let wrapped = wrap_start_reply(
            &reply,
            &serde_json::json!({ "startDungeonReply": {} }),
            serde_json::json!({ "fight": {} }),
        );
        assert_eq!(
            wrapped,
            serde_json::json!({
                "startDungeonReply": { "fight": {} },
                "type": 1,
                "towerId": 0,
                "layerId": 22,
                "difficulty": 0,
                "talentPlanId": 302,
            })
        );

        fs::remove_file(&request).unwrap();
        let fallback = wrap_start_reply(
            &reply,
            &serde_json::json!({ "startDungeonReply": {} }),
            serde_json::json!({ "fight": {} }),
        );
        assert_eq!(
            fallback,
            serde_json::json!({ "startDungeonReply": { "fight": {} } })
        );
        fs::remove_dir_all(root).unwrap();
    }
}
