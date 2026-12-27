use super::*;

mod buckets_and_cards;
mod duration_and_sync;
mod setup_ordering;

fn frame_contains_buff_act(
    frame: &crate::engine::runtime::record::SemanticFrame,
    opcode: i32,
) -> bool {
    if matches!(
        frame.owner,
        FrameOwner::BuffAct { key, .. } if key.opcode == opcode
    ) {
        return true;
    }
    frame.items.iter().any(|item| match item {
        FrameItem::Child(child) => frame_contains_buff_act(child, opcode),
        FrameItem::Change(_) | FrameItem::Cue(_) => false,
    })
}
