use std::sync::OnceLock;

/// Selects one independently traceable battle-engine subsystem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TraceArea {
    Auto,
    Damage,
    Drain,
    Gauge,
    Conduit,
    Skill,
    Target,
    Buff,
    Condition,
    Event,
    Toughness,
}

#[derive(Debug, Default)]
struct TraceFlags {
    all: bool,
    auto: bool,
    damage: bool,
    drain: bool,
    gauge: bool,
    conduit: bool,
    skill: bool,
    target: bool,
    buff: bool,
    condition: bool,
    event: bool,
    toughness: bool,
}

/// Returns whether diagnostics are enabled for one source-owned subsystem.
///
/// `ENIGMA_BATTLE_TRACE` accepts a comma-separated list such as
/// `damage,skill,target` or `all`.
pub fn enabled(area: TraceArea) -> bool {
    static FLAGS: OnceLock<TraceFlags> = OnceLock::new();
    let flags = FLAGS.get_or_init(TraceFlags::from_environment);
    flags.all
        || match area {
            TraceArea::Auto => flags.auto,
            TraceArea::Damage => flags.damage,
            TraceArea::Drain => flags.drain,
            TraceArea::Gauge => flags.gauge,
            TraceArea::Conduit => flags.conduit,
            TraceArea::Skill => flags.skill,
            TraceArea::Target => flags.target,
            TraceArea::Buff => flags.buff,
            TraceArea::Condition => flags.condition,
            TraceArea::Event => flags.event,
            TraceArea::Toughness => flags.toughness,
        }
}

impl TraceFlags {
    fn from_environment() -> Self {
        Self::parse(&std::env::var("ENIGMA_BATTLE_TRACE").unwrap_or_default())
    }

    fn parse(value: &str) -> Self {
        let mut flags = Self::default();
        for name in value.split(',').map(str::trim) {
            match name.to_ascii_lowercase().as_str() {
                "all" => flags.all = true,
                "auto" => flags.auto = true,
                "damage" => flags.damage = true,
                "drain" => flags.drain = true,
                "gauge" => flags.gauge = true,
                "conduit" => flags.conduit = true,
                "skill" => flags.skill = true,
                "target" | "targets" => flags.target = true,
                "buff" | "buffs" => flags.buff = true,
                "condition" | "conditions" => flags.condition = true,
                "event" | "events" => flags.event = true,
                "toughness" => flags.toughness = true,
                "" => {}
                _ => {}
            }
        }
        flags
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn trace_flags_select_independent_source_areas() {
        let flags = TraceFlags::parse("damage, target,BUFF,conditions,events");

        assert!(flags.damage);
        assert!(flags.target);
        assert!(flags.buff);
        assert!(flags.condition);
        assert!(flags.event);
        assert!(!flags.drain);
        assert!(!flags.auto);
        assert!(TraceFlags::parse("auto").auto);
        assert!(!flags.all);
    }
}
