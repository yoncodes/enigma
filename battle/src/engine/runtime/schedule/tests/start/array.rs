use super::*;
use crate::engine::{event::payload::BattleEvent, manager::field::FieldChangeKind};

#[test]
fn four_seasons_deploys_once_for_its_side_on_entry() {
    init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: [-2, -3]
                .map(|uid| FightEntityInfo {
                    uid: Some(uid),
                    team_type: Some(2),
                    current_hp: Some(100),
                    passive_skill: vec![126100941],
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [126100941], []);
    let mut managers = BattleManagers::seeded(&fight);
    let opening = drain::run_setup_stage(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        SetupStage::EnterFight,
        0,
    )
    .unwrap();

    let deployments = opening
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::FieldChanged(change) if change.kind == FieldChangeKind::Deployed => {
                Some((change.team, change.field_id))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(deployments, [(2, 1261001)]);
    let field = managers.field.get(2).unwrap();
    assert_eq!((field.create_uid, field.definition.duration), (-2, 4));
    assert!(managers.field.get(1).is_none());
}
