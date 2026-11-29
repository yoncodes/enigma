use sonettobuf::CardInfo;

use crate::engine::{
    fight::rules::ATTACKER_SIDE_UID,
    manager::{card::CardManager, ex_point::ExPointKind},
    mechanic::card::CardMechanic,
    skill::effect::SkillEffectCatalog,
};

use super::{
    CandidateContext, card_selection_target_options, card_skill_is_blocked, target_options,
};

pub(super) struct Pick {
    pub(super) card_index: usize,
    pub(super) target_uid: i64,
}

pub(super) fn skill(card: &CardInfo, catalog: &SkillEffectCatalog) -> Option<i32> {
    let skill_id = card.skill_id?;
    (card.uid == Some(ATTACKER_SIDE_UID)
        && card.temp_card == Some(true)
        && catalog.issues(skill_id).is_empty()
        && catalog.delegated_ultimate_target(skill_id).is_some())
    .then_some(skill_id)
}

pub(super) fn pick(
    cards: &CardManager,
    context: CandidateContext<'_>,
    preferred_target: Option<i64>,
) -> Option<Pick> {
    let CandidateContext {
        managers,
        pool,
        catalog,
        determinism,
    } = context;
    cards.visible_cards().enumerate().find_map(|(index, card)| {
        let skill_id = skill(card, catalog)?;
        if !cards.can_use_card(card)
            || card_skill_is_blocked(managers, catalog, ATTACKER_SIDE_UID, skill_id)
            || CardMechanic.uses_action_point(card, ATTACKER_SIDE_UID, skill_id, managers, catalog)
        {
            return None;
        }
        let has_caster = target_options(
            ATTACKER_SIDE_UID,
            skill_id,
            None,
            managers,
            pool,
            catalog,
            determinism,
        )
        .into_iter()
        .any(|uid| pool.entity(uid).is_some_and(|ally| ally.ex_skill > 0));
        if !has_caster {
            return None;
        }
        let legal_targets = card_selection_target_options(
            ATTACKER_SIDE_UID,
            skill_id,
            preferred_target,
            managers,
            pool,
            catalog,
            determinism,
        );
        let allies = legal_targets
            .iter()
            .copied()
            .filter(|uid| pool.source_is_attacker(*uid));
        let common_moxie = allies
            .clone()
            .all(|uid| managers.ex_point.kind(uid) == ExPointKind::Common.as_wire());
        let target_uid = allies.min_by_key(|uid| {
            (
                preferred_target != Some(*uid),
                if common_moxie {
                    managers.ex_point.get(*uid)
                } else {
                    0
                },
            )
        })?;
        Some(Pick {
            card_index: index,
            target_uid,
        })
    })
}
