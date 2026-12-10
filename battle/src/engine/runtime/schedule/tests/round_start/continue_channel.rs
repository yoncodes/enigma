use super::*;
use crate::engine::runtime::record::SemanticFrame;

#[test]
fn lofty_ambitions_casts_its_round_start_follow_up_and_stays_active() {
    init_config();
    let entity = |uid, team_type, model_id| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team_type),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let owner = FightEntityInfo {
        passive_skill: vec![31370152],
        buffs: vec![
            BuffInfo {
                uid: Some(20),
                buff_id: Some(31370133),
                from_uid: Some(10),
                duration: Some(3),
                ..Default::default()
            },
            BuffInfo {
                uid: Some(21),
                buff_id: Some(31370154),
                from_uid: Some(10),
                layer: Some(2),
                ..Default::default()
            },
        ],
        ..entity(10, 1, 3137)
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000), entity(-2, 2, 1001)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let (round, _) = run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        1,
    )
    .unwrap();

    let hit = [-1, -2]
        .into_iter()
        .filter(|&uid| managers.hp.current(uid) < 100_000)
        .collect::<Vec<_>>();
    assert_eq!(hit.len(), 1);
    assert_eq!(
        round
            .frames
            .iter()
            .map(|frame| casts(frame, hit[0]))
            .sum::<usize>(),
        1
    );
    assert!(managers.buff.has_buff_id(10, 31370133));
    assert_eq!(
        managers
            .buff
            .active_for(10)
            .find(|buff| buff.buff_id == Some(31370153))
            .and_then(|buff| buff.duration),
        Some(1)
    );
    assert!(!managers.buff.has_buff_id(10, 31370154));

    run_round_start_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 3,
            ..Default::default()
        },
        1,
    )
    .unwrap();

    assert!(!managers.buff.has_buff_id(10, 31370153));
}

fn casts(frame: &SemanticFrame, target: i64) -> usize {
    let mut count = 0;
    for item in &frame.items {
        let FrameItem::Child(child) = item else {
            continue;
        };
        if matches!(
            frame.owner,
            FrameOwner::BuffAct {
                buff_id: 31370133,
                ..
            }
        ) && matches!(
            child.owner,
            FrameOwner::Skill {
                source_uid: 10,
                skill_id: 31370142,
                card_index: 0,
                target_uid: Some(uid),
            } if uid == target
        ) {
            count += 1;
        }
        count += casts(child, target);
    }
    count
}
