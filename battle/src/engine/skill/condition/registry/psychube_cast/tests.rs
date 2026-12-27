use super::*;
use crate::engine::skill::effect::SkillEffectCatalog;

const USE_SKILL_EFFECT_TAG: DefinitionKey = DefinitionKey::new(34210, "UseSkillEffectTag");

#[test]
fn attack_psychube_timing_requires_the_cast_condition_keys() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_roots(db, [432611], []);
    let mut slot = catalog.get(432611).unwrap().slots[1].clone();
    assert_eq!(
        resolve(
            PassiveSourceKind::Psychube,
            Some(&slot),
            USE_SKILL_EFFECT_TAG
        ),
        ReactionTiming::AfterHitSkills
    );
    slot.conditions =
        crate::engine::skill::condition::parse_conditions(db, "19210#9050&500203#1&34210#1#2");
    assert_eq!(
        resolve(
            PassiveSourceKind::Psychube,
            Some(&slot),
            USE_SKILL_EFFECT_TAG
        ),
        ReactionTiming::AfterSkill
    );
}

#[test]
fn channel_psychube_self_grants_run_in_their_published_phase() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    for skill_id in 435011..=435015 {
        let slot = &catalog.get(skill_id).unwrap().slots[0];
        assert_eq!(
            resolve(
                PassiveSourceKind::Psychube,
                Some(slot),
                USE_SKILL_EFFECT_TAG
            ),
            ReactionTiming::Immediate
        );
    }
    let channel = &catalog.get(435011).unwrap().slots[0];
    assert_eq!(
        resolve(
            PassiveSourceKind::BattleRule,
            Some(channel),
            USE_SKILL_EFFECT_TAG
        ),
        ReactionTiming::AfterSkill
    );
    for skill_id in [435911, 91110110] {
        let slot = &catalog.get(skill_id).unwrap().slots[0];
        assert_eq!(
            resolve(
                PassiveSourceKind::Psychube,
                Some(slot),
                USE_SKILL_EFFECT_TAG
            ),
            ReactionTiming::AfterSkill
        );
    }
}

#[test]
fn buff_and_debuff_incantation_psychube_reactions_run_before_ally_cast_observers() {
    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    for (skill_id, slot_index) in (433211..=433215)
        .map(|skill_id| (skill_id, 1))
        .chain((430811..=430815).flat_map(|skill_id| [(skill_id, 0), (skill_id, 1)]))
        .chain((431111..=431115).map(|skill_id| (skill_id, 0)))
        .chain([(432511, 0), (432511, 1), (431511, 1)])
    {
        let slot = &catalog.get(skill_id).unwrap().slots[slot_index];
        assert_eq!(
            resolve(
                PassiveSourceKind::Psychube,
                Some(slot),
                USE_SKILL_EFFECT_TAG
            ),
            ReactionTiming::AfterHitSkills
        );
        assert_eq!(
            resolve(
                PassiveSourceKind::BattleRule,
                Some(slot),
                USE_SKILL_EFFECT_TAG
            ),
            ReactionTiming::AfterSkill
        );
    }

    let mut slot = catalog.get(431511).unwrap().slots[1].clone();
    slot.conditions = crate::engine::skill::condition::parse_conditions(
        config::configs::get(),
        "34210#3!&34212#4",
    );
    assert_eq!(
        resolve(
            PassiveSourceKind::Psychube,
            Some(&slot),
            USE_SKILL_EFFECT_TAG
        ),
        ReactionTiming::AfterSkill
    );
}
