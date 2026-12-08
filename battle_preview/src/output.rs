use std::{
    fs,
    path::{self, Path, PathBuf},
};

pub fn take_output_dir(args: &mut Vec<String>, default: PathBuf) -> anyhow::Result<PathBuf> {
    const FLAG: &str = "--output-dir";
    let Some(index) = args.iter().position(|arg| arg == FLAG) else {
        return Ok(default);
    };
    args.remove(index);
    anyhow::ensure!(
        !args.iter().any(|arg| arg == FLAG),
        "{FLAG} can only be provided once"
    );
    anyhow::ensure!(
        args.get(index)
            .is_some_and(|arg| !arg.is_empty() && !arg.starts_with("--")),
        "{FLAG} needs a directory"
    );
    Ok(path::absolute(args.remove(index))?)
}

pub fn reply_output_path(
    input_root: &Path,
    output_root: &Path,
    input: &Path,
) -> anyhow::Result<PathBuf> {
    output_path(input_root, output_root, input, None)
}

pub fn terminal_output_path(
    input_root: &Path,
    output_root: &Path,
    input: &Path,
) -> anyhow::Result<PathBuf> {
    output_path(input_root, output_root, input, Some("comparison.json"))
}

fn output_path(
    input_root: &Path,
    output_root: &Path,
    input: &Path,
    extension: Option<&str>,
) -> anyhow::Result<PathBuf> {
    let input = fs::canonicalize(input)?;
    let relative = fs::canonicalize(input_root)
        .ok()
        .and_then(|root| input.strip_prefix(root).ok().map(PathBuf::from));
    let mut output = match relative {
        Some(path) => output_root.join(path),
        None => super::external_output_path(output_root, &input),
    };
    if let Some(extension) = extension {
        output.set_extension(extension);
    }
    anyhow::ensure!(
        fs::canonicalize(&output).ok().as_ref() != Some(&input),
        "generated reply would overwrite capture {}",
        input.display()
    );
    Ok(output)
}
