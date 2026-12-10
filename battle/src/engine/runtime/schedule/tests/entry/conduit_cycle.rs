use super::*;
use crate::engine::manager::conduit::{ConduitCommand, ConduitPowerChange, ConduitPowerChangeKind};

#[test]
fn conduit_action_settles_marked_defender_reserves_before_returning() {
    init_config();
    let entity = |uid, team, position, hp, attack| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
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
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                model_id: Some(3149),
                ..entity(10, 1, 1, 100, 1000)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 2, 1, 10_000, 1),
                FightEntityInfo {
                    buffs: vec![BuffInfo {
                        buff_id: Some(9260001),
                        uid: Some(1001),
                        from_uid: Some(-2),
                        ..Default::default()
                    }],
                    ..entity(-2, 2, 2, 1, 1)
                },
            ],
            sub_entitys: vec![FightEntityInfo {
                passive_skill: vec![9260001],
                ..entity(-3, 2, -1, 100, 1)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .conduit
        .execute(ConduitCommand::SelectGroup {
            source_uid: 10,
            group: 2,
        })
        .unwrap();
    managers
        .conduit
        .execute(ConduitCommand::ChangePower(ConduitPowerChange {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60291, "AddDevicePower"),
            },
            source_uid: 10,
            team: 1,
            power_id: 2,
            delta: 1,
            kind: ConduitPowerChangeKind::Standard,
        }))
        .unwrap();
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = drain::run_conduit_action(
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
        ),
        10,
        2,
        drain::ConduitSlot {
            device_index: 1,
            skill_position: 2,
        },
        31490141,
        Some(-1),
        None,
    )
    .unwrap();

    assert_eq!(
        managers.entity.roster_lane(-3),
        Some(crate::engine::manager::entity::RosterLane::Main)
    );
    assert!(managers.buff.has_active_buff_id(-3, 9260001));
    assert!(matches!(
        result.frames[0].items.last(),
        Some(FrameItem::Child(frame)) if frame.owner == FrameOwner::RoundPhase(RoundPhase::ReserveCycle)
    ));
}
