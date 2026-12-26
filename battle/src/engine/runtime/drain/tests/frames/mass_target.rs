use super::*;

fn debuff_order(card_index: i32) -> Vec<i64> {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1), entity(-2), entity(-3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![300401]),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.card_index = card_index;
    invocation.target = crate::engine::skill::action::SkillTarget::Explicit(-2);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        Default::default(),
    )
    .unwrap();
    result
        .frames
        .iter()
        .flat_map(|frame| frame.items.iter())
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                crate::engine::runtime::change::BattleChange::Buff(changes) => {
                    changes.change.added.as_ref().map(|added| added.target_uid)
                }
                _ => None,
            },
            _ => None,
        })
        .collect()
}

#[test]
fn played_mass_debuff_card_starts_with_the_selected_enemy() {
    assert_eq!(debuff_order(1), [-2, -1, -3]);
    assert_eq!(debuff_order(0), [-1, -2, -3]);
}

#[test]
fn played_mass_debuff_card_does_not_promote_special_lane_enemy() {
    crate::test_support::init_config();
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(100),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1), entity(-2, 2), entity(-3, 3)],
            sp_entitys: vec![entity(-6, 6)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![300401]),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.card_index = 1;
    invocation.target = crate::engine::skill::action::SkillTarget::Explicit(-6);
    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        Default::default(),
    )
    .unwrap();
    let order = result
        .frames
        .iter()
        .flat_map(|frame| frame.items.iter())
        .filter_map(|item| match item {
            FrameItem::Change(change) => match change.as_ref() {
                crate::engine::runtime::change::BattleChange::Buff(changes) => {
                    changes.change.added.as_ref().map(|added| added.target_uid)
                }
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(order, [-1, -2, -3, -6]);
}

#[test]
fn played_mass_debuff_card_uses_registration_order_after_reserve_promotion() {
    crate::test_support::init_config();
    let entity = |uid, position, hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 0), entity(-2, 2, 100), entity(-3, 3, 100)],
            sub_entitys: vec![entity(-7, -1, 100)],
            sp_entitys: vec![entity(-6, 6, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id: 100,
        slots: vec![SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![300401]),
            TargetRequest {
                code: 202,
                raw: Vec::new(),
            },
        )],
    });
    let mut managers = BattleManagers::seeded(&fight);
    let promotions = managers.entity.promote_reserves(&managers.hp);
    assert_eq!(promotions.len(), 1);
    let pool = TargetPool::from_fight(&fight).runtime_view(&managers);

    let run = |managers: &mut BattleManagers, card_index| {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 100,
        }
        .into();
        invocation.card_index = card_index;
        invocation.target = crate::engine::skill::action::SkillTarget::Explicit(-6);
        let result = run_skill(
            managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            invocation,
            Default::default(),
        )
        .unwrap();
        result
            .frames
            .iter()
            .flat_map(|frame| frame.items.iter())
            .filter_map(|item| match item {
                FrameItem::Change(change) => match change.as_ref() {
                    crate::engine::runtime::change::BattleChange::Buff(changes) => {
                        changes.change.added.as_ref().map(|added| added.target_uid)
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    // Played non-attack mass card targeting sp_entitys (-6) uses registration order:
    // main (-2, -3), then opening sp_entitys (-6), then promoted reserve (-7).
    assert_eq!(run(&mut managers.clone(), 1), [-2, -3, -6, -7]);
    // Non-card / reactive resolution keeps field/position order (-7 replaced -1 at pos 1).
    assert_eq!(run(&mut managers, 0), [-7, -2, -3, -6]);
}
