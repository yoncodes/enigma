use super::*;
use crate::engine::skill::{action::SkillModifiers, behavior::rate};

fn unit(uid: i64, model: i32) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model),
        team_type: Some(if uid > 0 { 1 } else { 2 }),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn fight_with(allies: Vec<FightEntityInfo>) -> Fight {
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: allies,
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 1001), unit(-2, 1002)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn cast(
    fight: &Fight,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    random: &mut RoundDeterminism,
    source_uid: i64,
    skill_id: i32,
    mode: SkillExecutionMode,
) -> Vec<sonettobuf::FightStep> {
    let action = SkillInvocation {
        mode,
        card_index: i32::from(mode == SkillExecutionMode::Active),
        target: SkillTarget::Explicit(-2),
        ..SkillRequest {
            source_uid,
            skill_id,
        }
        .into()
    };
    let result = run_action(
        BattleAccess::new(
            managers,
            &TargetPool::from_fight(fight),
            catalog,
            random,
            TargetContext::default(),
        ),
        [],
        None,
        action,
    )
    .unwrap();
    crate::engine::packet::timeline::project_test(&result.frames).unwrap()
}

#[test]
fn standalone_rank_modifiers_apply_to_the_current_hit_only_at_the_authored_rank() {
    crate::test_support::init_config();
    let passives = [
        81801060, 106310143, 106310144, 106310145, 106310146, 113330006, 31510132, 31510136,
    ];
    let effects = SkillEffectCatalog::from_roots(config::configs::get(), passives, []);
    let fight = fight_with(vec![unit(10, 3061)]);
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let mut matched = 0;
    for id in passives {
        let effect = effects.get(id).unwrap();
        for rank in 1..=3 {
            let mut modifiers = SkillModifiers::default();
            rate::emit_passive_attack_attributes(
                &mut modifiers,
                10,
                30610110 + rank,
                &[id],
                rate::RateRuntime {
                    effects: &effects,
                    managers: &managers,
                    pool: &pool,
                    context: TargetContext {
                        active_skill_source_uid: 10,
                        active_skill_id: 30610110 + rank,
                        active_skill_is_attack: true,
                        active_skill_rank: rank,
                        hit_source_uid: 10,
                        hit_skill_is_attack: Some(true),
                        hit_target_uid: -2,
                        ..Default::default()
                    },
                },
                &mut RoundDeterminism::default(),
            );
            let expected: Vec<_> = effect
                .slots
                .iter()
                .filter_map(|slot| {
                    let [condition] = slot.conditions.as_slice() else {
                        return None;
                    };
                    if condition.opcode != 620203
                        || condition.raw_args[0].parse::<i32>().unwrap() != rank
                    {
                        return None;
                    }
                    Some((
                        AttrId::from_raw(slot.behavior.args[0]).unwrap(),
                        slot.behavior.args[1],
                    ))
                })
                .collect();
            matched += expected.len();
            assert_eq!(
                modifiers.attack_attributes, expected,
                "passive {id}, rank {rank}"
            );
        }
    }
    assert_eq!(matched, 33);
}

#[test]
fn mercury_buff_granted_passives_use_the_judged_attack_rank_and_real_layers() {
    crate::test_support::init_config();
    for (buff, cosmic, damage, critical, might) in [
        (309501211, 30950111, 8, 120, 80),
        (309501221, 30950111, 8, 200, 120),
        (309501231, 30950112, 10, 200, 120),
        (309501241, 30950112, 10, 200, 120),
        (309501251, 30950113, 12, 200, 120),
    ] {
        let effects = SkillEffectCatalog::from_roots(
            config::configs::get(),
            [30610111, 30610112, 30610113],
            [buff, cosmic, 30950132, 30950142],
        );
        let fight = fight_with(vec![unit(10, 3061), unit(11, 3095)]);
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        for (id, layers) in [(buff, 1), (cosmic, 3), (30950132, 1), (30950142, 1)] {
            managers.buff.add(&managers.hp, 11, 10, id, layers).unwrap();
        }
        for (rank, judged, attack, applies) in [
            (1, 2, true, false),
            (2, 3, true, true),
            (3, 3, true, true),
            (3, 3, false, false),
        ] {
            let mut modifiers = SkillModifiers::default();
            let skill_id = 30610110 + rank;
            rate::emit_passive_attack_attributes(
                &mut modifiers,
                10,
                skill_id,
                &[],
                rate::RateRuntime {
                    effects: &effects,
                    managers: &managers,
                    pool: &pool,
                    context: TargetContext {
                        active_skill_source_uid: 10,
                        active_skill_id: skill_id,
                        active_skill_is_attack: attack,
                        active_skill_rank: rank,
                        judged_skill_rank: Some(judged),
                        hit_source_uid: 10,
                        hit_skill_is_attack: Some(attack),
                        hit_target_uid: -2,
                        ..Default::default()
                    },
                },
                &mut RoundDeterminism::default(),
            );
            for (id, expected) in [
                (AttrId::DmgBonus, damage * 3),
                (AttrId::CriticalDmg, critical),
                (AttrId::IncantationMight, might),
            ] {
                let amount: i32 = modifiers
                    .attack_attributes
                    .iter()
                    .filter(|(attr, _)| *attr == id)
                    .map(|(_, value)| *value)
                    .sum();
                assert_eq!(
                    amount,
                    if applies { expected } else { 0 },
                    "buff {buff}, rank {rank}, attack {attack}, {id:?}"
                );
            }
        }
    }
}

#[test]
fn mercury_second_rank_cast_uses_the_rank_bump_for_damage_modifiers() {
    crate::test_support::init_config();
    let fight = fight_with(vec![unit(10, 3061), unit(11, 3095)]);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [30610111, 30610112, 30610113],
        [30950122, 309501211, 30950111],
    );
    let damage = |buff, skill| {
        let mut managers = BattleManagers::seeded(&fight);
        managers.buff.add(&managers.hp, 11, 10, buff, 1).unwrap();
        managers
            .buff
            .add(&managers.hp, 11, 10, 30950111, 3)
            .unwrap();
        cast(
            &fight,
            &mut managers,
            &catalog,
            &mut RoundDeterminism::default(),
            10,
            skill,
            SkillExecutionMode::Active,
        );
        100_000 - managers.hp.current(-2)
    };
    // Both buffs raise the judged rank. Only the upgraded one grants the extra modifier.
    for (skill, expected_bonus) in [(30610111, 0), (30610112, 60), (30610113, 108)] {
        assert_eq!(
            damage(309501211, skill) - damage(30950122, skill),
            expected_bonus,
            "skill {skill}"
        );
    }
}
