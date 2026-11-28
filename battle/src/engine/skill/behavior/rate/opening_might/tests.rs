use super::*;
use crate::engine::skill::{condition::parse_conditions, effect::SkillEffectCatalog};

#[test]
fn opening_might_requires_authored_self_selectors_and_positive_condition() {
    crate::test_support::init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_game_db(db);
    let configured = &catalog.get(31470152).unwrap().slots[0];
    assert!(is_self_opening(configured));

    let mut inherited = configured.clone();
    inherited.target_from_condition = true;
    assert!(!is_self_opening(&inherited));

    let mut negated = configured.clone();
    negated.conditions = parse_conditions(db, "201!");
    assert!(matches!(
        negated.conditions[0].kind,
        ParsedConditionKind::Not(_)
    ));
    assert!(!is_self_opening(&negated));
}
