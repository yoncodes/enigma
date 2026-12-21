use super::*;

mod ai_cleanup;
mod enemy_ai;
mod hand_and_redeal;
mod play_and_queue;

fn card(uid: i64, skill_id: i32) -> CardInfo {
    CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    }
}
