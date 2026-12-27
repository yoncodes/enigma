use battle::tooling::replay::FightWireSchema;

pub fn take_wire_schema(args: &mut Vec<String>) -> anyhow::Result<FightWireSchema> {
    const FLAG: &str = "--wire-schema";
    let Some(index) = args.iter().position(|arg| arg == FLAG) else {
        return Ok(FightWireSchema::default());
    };
    args.remove(index);
    anyhow::ensure!(
        args.get(index).is_some_and(|arg| !arg.starts_with("--")),
        "{FLAG} needs the original fight's schema: legacy, 3.9.0, or 4.0.0"
    );
    let schema = args.remove(index);
    anyhow::ensure!(
        !args.iter().any(|arg| arg == FLAG),
        "{FLAG} can only be provided once"
    );
    match schema.as_str() {
        "legacy" => Ok(FightWireSchema::Legacy),
        "3.9.0" => Ok(FightWireSchema::V3_9),
        "4.0.0" => Ok(FightWireSchema::V4_0),
        _ => anyhow::bail!("unsupported fight wire schema {schema}; use legacy, 3.9.0, or 4.0.0"),
    }
}
