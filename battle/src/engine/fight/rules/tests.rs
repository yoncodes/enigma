use super::*;

#[test]
fn explicit_catalog_preserves_rule_side_and_order() {
    crate::test_support::init_config();
    let fight = Fight {
        battle_id: Some(9_000_303),
        ..Default::default()
    };
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    let rules = catalog.battle_rules(&fight);

    assert_eq!(configured(&fight), rules);
    assert_eq!(
        rules
            .iter()
            .map(|rule| (rule.side, rule.rule_id, rule.skill_id, rule.rule_type))
            .collect::<Vec<_>>(),
        vec![
            (
                BattleRuleSide::Defender,
                370_003_003,
                370_003_003,
                AdditionRuleType::Skill
            ),
            (
                BattleRuleSide::Attacker,
                22_301_961,
                22_301_961,
                AdditionRuleType::Skill
            ),
            (
                BattleRuleSide::Attacker,
                90_120_002,
                90_120_002,
                AdditionRuleType::Skill
            ),
            (
                BattleRuleSide::Defender,
                22_301_962,
                22_301_962,
                AdditionRuleType::Skill
            ),
            (
                BattleRuleSide::Defender,
                370_003_013,
                370_003_013,
                AdditionRuleType::Skill
            ),
        ]
    );
}

#[test]
fn act229_custom_data_select_skills_resolve_side_and_rule_type_and_preload() {
    crate::test_support::init_config();
    let db = crate::test_support::game_data();
    let fight = Fight {
        custom_data: vec![sonettobuf::CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Act229 as i32),
            data: Some(r#"{"selectSkillIds":[1006,1010,1012,1005],"ruleMap":{}}"#.to_owned()),
        }],
        ..Default::default()
    };
    let catalog = crate::catalog::BattleCatalog::new(db);
    let rules = catalog.battle_rules(&fight);

    assert_eq!(
        rules
            .iter()
            .map(|rule| (rule.side, rule.rule_id, rule.skill_id, rule.rule_type))
            .collect::<Vec<_>>(),
        vec![
            (
                BattleRuleSide::Attacker,
                1006,
                116_390_001,
                AdditionRuleType::FightSkill
            ),
            (
                BattleRuleSide::Attacker,
                1010,
                116_400_001,
                AdditionRuleType::FightSkill
            ),
            (
                BattleRuleSide::Attacker,
                1012,
                116_400_003,
                AdditionRuleType::Skill
            ),
            (
                BattleRuleSide::Defender,
                1005,
                116_390_004,
                AdditionRuleType::Skill
            ),
        ]
    );

    let skill_catalog = crate::engine::skill::effect::SkillEffectCatalog::from_fight(db, &fight);
    assert!(skill_catalog.get(116_390_001).is_some());
    assert!(skill_catalog.get(116_400_001).is_some());
    assert!(skill_catalog.get(116_400_003).is_some());
    assert!(skill_catalog.get(116_390_004).is_some());
}
