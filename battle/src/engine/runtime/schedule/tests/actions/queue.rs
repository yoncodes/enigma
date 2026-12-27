use super::*;

mod commit_and_precast;
mod moves_and_channels;
mod rank_by_tag;
mod targeting_and_terminal;

fn queue_from_played(
    managers: &BattleManagers,
    team: i32,
    emitter_uid: i64,
) -> crate::engine::round::command::PlayerActionQueue {
    crate::engine::round::command::PlayerActionQueue {
        team,
        emitter_uid,
        actions: managers
            .card
            .played()
            .iter()
            .map(|played| {
                let mut card = played.card.clone();
                card.skill_id = Some(played.skill_id);
                crate::engine::round::command::PlayerQueuedAction::Card(Box::new(card))
            })
            .collect(),
    }
}
