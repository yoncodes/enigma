use super::*;
use crate::engine::runtime::record::FrameItem;

#[test]
fn a_played_attack_casts_once_per_stock_layer_under_the_same_action() {
    crate::test_support::init_config();
    let stock = 31473004;
    let passive = 31473161;
    let child = 31473162;
    let attack = 31470111;
    let entity = |uid, hp, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![BuffInfo {
                    buff_id: Some(stock),
                    uid: Some(50),
                    from_uid: Some(10),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..entity(10, 100_000, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 3_000, 1),
                entity(-2, 50_000, 2),
                entity(-3, 100_000, 3),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [attack], [stock]);
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    assert_eq!(managers.buff.buff_id_amount(10, stock), 2);
    let request = SkillRequest {
        source_uid: 10,
        skill_id: attack,
    };
    let result = run_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        [],
        None,
        SkillInvocation {
            card_index: 1,
            mode: SkillExecutionMode::Active,
            target: SkillTarget::Explicit(-1),
            ..request.into()
        },
    )
    .unwrap();
    let parent = result
        .frames
        .iter()
        .find(
            |frame| matches!(frame.owner, FrameOwner::Skill { skill_id, .. } if skill_id == attack),
        )
        .unwrap();
    let siblings = parent
        .items
        .iter()
        .filter_map(|item| match item {
            FrameItem::Child(frame)
                if matches!(frame.owner,
                    FrameOwner::Skill { source_uid: 10, skill_id, target_uid: Some(-1), .. }
                    if skill_id == passive
                ) =>
            {
                Some(frame)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(siblings.len(), 2);
    let child_aims = siblings
        .into_iter()
        .flat_map(|sibling| &sibling.items)
        .filter_map(|item| match item {
            FrameItem::Child(frame) => match frame.owner {
                FrameOwner::Skill {
                    source_uid: 10,
                    skill_id,
                    target_uid,
                    ..
                } if skill_id == child => target_uid,
                _ => None,
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(child_aims, [-1, -3]);
    assert_eq!(managers.hp.current(-1), 0);
    assert!(managers.hp.current(-3) < 100_000);
    let completions = result.events.iter().filter(
        |event| matches!(event, BattleEvent::AllyAction(action) if action.skill_id == child),
    );
    assert_eq!(completions.count(), 2);
    assert_eq!(managers.buff.buff_id_amount(10, stock), 0);
}
