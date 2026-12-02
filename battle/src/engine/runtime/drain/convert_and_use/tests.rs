use sonettobuf::{
    CardExtraInfo, CardInfo, EquipRecord, Fight, FightEntityInfo, FightTeam, HeroAttribute,
};

use crate::engine::{
    manager::card::{CardCommand, CardSetup},
    runtime::{drain::run_action, record::FrameItem},
    skill::{behavior, effect::ParsedSkillEffect},
};

use super::*;

#[test]
fn ultimate_converts_matching_ranks_and_uses_each_card_until_terminal() {
    crate::test_support::init_config();
    let ultimate = 30770131;
    let psychube = 432611;
    let entity = |uid, position, hp, attack| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        battle_id: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                skill_group1: vec![100, 101],
                skill_group2: vec![200, 201],
                ex_skill: Some(ultimate),
                ex_point: Some(5),
                ex_point_max: Some(5),
                passive_skill: vec![psychube],
                equips: vec![EquipRecord {
                    equip_id: Some(1526),
                    refine_lv: Some(1),
                    ..Default::default()
                }],
                ..entity(10, 1, 1_000, 200)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 100, 0), entity(-2, 2, 100, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let card = |uid, skill| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: vec![card(20, 201), card(10, 101), card(10, 201), card(10, 100)],
            draw_pile: Vec::new(),
            deck_num: 0,
        }))
        .unwrap();
    let mut catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [ultimate, psychube], []);
    assert!(behavior::is_slot_supported(
        &catalog.get(ultimate).unwrap().slots[3]
    ));
    catalog.insert(ParsedSkillEffect {
        skill_id: 101,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(101, 1_000);
    catalog.insert_logic_target(101, 1);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: ultimate,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(-1);

    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                battle_id: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        invocation,
    )
    .unwrap();

    assert!(managers.terminal_outcome().is_some());
    assert_eq!(managers.card.hand(), &[card(20, 201), card(10, 100)]);
    let children = result.frames[0].items.iter().filter_map(|item| match item {
        FrameItem::Child(frame) => Some(frame.as_ref()),
        _ => None,
    });
    let mut changes = Vec::new();
    let mut casts = Vec::new();
    let mut psychube_armed = false;
    for child in children {
        if matches!(child.owner, FrameOwner::Skill { skill_id, .. } if skill_id == psychube) {
            psychube_armed |= child.items.iter().any(|item| {
                matches!(item, FrameItem::Change(change)
                    if matches!(change.as_ref(), BattleChange::Buff(changes)
                        if changes.change.added.as_ref()
                            .is_some_and(|added| added.buff.buff_id == Some(432621))))
            });
        }
        if let FrameOwner::Skill {
            skill_id: 101,
            target_uid,
            ..
        } = child.owner
        {
            casts.push(target_uid.unwrap());
        }
        for item in &child.items {
            if let FrameItem::Change(change) = item
                && let BattleChange::ConvertedCards(change) = change.as_ref()
            {
                assert!(psychube_armed);
                changes.push(change.clone());
            }
        }
    }
    assert_eq!(casts, [-1, -2]);
    assert_eq!(
        changes,
        [
            Change::Started { owner_uid: 10 },
            Change::Converted {
                card: Box::new(CardInfo {
                    extra_infos: vec![CardExtraInfo {
                        key: Some(1),
                        values: vec!["bfsg_not_compose".to_owned()],
                    }],
                    ..card(10, 101)
                }),
                index: 2,
                team_type: 1
            },
            Change::Used {
                owner_uid: 10,
                index: 1,
                team_type: 1
            },
            Change::Used {
                owner_uid: 10,
                index: 1,
                team_type: 1
            },
            Change::Finished { owner_uid: 10 },
        ]
    );
}
