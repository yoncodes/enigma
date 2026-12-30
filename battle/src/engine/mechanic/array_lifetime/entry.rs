use crate::engine::{
    fight::versions::FightVersion,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrantChild, array::ArrayBuffOwner},
        entity::RosterLane,
    },
};

pub(crate) fn grants(managers: &BattleManagers, target_uid: i64) -> Vec<BuffCommand> {
    if managers.fight_version() != FightVersion::V7
        || managers.hp.current(target_uid) <= 0
        || !matches!(
            managers.entity.roster_lane(target_uid),
            Some(RosterLane::Main | RosterLane::Special)
        )
    {
        return Vec::new();
    }
    let Some(team) = managers.entity.team_type(target_uid) else {
        return Vec::new();
    };
    let catalog = managers.catalog();
    let Some(field) = managers.field.states().find(|field| {
        field.team != team
            && !managers.field.is_replacing(field.team)
            && super::is_managed(*field, catalog)
    }) else {
        return Vec::new();
    };
    let Some(definition) = catalog.magic_circle(field.definition.field_id) else {
        return Vec::new();
    };
    let owner = ArrayBuffOwner {
        team: field.team,
        field_id: field.definition.field_id,
        caster_uid: field.owner_uid,
    };
    definition
        .enemy_buffs
        .into_iter()
        .filter(|&buff_id| {
            !managers.buff.array_buff_uids(owner).any(|(uid, buff_uid)| {
                uid == target_uid
                    && managers
                        .buff
                        .snapshot(uid, buff_uid)
                        .is_some_and(|buff| buff.buff_id == Some(buff_id))
            })
        })
        .map(|buff_id| BuffCommand::GrantArray {
            grant: BuffGrantChild {
                origin: field.origin,
                source_uid: field.owner_uid,
                target_uid,
                buff_id,
                amount: None,
                params: None,
                act_info: None,
            },
            owner,
        })
        .collect()
}
