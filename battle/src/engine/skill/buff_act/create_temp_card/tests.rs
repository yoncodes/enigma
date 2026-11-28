use crate::engine::{
    manager::{
        BattleManagers,
        card::{CARD_PLAY_ORIGIN, CardCommand},
    },
    runtime::{
        change::BattleChange,
        determinism::RoundDeterminism,
        drain,
        record::{FrameItem, FrameOwner, SemanticFrame},
    },
    skill::{
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool},
    },
};
use sonettobuf::{BuffInfo, CardInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

fn fight_with_preparation(instances: &[i64]) -> Fight {
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3077),
                team_type: Some(1),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    ..Default::default()
                }),
                skill_group1: vec![30770114, 30770115, 30770116],
                buffs: instances
                    .iter()
                    .map(|&uid| BuffInfo {
                        uid: Some(uid),
                        buff_id: Some(30770122),
                        from_uid: Some(10),
                        duration: Some(1),
                        layer: Some(1),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn round_start(fight: &Fight, managers: &mut BattleManagers) -> drain::DrainResult {
    let pool = TargetPool::from_fight(fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), fight);
    drain::run_round_start_card_event(
        managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[10],
    )
    .unwrap()
}

fn instances(frames: &[SemanticFrame]) -> impl Iterator<Item = (&SemanticFrame, i64)> {
    frames[0].items.iter().filter_map(|item| {
        let FrameItem::Child(frame) = item else {
            return None;
        };
        match frame.owner {
            FrameOwner::BuffInstance { buff_uid, .. } => Some((frame.as_ref(), buff_uid)),
            _ => None,
        }
    })
}

#[test]
fn missing_practicability_settles_after_rehabilitation_in_one_instance_frame() {
    crate::test_support::init_config();
    let fight = fight_with_preparation(&[11]);
    let mut managers = BattleManagers::seeded(&fight);
    let result = round_start(&fight, &mut managers);
    let frames: Vec<_> = instances(&result.frames).collect();
    let [(frame, 11)] = frames.as_slice() else {
        panic!("expected one Preparation frame");
    };
    let added: Vec<_> = frame
        .items
        .iter()
        .filter_map(|item| {
            let FrameItem::Change(change) = item else {
                return None;
            };
            match change.as_ref() {
                BattleChange::Card(cards) => cards.added.clone(),
                _ => None,
            }
        })
        .collect();
    assert_eq!(added, managers.card.hand());
    assert_eq!(
        added
            .iter()
            .map(|card| (card.uid, card.skill_id, card.temp_card))
            .collect::<Vec<_>>(),
        [
            (Some(10), Some(30770114), Some(true)),
            (Some(10), Some(30770124), Some(true)),
        ]
    );
}

#[test]
fn next_round_precast_composes_two_preparation_instances() {
    crate::test_support::init_config();
    let fight = fight_with_preparation(&[11, 12]);
    let mut managers = BattleManagers::seeded(&fight);
    managers.card.add_to_hand(CardInfo {
        uid: Some(10),
        skill_id: Some(30770125),
        ..Default::default()
    });
    let result = round_start(&fight, &mut managers);
    let instance_uids: Vec<_> = instances(&result.frames)
        .map(|(_, buff_uid)| buff_uid)
        .collect();
    assert_eq!(instance_uids, [11, 12]);

    let [_, precast] = managers.card.hand() else {
        panic!("expected one composed card");
    };
    assert_eq!(precast.uid, Some(10));
    assert_eq!(precast.hero_id, Some(3077));
    assert_eq!(precast.skill_id, Some(30770115));
    assert_eq!(precast.temp_card, Some(false));
    assert_eq!(managers.buff.buff_id_amount(10, 30770122), 0);
    let expected = managers.card.hand().to_vec();
    managers.begin_round();
    let expired = managers
        .execute_card(CardCommand::ExpireTemporary {
            origin: CARD_PLAY_ORIGIN,
        })
        .unwrap();
    assert!(expired.expired_indices.is_empty());
    assert_eq!(managers.card.hand(), expected);
}
