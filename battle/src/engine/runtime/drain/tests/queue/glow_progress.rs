use super::*;
use crate::engine::{
    manager::gauge::{GaugeCommand, GaugeKey, GaugeOperation},
    mechanic::lingering_glow,
};

fn encounter(owner: i64, passives: &[i32]) -> Fight {
    let party = |team, ids: [i64; 4]| {
        let unit = |uid, model, position, current| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team),
            model_id: Some(model),
            position: Some(position),
            current_hp: Some(current),
            attr: Some(HeroAttribute {
                hp: Some(10_000),
                attack: Some(1000),
                ..Default::default()
            }),
            passive_skill: if uid == owner {
                passives.to_vec()
            } else {
                vec![]
            },
            ..Default::default()
        };
        FightTeam {
            entitys: vec![
                unit(ids[0], 3074, 1, 7000),
                unit(ids[1], 3001, 2, 5000),
                unit(ids[2], 3002, 3, 2000),
                unit(ids[3], 3003, 4, 0),
            ],
            ..Default::default()
        }
    };
    Fight {
        version: Some(7),
        battle_id: Some(1107),
        cur_round: Some(2),
        attacker: Some(party(1, [10, 11, 12, 13])),
        defender: Some(party(2, [-1, -2, -3, -4])),
        ..Default::default()
    }
}

fn seed_pool(managers: &mut BattleManagers, key: GaugeKey, value: i32) {
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60191, "BloodPoolValueChange"),
    };
    let mut apply = |op| {
        managers
            .gauge
            .execute_command(
                GaugeCommand::new(origin, key, op)
                    .attributed_to(0, key.kind.shared_pool_config_effect()),
            )
            .unwrap();
    };
    apply(GaugeOperation::Enable { max: Some(10_000) });
    if value > 0 {
        apply(GaugeOperation::ChangeValue { delta: value });
    }
}

#[test]
fn glow_threshold_progress_requires_a_damage_skill_and_the_correct_team_pool() {
    let db = crate::test_support::game_data();
    let passive = 106320101;
    for (skill_id, glow, expected) in [
        (30610111, 59, 0),
        (30610111, 60, 8),
        (30290131, 61, 8),
        (30730241, 60, 0),
    ] {
        let mut fight = encounter(10, &[passive]);
        fight.progress = Some(0);
        fight.progress_max = Some(100);
        fight.attacker.as_mut().unwrap().entitys[0].skill_group1 = vec![skill_id];
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        assert!(
            catalog.issues(passive).is_empty(),
            "{:?}",
            catalog.issues(passive)
        );
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        seed_pool(&mut managers, lingering_glow::key(1), glow);
        seed_pool(&mut managers, lingering_glow::key(2), 60);
        let mut cast = SkillInvocation::from(SkillRequest {
            source_uid: 10,
            skill_id,
        });
        cast.mode = SkillExecutionMode::Active;
        cast.target = SkillTarget::Explicit(if skill_id == 30730241 { 10 } else { -1 });
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut RoundDeterminism::with_seed(421),
                TargetContext::default(),
            ),
            [],
            None,
            cast,
        )
        .unwrap();
        managers.fight_progress.sync_fight(&mut fight);
        assert_eq!(
            fight.progress,
            Some(expected),
            "skill {skill_id}, glow {glow}"
        );
        crate::engine::packet::timeline::project_test(&result.frames).unwrap();
    }
}
