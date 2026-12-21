use super::*;

mod cards_and_opening;
mod casts_and_targets;
mod crits_and_resources;

fn card(uid: i64, skill_id: i32, temporary: bool) -> CardInfo {
    CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        temp_card: Some(temporary),
        ..Default::default()
    }
}
