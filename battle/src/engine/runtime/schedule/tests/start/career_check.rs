use super::*;
use crate::engine::manager::conduit::ConduitChange;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OpeningItem {
    Reset,
    Grant,
    ClarifiedTopic,
}

fn collect_items(frame: &SemanticFrame, items: &mut Vec<OpeningItem>) {
    if let FrameOwner::Skill { skill_id, .. } = frame.owner {
        match skill_id {
            30630151 => items.push(OpeningItem::Grant),
            30630171 => items.push(OpeningItem::ClarifiedTopic),
            _ => {}
        }
    }
    for item in &frame.items {
        match item {
            FrameItem::Child(child) => collect_items(child, items),
            FrameItem::Change(change)
                if matches!(
                    change.as_ref(),
                    BattleChange::Conduit(ConduitChange::PowersReset { team: 1 })
                ) =>
            {
                items.push(OpeningItem::Reset);
            }
            _ => {}
        }
    }
}

#[test]
fn career_check_uses_late_setup_for_version_seven_attackers() {
    use OpeningItem::{ClarifiedTopic, Grant, Reset};

    init_config();
    for (version, team, expected) in [
        (7, 1, [Reset, Grant, ClarifiedTopic].as_slice()),
        (7, 2, [Grant, Reset].as_slice()),
        (6, 1, [Grant, Reset, ClarifiedTopic].as_slice()),
    ] {
        let pickles = FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3114),
                    position: Some(1),
                    career: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(20),
                    model_id: Some(3063),
                    position: Some(2),
                    career: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![30630151, 30630171],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let opposing = FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        };
        let (mut attacker, defender) = if team == 1 {
            (pickles, opposing)
        } else {
            (opposing, pickles)
        };
        attacker.device_area = Some(Default::default());
        let fight = Fight {
            version: Some(version),
            attacker: Some(attacker),
            defender: Some(defender),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let mut managers = BattleManagers::seeded(&fight);
        let mut determinism = RoundDeterminism::default();
        let context = TargetContext {
            current_round: 1,
            ..Default::default()
        };
        let (opening, _) = run_start(
            managers.catalog(),
            BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
            CardSetup {
                hand: Vec::new(),
                draw_pile: Vec::new(),
                deck_num: 0,
            },
            0,
        )
        .unwrap();

        let mut items = Vec::new();
        for frame in &opening.frames {
            collect_items(frame, &mut items);
        }
        assert_eq!(items, expected, "opening v{version} team {team}");
        assert_eq!(
            managers
                .buff
                .active_for(10)
                .filter(|buff| buff.from_uid == Some(20))
                .count(),
            2,
            "opening ally grant count in v{version} team {team}"
        );
        if team == 2 {
            let defender_start = run_before_ai_round_start(
                BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
                team,
                &[],
                Some(team),
            )
            .unwrap();
            items.clear();
            for frame in &defender_start.frames {
                collect_items(frame, &mut items);
            }
            assert_eq!(items, [Grant, ClarifiedTopic], "defender action setup");
        }
    }
}
