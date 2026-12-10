use crate::engine::{
    event::payload::{BattleEvent, HitEvent},
    fight::versions::FightVersion,
    manager::BattleManagers,
    skill::{
        buff_act::registry,
        subscriber::{self, BuffActSubscriber},
    },
};

pub(crate) fn eligible_hit<'event>(
    managers: &BattleManagers,
    event: &'event BattleEvent,
) -> Option<&'event HitEvent> {
    let BattleEvent::Hit(hit) = event else {
        return None;
    };
    let death = hit.defeat?;
    let transition = death.transition();
    (managers.fight_version() == FightVersion::V7
        && transition.source_uid == hit.source_uid
        && transition.target_uid == hit.target_uid
        && managers.hp.is_current_death(death))
    .then_some(hit)
}

pub(super) fn excluded_receipts(
    managers: &BattleManagers,
    event: &BattleEvent,
    owners: &[i64],
) -> Vec<BuffActSubscriber> {
    let Some(hit) = eligible_hit(managers, event) else {
        return Vec::new();
    };
    let target = hit.target_uid;
    if owners.contains(&target)
        || managers
            .terminal_outcome()
            .and_then(|outcome| outcome.winning_team())
            .is_none()
    {
        return Vec::new();
    }

    event
        .subscription_kinds()
        .flat_map(|kind| {
            subscriber::active_buffs_for_owners(managers, kind, &[target])
                .into_iter()
                .filter(move |subscriber| {
                    registry::defeating_hit_receipt(subscriber.key.definition, hit) == Some(kind)
                })
        })
        .collect()
}
