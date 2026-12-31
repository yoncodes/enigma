use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        card::{CardCommand, QueuedCardRankUp},
    },
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub const COLOR_NONE: i32 = 0;
pub const COLOR_BLUE: i32 = 1;
pub const COLOR_RED: i32 = 2;
pub const COLOR_BOTH: i32 = 3;

pub fn parse(raw_args: &[String]) -> Option<Vec<i32>> {
    let [area_raw, rank_raw, duration_raw, buff_types_raw] = raw_args else {
        return None;
    };
    let area_size: i32 = area_raw.trim().parse().ok()?;
    let right_rank_up: i32 = rank_raw.trim().parse().ok()?;
    let left_duration_up: i32 = duration_raw.trim().parse().ok()?;
    if area_size < 0 || right_rank_up < 0 || left_duration_up < 0 {
        return None;
    }
    let mut values = vec![area_size, right_rank_up, left_duration_up];
    for token in buff_types_raw.split(',') {
        let buff_type: i32 = token.trim().parse().ok()?;
        if buff_type < 0 {
            return None;
        }
        values.push(buff_type);
    }
    (values.len() >= 4).then_some(values)
}

pub fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [area_size, right_rank_up, left_duration_up, rest @ ..]
            if *area_size >= 0
                && *right_rank_up >= 0
                && *left_duration_up >= 0
                && !rest.is_empty()
                && rest.iter().all(|buff_type| *buff_type >= 0)
    )
}

