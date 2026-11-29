use crate::engine::{
    fight::versions::FightVersion,
    runtime::determinism::RoundDeterminism,
    skill::{effect::SkillEffectCatalog, target::resolve::uses_ally_aim_roll},
};

use super::{Candidate, CandidateContext, card_selection_target_options};

#[derive(Debug, Clone, Copy)]
pub struct ObservedAllyAim {
    pub play_index: usize,
    pub hand_index: usize,
    pub source_uid: i64,
    pub skill_id: i32,
    pub aim_uid: i64,
}

pub(crate) fn uses_roll(version: FightVersion, catalog: &SkillEffectCatalog, skill: i32) -> bool {
    version == FightVersion::V7 && uses_ally_aim_roll(catalog.logic_request(skill))
}

pub(super) fn pick(
    candidate: &Candidate,
    context: CandidateContext<'_>,
    preferred: Option<i64>,
    play_index: usize,
    observed: &[ObservedAllyAim],
    rng: &mut RoundDeterminism,
) -> Option<i64> {
    let CandidateContext {
        managers,
        pool,
        catalog,
        determinism,
    } = context;
    let source = candidate.source_uid;
    let skill = candidate.skill_id;
    if !uses_roll(managers.fight_version(), catalog, skill) {
        return None;
    }

    let allies: Vec<_> = card_selection_target_options(
        source,
        skill,
        preferred,
        managers,
        pool,
        catalog,
        determinism,
    )
    .into_iter()
    .filter(|uid| {
        pool.team_type(*uid) == pool.team_type(source)
            && !pool.is_reserve(*uid)
            && pool
                .entity(*uid)
                .is_some_and(|entity| entity.current_hp > 0)
    })
    .collect();
    if let Some(uid) = preferred.filter(|uid| allies.contains(uid)) {
        return Some(uid);
    }
    let rolled = *allies.get(rng.card_random_index(allies.len())?)?;
    Some(
        observed
            .iter()
            .find(|aim| {
                aim.play_index == play_index
                    && aim.hand_index == candidate.card_index
                    && aim.source_uid == source
                    && aim.skill_id == skill
                    && allies.contains(&aim.aim_uid)
            })
            .map_or(rolled, |aim| aim.aim_uid),
    )
}
