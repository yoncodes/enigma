use crate::engine::skill::effect::SkillEffectCatalog;

use super::*;

#[test]
fn enemy_buff_family_observer_targets_the_owner_for_an_authored_self_grant() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30770141, 91220033], []);
    let effect = catalog.get(30770141).unwrap();
    let slot = &effect.slots[1];
    let reward = find_key(10, "BuffIdAdd").unwrap().reaction_frame_target;
    assert_eq!(reward.for_slot(Some(slot)), ReactionFrameTarget::Owner);

    let mut opponent_grant = slot.clone();
    opponent_grant.target = slot.condition_target.clone();
    assert_eq!(
        reward.for_slot(Some(&opponent_grant)),
        ReactionFrameTarget::Counterparty
    );

    let mut self_observer = slot.clone();
    self_observer.condition_target = slot.target.clone();
    assert_eq!(
        reward.for_slot(Some(&self_observer)),
        ReactionFrameTarget::Counterparty
    );

    let burn_observer = &catalog.get(91220033).unwrap().slots[0];
    assert_eq!(
        reward.for_slot(Some(burn_observer)),
        ReactionFrameTarget::Counterparty
    );

    let critical = find_key(572212, "PerTeamEntityCritical")
        .unwrap()
        .reaction_frame_target;
    assert_eq!(
        critical.for_slot(Some(&effect.slots[0])),
        ReactionFrameTarget::CausingFrame
    );
}

#[test]
fn after_damage_self_origin_damage_preserves_the_causing_aim() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [116385681], []);
    let slot = &catalog.get(116385681).unwrap().slots[0];
    let target = find_key(502208, "ActiveUseSkill")
        .unwrap()
        .reaction_frame_target;
    assert_eq!(
        target.for_slot(Some(slot)),
        ReactionFrameTarget::CausingFrame
    );

    let mut other_recipient = slot.clone();
    other_recipient.target.code = ALL_ENEMIES_TARGET_CODE;
    assert_eq!(
        target.for_slot(Some(&other_recipient)),
        ReactionFrameTarget::Counterparty
    );
}
