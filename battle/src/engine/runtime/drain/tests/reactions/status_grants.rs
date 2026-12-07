use super::*;

#[test]
fn status_applications_belong_to_the_innermost_unfinished_action() {
    use crate::engine::event::payload::{BuffChangeEvent, BuffExpiry};

    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let parent = vec![0];
    let child = vec![0, 0];
    let mut state = DrainState::default();
    state.open_action(parent.clone());
    state.open_action(child.clone());

    let record = |state: &mut DrainState, path: &[usize], target_uid| {
        let event = BattleEvent::BuffAdded(BuffChangeEvent {
            source_uid: 10,
            target_uid,
            buff_uid: 21,
            buff_id: 30980145,
            before_amount: 0,
            after_amount: 1,
            added_type_total: None,
            act_id: 0,
            act_value: 0,
            replaced_fixed_max_hp: None,
            replaced_buff_id: None,
            depleted_by: None,
            expiry: BuffExpiry::None,
        });
        if let Some(action_path) = state.innermost_open_action(path) {
            state.status_grants.record(action_path, &[event], catalog);
        }
    };
    record(&mut state, &[0, 1], -1);
    record(&mut state, &[0, 0, 1], -2);
    assert_eq!(state.status_grants.take(&child).unwrap().len(), 1);
    state.take_after_action_casts(&child);

    record(&mut state, &[0, 0, 2], -3);
    assert!(state.status_grants.take(&child).is_none());
    assert_eq!(state.status_grants.take(&parent).unwrap().len(), 1);
}
