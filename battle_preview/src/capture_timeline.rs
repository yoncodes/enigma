use std::path::Path;

pub struct TimelinePacket<'a> {
    pub command: &'a str,
    pub sequence: u32,
}

pub fn capture_timeline_packet(path: &Path) -> Option<TimelinePacket<'_>> {
    let mut parts = path.file_stem()?.to_str()?.splitn(5, '_');
    let first = parts.next()?;
    let second = parts.next()?;
    let (sequence, command) = match parts.next() {
        None if first.len() == 6 => (first, second),
        Some(millis) if [first, second, millis].into_iter().all(digits) => {
            (parts.next()?, parts.next()?)
        }
        _ => return None,
    };
    if command.is_empty() || !digits(sequence) {
        return None;
    }
    Some(TimelinePacket {
        command,
        sequence: sequence.parse().ok()?,
    })
}

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit())
}