pub fn card_color(hand_index: usize, hand_len: usize, area_size: usize) -> i32 {
    if hand_len == 0 || area_size == 0 || hand_index >= hand_len {
        return COLOR_NONE;
    }
    let is_red = hand_index < area_size;
    let is_blue = hand_len.saturating_sub(1 + hand_index) < area_size;
    match (is_blue, is_red) {
        (true, true) => COLOR_BOTH,
        (true, false) => COLOR_BLUE,
        (false, true) => COLOR_RED,
        (false, false) => COLOR_NONE,
    }
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let BattleEvent::ActionQueueSubmitted { team, .. } = event else {
        return None;
    };
    if managers.entity.team_type(subscriber.owner_uid) != Some(*team) {
        return Some(Vec::new());
    }
    let [area_size, right_rank_up, _, ..] = subscriber.args.as_slice() else {
        return None;
    };
    let area_size = usize::try_from(*area_size).ok()?;
    if area_size == 0 || managers.card.played().is_empty() {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    let catalog = managers.catalog();
    let mut colors = Vec::with_capacity(managers.card.played().len());
    let mut upgrades = Vec::new();
    for played in managers.card.played() {
        let color = match played.play_hand_position {
            Some((index, len)) => card_color(index, len, area_size),
            None => COLOR_NONE,
        };
        colors.push((played.card_index, color));
        if *right_rank_up > 0
            && matches!(color, COLOR_RED | COLOR_BOTH)
            && !catalog.skill_is_big(played.skill_id)
            && catalog.skill_rank(played.skill_id) > 0
        {
            upgrades.push(QueuedCardRankUp {
                card_index: played.card_index,
                levels: *right_rank_up,
            });
        }
    }
    let mut ops = vec![RuleOp::Command(BattleCommand::Card(
        CardCommand::StampAreaRedOrBlue { origin, colors },
    ))];
    if !upgrades.is_empty() {
        ops.push(RuleOp::Command(BattleCommand::Card(
            CardCommand::RewriteQueuedRanks { origin, upgrades },
        )));
    }
    Some(ops)
}

#[cfg(test)]
mod tests {
    use sonettobuf::{
        BuffInfo, CardInfo, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType,
    };

    use super::*;
    use crate::engine::{
        manager::{
            BattleManagers,
            card::{CARD_PLAY_ORIGIN, CardCommand, CardPlay, CardSetup},
        },
        runtime::{determinism::RoundDeterminism, drain::run_event},
        skill::{effect::SkillEffectCatalog, target::TargetContext, target::TargetPool},
    };

    #[test]
    fn parses_and_validates_card_area_red_or_blue_features() {
        let args = parse(
            &["3", "1", "1", "1,2,3,5,6"]
                .map(str::to_owned)
                .into_iter()
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert_eq!(args, vec![3, 1, 1, 1, 2, 3, 5, 6]);
        assert!(supports(&args));

        let euphoria = parse(
            &["4", "1", "1", "1,2,3,5,6,10"]
                .map(str::to_owned)
                .into_iter()
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert!(supports(&euphoria));

        let zero_boss = parse(
            &["0", "0", "0", "0"]
                .map(str::to_owned)
                .into_iter()
                .collect::<Vec<_>>(),
        )
        .unwrap();
        assert!(supports(&zero_boss));

        assert!(parse(&["3".into(), "1".into(), "1".into()]).is_none());
        assert!(parse(&["-1".into(), "1".into(), "1".into(), "1".into()]).is_none());
    }

    #[test]
    fn card_color_matches_spelldock_right_left_and_overlap_zones() {
        // Matches Bathyal Zone 250M-II (battle 9000252) Round 3 with area_size = 3:
        // 1-based param1 = [4, 5, 4, 2] on hand lengths [8, 7, 5, 4] -> [0, 1, 1, 3].
        assert_eq!(card_color(3, 8, 3), COLOR_NONE);
        assert_eq!(card_color(4, 7, 3), COLOR_BLUE);
        assert_eq!(card_color(3, 5, 3), COLOR_BLUE);
        assert_eq!(card_color(1, 4, 3), COLOR_BOTH);
        // Rightmost card in a wide hand is Red (2).
        assert_eq!(card_color(0, 8, 3), COLOR_RED);
    }

    #[test]
    fn action_queue_submitted_stamps_area_colors_and_ranks_up_red_or_both_basic_cards() {
        crate::test_support::init_config();
        let entity = |uid, model_id| FightEntityInfo {
            uid: Some(uid),
            model_id: Some(model_id),
            entity_type: Some(1),
            team_type: Some(1),
            current_hp: Some(100),
            ..Default::default()
        };
        let liang_yue = FightEntityInfo {
            buffs: vec![BuffInfo {
                uid: Some(50),
                buff_id: Some(31100131),
                from_uid: Some(10),
                duration: Some(3),
                ..Default::default()
            }],
            ..entity(10, 3110)
        };
        let lopera = FightEntityInfo {
            skill_group1: vec![31020111, 31020112, 31020113],
            skill_group2: vec![31020121, 31020122, 31020123],
            ..entity(20, 3102)
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![liang_yue, lopera],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        // 7-card hand; area_size = 3:
        // - play index 3 (len 7): None (0)
        // - play index 5 (len 6 -> index 5 is leftmost): Blue (1)
        // - play index 0 (len 5 -> rightmost): Red (2) -> rank up 31020111 -> 31020112
        // - play index 1 (len 4 -> overlap): Both (3) -> rank up 31020121 -> 31020122
        let hand = vec![
            CardInfo {
                uid: Some(20),
                skill_id: Some(31020111),
                hero_id: Some(3102),
                ..Default::default()
            },
            CardInfo {
                uid: Some(20),
                skill_id: Some(31020111),
                hero_id: Some(3102),
                ..Default::default()
            },
            CardInfo {
                uid: Some(20),
                skill_id: Some(31020121),
                hero_id: Some(3102),
                ..Default::default()
            },
            CardInfo {
                uid: Some(10),
                skill_id: Some(31100131),
                hero_id: Some(3110),
                ..Default::default()
            },
            CardInfo {
                uid: Some(20),
                skill_id: Some(31020111),
                hero_id: Some(3102),
                ..Default::default()
            },
            CardInfo {
                uid: Some(20),
                skill_id: Some(31020121),
                hero_id: Some(3102),
                ..Default::default()
            },
            CardInfo {
                uid: Some(20),
                skill_id: Some(31020111),
                hero_id: Some(3102),
                ..Default::default()
            },
        ];
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                deck_num: hand.len() as i32,
                hand,
                draw_pile: Vec::new(),
            }))
            .unwrap();
        for hand_index in [3usize, 5, 0, 1] {
            managers
                .execute_card(CardCommand::Play(CardPlay {
                    origin: CARD_PLAY_ORIGIN,
                    hand_index,
                    target_uid: None,
                    chosen_skill_id: None,
                    choice: None,
                    recorded_skill: None,
                }))
                .unwrap();
        }
        let cards: Vec<_> = managers
            .card
            .played()
            .iter()
            .map(|played| played.card.clone())
            .collect();
        let action_count = cards.len();
        let committed = run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::ActionQueueSubmitted {
                team: 1,
                emitter_uid: 99_998,
                cards,
                action_count,
            },
        )
        .unwrap();

        let stamped_colors: Vec<_> = managers
            .card
            .played()
            .iter()
            .map(|played| (played.card.area_red_or_blue, played.skill_id))
            .collect();
        assert_eq!(
            stamped_colors,
            vec![
                (Some(COLOR_NONE), 31100131),
                (Some(COLOR_BLUE), 31020111),
                (Some(COLOR_RED), 31020112),
                (Some(COLOR_BOTH), 31020122),
            ]
        );

        let steps = crate::engine::packet::timeline::project_test(&committed.frames).unwrap();
        let area_step = steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter_map(|effect| effect.fight_step.as_ref())
            .find(|child| child.act_id == Some(31100131))
            .expect("Arise, Qiangliang! step should be emitted");
        assert_eq!(
            area_step.act_effect[0].effect_type,
            Some(EffectType::Tocardarearedorblue as i32)
        );
        let wire_colors: Vec<_> = area_step.act_effect[0]
            .card_info_list
            .iter()
            .map(|card| card.area_red_or_blue)
            .collect();
        assert_eq!(
            wire_colors,
            vec![
                Some(COLOR_NONE),
                Some(COLOR_BLUE),
                Some(COLOR_RED),
                Some(COLOR_BOTH),
            ]
        );
        let rank_ups: Vec<_> = area_step.act_effect[1..]
            .iter()
            .filter(|effect| effect.effect_type == Some(EffectType::Playarounduprank as i32))
            .map(|effect| {
                (
                    effect.effect_num,
                    effect.card_info.as_ref().and_then(|card| card.skill_id),
                    effect
                        .card_info
                        .as_ref()
                        .and_then(|card| card.area_red_or_blue),
                )
            })
            .collect();
        assert_eq!(
            rank_ups,
            vec![
                (Some(3), Some(31020112), Some(COLOR_RED)),
                (Some(4), Some(31020122), Some(COLOR_BOTH)),
            ]
        );
    }
}
