use crate::engine::{
    entity::passive::PassiveSourceKind, fight::rules::ATTACKER_SIDE_UID, manager::BattleManagers,
    skill::target::TargetPool,
};

type SkillOwner = (i64, i32, PassiveSourceKind);

pub(super) fn additional_skill_owners(
    pool: &TargetPool,
    managers: &BattleManagers,
) -> Vec<SkillOwner> {
    virtual_owners(pool, managers)
        .chain(side_and_summon_owners(managers))
        .chain(assist_owners(pool))
        .collect()
}

pub(super) fn opening_skill_owners(
    pool: &TargetPool,
    managers: &BattleManagers,
) -> Vec<SkillOwner> {
    let (allied_assists, opposing_assists): (Vec<_>, Vec<_>) =
        assist_owners(pool).partition(|(owner_uid, _, _)| pool.source_is_attacker(*owner_uid));
    virtual_owners(pool, managers)
        .chain(allied_assists)
        .chain(side_and_summon_owners(managers))
        .chain(opposing_assists)
        .collect()
}

fn virtual_owners<'a>(
    pool: &'a TargetPool,
    managers: &'a BattleManagers,
) -> impl Iterator<Item = SkillOwner> + 'a {
    managers
        .entity
        .passive_overrides()
        .filter(move |(owner_uid, _)| {
            pool.entity(*owner_uid).is_none() && managers.hp.current(*owner_uid) > 0
        })
        .flat_map(|(owner_uid, passive_skills)| {
            passive_skills
                .iter()
                .map(move |&skill_id| (owner_uid, skill_id, PassiveSourceKind::Unknown))
        })
        .chain(
            managers
                .buff
                .passive_skill_links()
                .into_iter()
                .filter(move |link| pool.is_virtual_entity(link.owner_uid))
                .map(|link| (link.owner_uid, link.skill_id, PassiveSourceKind::Unknown)),
        )
}

fn side_and_summon_owners(managers: &BattleManagers) -> impl Iterator<Item = SkillOwner> {
    managers
        .battle_rule
        .owned_skills()
        .map(|(owner_uid, skill_id)| (owner_uid, skill_id, PassiveSourceKind::BattleRule))
        .chain(
            managers
                .player
                .tuning_passive()
                .map(|skill_id| (ATTACKER_SIDE_UID, skill_id, PassiveSourceKind::Tuning)),
        )
        .chain(
            managers
                .summon
                .skill_owners(|summoned_id| managers.catalog().summoned_unique_skills(summoned_id))
                .into_iter()
                .map(|(owner_uid, skill_id)| (owner_uid, skill_id, PassiveSourceKind::Unknown)),
        )
}

fn assist_owners(pool: &TargetPool) -> impl Iterator<Item = SkillOwner> {
    pool.assist_boss_skill_owners()
        .map(|(owner_uid, skill_id)| (owner_uid, skill_id, PassiveSourceKind::Unknown))
}
