use super::*;
use crate::engine::{
    manager::gauge::{GaugeCommand, GaugeOperation},
    mechanic::bloodtithe,
};

#[test]
fn defender_reserve_promotion_settles_bloodtithe_in_its_frame() {
    init_config();
    for (version, expected_max) in [(6, 58), (7, 61)] {
        let entity = |uid, hp, position| FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(hp),
            position: Some(position),
            attr: Some(HeroAttribute {
                hp: Some(hp),
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut fighter = entity(10, 52_000, 1);
        fighter.buffs.push(BuffInfo {
            uid: Some(20),
            buff_id: Some(6270501),
            from_uid: Some(10),
            ..Default::default()
        });
        let mut fight = Fight {
            version: Some(version),
            attacker: Some(FightTeam {
                entitys: vec![fighter],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1, 100, 1)],
                sub_entitys: vec![entity(-2, 100, -1)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let gauge = bloodtithe::rule::key(1);
        let origin = CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(953, "BloodPoolTag"),
        };
        for operation in [
            GaugeOperation::Enable { max: Some(49) },
            GaugeOperation::ChangeMax { delta: 9 },
        ] {
            managers
                .gauge
                .execute_command(GaugeCommand::new(origin, gauge, operation))
                .unwrap();
        }
        managers.hp.lose(-1, 100, 10, None);
        let promotions = managers.promote_reserves(&mut fight);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let context = TargetContext {
            current_round: 2,
            ..Default::default()
        };

        let result = run_promotions(
            &pool,
            &mut managers,
            &catalog,
            &mut determinism,
            context,
            &promotions,
        )
        .unwrap();
        assert_eq!(managers.gauge.get(gauge).unwrap().max, Some(expected_max));
        let [frame] = result.frames.as_slice() else {
            panic!("expected a single promotion frame");
        };
        let changes = frame
            .items
            .iter()
            .filter_map(|item| match item {
                FrameItem::Change(change) => Some(change.as_ref()),
                _ => None,
            })
            .collect::<Vec<_>>();
        if version == 7 {
            assert!(matches!(
                changes.as_slice(),
                [BattleChange::EntityPromotion(_), BattleChange::Gauge(_)]
            ));
        } else {
            assert!(matches!(
                changes.as_slice(),
                [BattleChange::EntityPromotion(_)]
            ));
        }
        let round_start = drain::run_setup_stage(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            context,
            SetupStage::RoundStart,
            -1,
        )
        .unwrap();
        assert_eq!(round_start.outcomes.len(), usize::from(version == 6));
        assert_eq!(managers.gauge.get(gauge).unwrap().max, Some(61));
    }
}
