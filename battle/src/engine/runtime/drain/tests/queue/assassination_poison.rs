use super::*;
use crate::engine::manager::ex_point::ExPointKind;

fn encounter(passive: i32, points: i32) -> Fight {
    let entity = |uid, position, team, model, hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model),
        team_type: Some(team),
        position: Some(position),
        entity_type: Some(1),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(1000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let owner = FightEntityInfo {
        ex_point: Some(points),
        ex_point_max: Some(100),
        ex_point_type: Some(ExPointKind::Synchronization.as_wire()),
        passive_skill: vec![passive],
        ..entity(10, 1, 1, 3123, 100000)
    };
    Fight {
        version: Some(7),
        cur_round: Some(1),
        attacker: Some(FightTeam {
            entitys: vec![
                owner,
                entity(11, 2, 1, 3061, 100000),
                entity(12, 3, 1, 3025, 1),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(-1, 1, 2, 1001, 1),
                entity(-2, 2, 2, 1002, 1),
                entity(-3, 3, 2, 1003, 100000),
            ],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn use_skill(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    source_uid: i64,
    skill_id: i32,
    target: i64,
) -> DrainResult {
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid,
        skill_id,
    }
    .into();
    invocation.mode = SkillExecutionMode::Active;
    invocation.target = SkillTarget::Explicit(target);
    let mut rng = RoundDeterminism::with_seed(421);
    rng.enqueue_hidden_crits(skill_id, source_uid, [false; 6]);
    run_action(
        BattleAccess::new(
            managers,
            pool,
            catalog,
            &mut rng,
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        [],
        None,
        invocation,
    )
    .unwrap()
}

fn poisoned(passive: i32, count: i32, technique: i32) -> Fight {
    let mut fight = encounter(passive, 0);
    let hero = &mut fight.attacker.as_mut().unwrap().entitys[0];
    hero.attr.as_mut().unwrap().technic = Some(technique);
    hero.ex_skill = Some(30610131);
    hero.skill_group1 = vec![31230111, 31230112, 31230113];
    let team = &mut fight.defender.as_mut().unwrap().entitys;
    for enemy in team.iter_mut() {
        enemy.current_hp = Some(100000);
        enemy.attr.as_mut().unwrap().hp = Some(100000);
    }
    let poison = |uid, id| BuffInfo {
        uid: Some(uid),
        buff_id: Some(id),
        from_uid: Some(11),
        duration: Some(3),
        layer: Some(1),
        ..Default::default()
    };
    team[0].buffs = (0..count)
        .map(|n| poison(-200 - n as i64, if n % 2 == 0 { 229902 } else { 300704 }))
        .collect();
    team[1].buffs = vec![poison(-300, 229902)];
    fight
}

fn origin_hits(action: &DrainResult) -> Vec<(i64, i32, bool)> {
    use sonettobuf::effect_type_enum::EffectType;
    let packets = crate::engine::packet::timeline::project_test(&action.frames).unwrap();
    let mut effects = vec![];
    crate::test_support::effects(&packets, &mut effects);
    effects
        .into_iter()
        .filter_map(|effect| {
            let kind = effect.effect_type?;
            if kind != EffectType::Origindamage as i32 && kind != EffectType::Origincrit as i32 {
                return None;
            }
            Some((
                effect.target_id?,
                effect.effect_num?,
                kind == EffectType::Origincrit as i32,
            ))
        })
        .collect()
}

#[test]
fn ezio_poison_uses_the_hit_targets_group_before_grant_and_redirects_assassination_only_once() {
    let db = crate::test_support::game_data();
    for (passive, base, low, high) in [
        (31230190, 2000, 40, 80),
        (312301901, 3200, 60, 100),
        (312301902, 3680, 69, 115),
        (312301903, 3680, 69, 115),
    ] {
        for count in [0, 1, 9, 10, 19, 20] {
            for technique in [0, 250] {
                let fight = poisoned(passive, count, technique);
                let pool = TargetPool::from_fight(&fight);
                let catalog = SkillEffectCatalog::from_fight(db, &fight);
                let mut managers = BattleManagers::seeded(&fight);
                run_setup_stage(
                    &mut managers,
                    &pool,
                    &catalog,
                    &mut RoundDeterminism::with_seed(421),
                    TargetContext {
                        current_round: 1,
                        ..Default::default()
                    },
                    SetupStage::EnterFight,
                    0,
                )
                .unwrap();
                assert_eq!(managers.buff.buff_group_amount(-1, 7), count);
                let mut big = managers.clone();
                let action = use_skill(&mut managers, &pool, &catalog, 10, 31230111, -1);
                let hits = origin_hits(&action);
                let rate = base + count * if count >= 10 { high } else { low };
                let expected = if count == 0 {
                    vec![]
                } else {
                    vec![(-1, rate * (1000 + technique / 100 * 50) / 1000, false)]
                };
                assert_eq!(
                    hits, expected,
                    "passive {passive}, poisons {count}, technique {technique}"
                );
                assert_eq!(managers.buff.buff_group_amount(-1, 7), count + 1);
                assert_eq!(managers.buff.buff_group_amount(-2, 7), 1);
                assert!(
                    origin_hits(&use_skill(&mut big, &pool, &catalog, 10, 30610131, -1)).is_empty()
                );
            }
        }
    }
}

#[test]
fn ezio_poison_critical_is_enabled_only_at_twenty_instances() {
    let db = crate::test_support::game_data();
    for (count, expected) in [(19, 3520), (20, 7200)] {
        let fight = poisoned(31230190, count, 0);
        let pool = TargetPool::from_fight(&fight);
        let catalog = SkillEffectCatalog::from_fight(db, &fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers.attribute.override_ex(
            10,
            &HeroExAttribute {
                cri_dmg: Some(2000),
                ..Default::default()
            },
        );
        let mut rng = RoundDeterminism::with_seed(421);
        rng.enqueue_hidden_crits(31230111, 10, [false, true]);
        rng.enqueue_hidden_crits(31230190, 10, [true]);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: 10,
            skill_id: 31230111,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        let result = run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut rng,
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        assert_eq!(origin_hits(&result), [(-1, expected, count == 20)]);
    }
}

#[test]
fn ezio_poison_does_not_trigger_on_allied_attacks_or_ultimates() {
    let db = crate::test_support::game_data();
    use crate::engine::skill::condition::registry::{SkillActionObserver, find_key};
    assert_eq!(
        find_key(252081, "UseExSkill")
            .unwrap()
            .skill_action_observer,
        SkillActionObserver::Team
    );
    let mut fight = poisoned(31230190, 20, 0);
    let ally = &mut fight.attacker.as_mut().unwrap().entitys[1];
    ally.skill_group1 = vec![30610111, 30610112, 30610113];
    ally.ex_skill = Some(30610131);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(db, &fight);
    for skill_id in [30610111, 30610131] {
        let mut managers = BattleManagers::seeded(&fight);
        let before = managers.hp.current(-1);
        let result = use_skill(&mut managers, &pool, &catalog, 11, skill_id, -1);
        assert!(managers.hp.current(-1) < before);
        assert!(origin_hits(&result).is_empty());
        assert_eq!(managers.buff.buff_group_amount(-1, 7), 20);
    }
}

#[test]
fn ezio_poison_rolls_with_transient_crit_modifiers_for_the_hit_target_only() {
    use crate::engine::{
        entity::attr::AttrId,
        manager::hp::HpCommand,
        skill::{
            action::SkillModifiers,
            behavior::{self, BehaviorOpContext},
            effect::ParsedBehavior,
            rule::output::BattleCommand,
        },
    };
    crate::test_support::init_config();
    let fight = poisoned(31230190, 20, 0);
    let pool = TargetPool::from_fight(&fight);
    let managers = BattleManagers::seeded(&fight);
    let behavior = ParsedBehavior::new(100008, "EzioOrigin", vec![7, 40, 2000, 10, 80, 20]);
    for (modified_uid, expected) in [(-2, false), (-1, true)] {
        let mut modifiers = SkillModifiers::default();
        modifiers
            .attack_attributes
            .push((AttrId::CriticalRate, -1000));
        modifiers
            .target_attack_attributes
            .insert(modified_uid, vec![(AttrId::CriticalRate, 2000)]);
        let ops = behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31230190,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut RoundDeterminism::with_seed(421),
                modifiers: &mut modifiers,
                target: &mut TargetContext {
                    active_skill_id: 31230111,
                    ..Default::default()
                },
            },
            &behavior,
        )
        .unwrap();
        let [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(hit)))] = ops.as_slice() else {
            panic!("expected one genesis hit")
        };
        assert_eq!(hit.hurt.is_crit, expected);
    }
}
