use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute, effect_type_enum::EffectType};

use crate::engine::{
    manager::BattleManagers,
    packet::timeline::project_test,
    runtime::{determinism::RoundDeterminism, drain::run_skill},
    skill::{
        action::{SkillInvocation, SkillModifiers, SkillRequest, SkillTarget},
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool},
    },
};

fn seed_enlightenment_fixture(
    enlightenment_buff_id: i32,
    stacks: i32,
    skill_ids: &[i32],
) -> (TargetPool, BattleManagers, SkillEffectCatalog) {
    crate::test_support::init_config();
    let entity = |uid, model_id, team_type| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team_type),
        current_hp: Some(10_000),
        level: Some(180),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            defense: Some(500),
            mdefense: Some(500),
            technic: Some(0),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 3066, 1)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    if stacks > 0 {
        managers
            .buff
            .add(&managers.hp, 10, 10, enlightenment_buff_id, stacks);
    }
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        skill_ids.iter().copied(),
        std::iter::empty(),
    );
    (pool, managers, catalog)
}

fn cast_skill(
    pool: &TargetPool,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    skill_id: i32,
) -> (i32, Vec<sonettobuf::FightStep>) {
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id,
    });
    invocation.target = SkillTarget::Explicit(-1);
    let result = run_skill(
        managers,
        pool,
        catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        SkillModifiers::default(),
    )
    .unwrap();
    let steps = project_test(&result.frames).unwrap();
    let genesis = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter(|effect| {
            effect.effect_type == Some(EffectType::Origindamage as i32)
                || effect.effect_type == Some(EffectType::Origincrit as i32)
        })
        .map(|effect| effect.effect_num.unwrap_or_default())
        .sum::<i32>();
    (genesis, steps)
}

#[test]
fn consumes_enlightenment_per_origin_damage_cast_and_doubles_genesis_damage() {
    let (base_pool, mut base_managers, base_catalog) =
        seed_enlightenment_fixture(306601312, 0, &[306601851]);
    let (baseline_genesis, _) =
        cast_skill(&base_pool, &mut base_managers, &base_catalog, 306601851);
    assert!(baseline_genesis > 0);

    let (pool, mut managers, catalog) = seed_enlightenment_fixture(306601312, 2, &[306601851]);
    let (boosted_genesis, steps) = cast_skill(&pool, &mut managers, &catalog, 306601851);
    assert_eq!(boosted_genesis, baseline_genesis * 2);

    let marker_emitted = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .flat_map(|effect| &effect.fight_step)
        .flat_map(|step| &step.act_effect)
        .any(|effect| {
            effect.effect_type == Some(EffectType::None as i32)
                && effect.buff_act_id == Some(1179)
                && effect.effect_num == Some(306601312)
        });
    assert!(marker_emitted);

    let active = managers
        .buff
        .active_for(10)
        .find(|buff| buff.buff_id == Some(306601312))
        .unwrap();
    assert_eq!(active.layer, Some(1));
    assert_eq!(active.count, Some(1));

    // A second cast consumes the remaining stack and deletes the buff.
    cast_skill(&pool, &mut managers, &catalog, 306601851);
    assert!(!managers.buff.has_buff_id(10, 306601312));
}

#[test]
fn non_origin_damage_skill_does_not_consume_enlightenment() {
    let (pool, mut managers, catalog) = seed_enlightenment_fixture(306601312, 2, &[30660132]);
    cast_skill(&pool, &mut managers, &catalog, 30660132);
    let active = managers
        .buff
        .active_for(10)
        .find(|buff| buff.buff_id == Some(306601312))
        .unwrap();
    // `30660132` grants +3 stacks without consuming either of the 2 existing stacks.
    assert_eq!(active.layer, Some(5));
}

#[test]
fn enlightenment_groups_marker_and_update_only_when_remaining() {
    fn collect_enlightenment_steps(steps: &[sonettobuf::FightStep]) -> Vec<&sonettobuf::FightStep> {
        let mut found = Vec::new();
        for step in steps {
            if step.act_id == Some(306601312) {
                found.push(step);
            }
            for effect in &step.act_effect {
                if let Some(nested) = effect.fight_step.as_ref() {
                    found.extend(collect_enlightenment_steps(std::slice::from_ref(nested)));
                }
            }
        }
        found
    }

    let (pool, mut managers, catalog) = seed_enlightenment_fixture(306601312, 2, &[306601851]);
    let (_, update_steps) = cast_skill(&pool, &mut managers, &catalog, 306601851);
    let updated = collect_enlightenment_steps(&update_steps);
    assert_eq!(updated.len(), 1);
    assert_eq!(
        updated[0]
            .act_effect
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![EffectType::None as i32, EffectType::Buffupdate as i32]
    );

    let (_, delete_steps) = cast_skill(&pool, &mut managers, &catalog, 306601851);
    let deleted = collect_enlightenment_steps(&delete_steps);
    assert_eq!(deleted.len(), 2);
    assert_eq!(
        deleted[0]
            .act_effect
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![EffectType::None as i32]
    );
    assert_eq!(
        deleted[1]
            .act_effect
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![EffectType::Buffdel as i32]
    );
}

#[test]
fn enlightenment_depletion_follows_extra_action_additional_damage_activation() {
    crate::test_support::init_config();
    let entity = |uid, model_id, team_type| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team_type),
        current_hp: Some(10_000),
        level: Some(180),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            defense: Some(500),
            mdefense: Some(500),
            technic: Some(0),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut flutterpage = entity(11, 3105, 1);
    flutterpage.power_infos = vec![sonettobuf::PowerInfo {
        power_id: Some(1),
        num: Some(5),
        max: Some(5),
        ..Default::default()
    }];
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 3066, 1), flutterpage],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.buff.add(&managers.hp, 10, 10, 306601312, 1);
    managers.buff.add(&managers.hp, 11, 10, 31050145, 1);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [306601841], std::iter::empty());
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id: 306601841,
    });
    invocation.target = SkillTarget::Explicit(-1);
    invocation.extra_skill_kind =
        Some(crate::engine::skill::condition::extra::ExtraSkillKind::FollowUp);

    let result = run_skill(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        SkillModifiers::default(),
    )
    .unwrap();
    let steps = project_test(&result.frames).unwrap();
    let opening_acts: Vec<i32> = steps
        .iter()
        .flat_map(|step| &step.act_effect)
        .filter_map(|effect| effect.fight_step.as_ref())
        .filter_map(|step| step.act_id)
        .take(3)
        .collect();
    assert_eq!(opening_acts, vec![306601312, 31050145, 306601312]);
}
