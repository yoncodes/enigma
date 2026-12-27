use super::*;

use sonettobuf::effect_type_enum::EffectType;

const ENTER: i32 = 530000151;
const ENCOUNTER: i32 = 530000141;
const FACADE: i32 = 530000111;
const REVEALED: i32 = 530000112;

fn combatant(uid: i64, position: i32, hp: i32, passives: Vec<i32>) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        position: Some(position),
        passive_skill: passives,
        ..Default::default()
    }
}

#[test]
fn defender_reserve_encounter_waits_for_defender_start() {
    init_config();
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![combatant(10, 1, 100, vec![])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![combatant(-1, 1, 0, vec![])],
            sub_entitys: vec![combatant(-2, -1, 100, vec![ENTER, ENCOUNTER])],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let promotions = managers.promote_reserves(&mut fight);
    managers.sync_roster(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ENTER, ENCOUNTER], []);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        defender_start_round: Some(1),
        ..Default::default()
    };

    run_defender_reserve_entries(
        BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
        &promotions,
        &[-1],
    )
    .unwrap();
    assert!(managers.buff.has_buff_id(-2, FACADE));
    assert!(!managers.buff.has_buff_id(-2, REVEALED));

    let before = run_before_ai_round_start(
        BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
        1,
        &[],
        Some(2),
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&before.frames).unwrap();
    assert!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .any(|effect| {
                effect.effect_type == Some(EffectType::Devicepowerclear as i32)
                    && effect.team_type == Some(2)
            })
    );
    assert!(!managers.buff.has_buff_id(-2, REVEALED));

    let entry = |managers: &mut BattleManagers, determinism: &mut RoundDeterminism| {
        activate_defenders(BattleAccess::new(
            managers,
            &pool,
            &catalog,
            determinism,
            context,
        ))
        .unwrap()
    };
    let activated = entry(&mut managers, &mut determinism);
    assert!(managers.buff.has_buff_id(-2, REVEALED));
    assert!(!activated.frames.is_empty());
    assert!(entry(&mut managers, &mut determinism).frames.is_empty());
}

#[test]
fn immediate_encounter_routes_keep_their_entry_event() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ENCOUNTER], []);
    for (version, uid, entry) in [
        (6, -1, EntityEntry::Reserve),
        (7, 10, EntityEntry::Reserve),
        (7, -1, EntityEntry::Wave),
    ] {
        let roster = FightTeam {
            entitys: vec![combatant(uid, 1, 100, vec![ENCOUNTER])],
            ..Default::default()
        };
        let fight = Fight {
            version: Some(version),
            attacker: (uid > 0).then(|| roster.clone()),
            defender: (uid < 0).then_some(roster),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        drain::run_owner_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::EntityEntered {
                target_uid: uid,
                entry,
            },
            &[uid],
        )
        .unwrap();
        assert!(
            managers.buff.has_buff_id(uid, REVEALED),
            "{version:?} {entry:?}"
        );
    }
}

#[test]
fn defender_transform_fires_condition_55_immediately_only_during_defender_turn() {
    init_config();
    const PHASE_CHANGE: i32 = 119401164;
    const PRELUDE: i32 = 119401150;
    const DIRGE: i32 = 119401157;
    const SCORCH_MARK: i32 = 119401140;

    let build_fight = || Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                position: Some(1),
                model_id: Some(119404120),
                current_hp: Some(50_000),
                passive_skill: vec![PHASE_CHANGE],
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(50_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let transform_op = || {
        RuleOp::Command(BattleCommand::MonsterChange(
            crate::engine::mechanic::monster_change::MonsterChangeCommand {
                entity: crate::engine::manager::entity::EntityCommand {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(40006, "MonsterChange"),
                    },
                    source_uid: -2,
                    target_uid: -2,
                    operation: crate::engine::manager::entity::EntityOperation::Transform {
                        model_id: 119404130,
                        parameters: [1000, 1],
                    },
                },
                cleanup: crate::engine::mechanic::monster_change::TransformCleanup::OnStateReset,
            },
        ))
    };
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [PHASE_CHANGE, PRELUDE, DIRGE, 119401151],
        [],
    );
    let defender_context = TargetContext {
        defender_start_round: Some(1),
        ..Default::default()
    };

    // 1. Outside defender turn (Deferred): drain opening seeded entries first so the test
    //    proves commit.rs re-queues the transformed defender; condition 55 does not fire on
    //    EntityTransformed, and runs at the next activate_defenders instead.
    let fight = build_fight();
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let opening = activate_defenders(BattleAccess::new(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        defender_context,
    ))
    .unwrap();
    assert!(opening.frames.is_empty());
    let deferred = drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [transform_op()],
    )
    .unwrap();
    assert!(!managers.buff.has_buff_id(10, SCORCH_MARK));
    assert!(!deferred.frames.iter().any(|frame| matches!(
        frame.owner,
        FrameOwner::Skill {
            skill_id: PRELUDE,
            ..
        }
    )));
    let activated = activate_defenders(BattleAccess::new(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        defender_context,
    ))
    .unwrap();
    assert!(managers.buff.has_buff_id(10, SCORCH_MARK));
    assert!(!activated.frames.is_empty());

    // 2. Outside defender turn (Deferred) when defeated before defender turn: condition 55
    //    is suppressed on EntityTransformed and dropped by activate_defenders.
    let fight = build_fight();
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    assert!(
        activate_defenders(BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            defender_context,
        ))
        .unwrap()
        .frames
        .is_empty()
    );
    drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [transform_op()],
    )
    .unwrap();
    managers.hp.resync_current(-2, 0);
    let defeated = activate_defenders(BattleAccess::new(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        defender_context,
    ))
    .unwrap();
    assert!(defeated.frames.is_empty());
    assert!(!managers.buff.has_buff_id(10, SCORCH_MARK));

    // 3. Inside defender turn (Immediate): condition 55 fires immediately as an EventSibling
    //    frame targeting the transforming owner and clears any pending defender entry so
    //    activate_defenders does not re-fire.
    let fight = build_fight();
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let immediate = defender_entry::with_defender_entry_window(
        &mut managers,
        crate::engine::manager::entity::DefenderEntryWindow::Immediate,
        |managers| {
            drain::run_command_group(
                managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
                [transform_op()],
            )
        },
    )
    .unwrap();
    assert!(managers.buff.has_buff_id(10, SCORCH_MARK));
    let prelude = immediate
        .frames
        .iter()
        .find(|frame| {
            matches!(
                frame.owner,
                FrameOwner::Skill {
                    source_uid: -2,
                    target_uid: Some(-2),
                    skill_id: PRELUDE,
                    ..
                }
            )
        })
        .expect("prelude frame targets transforming owner");
    assert!(prelude.items.iter().any(|item| matches!(
        item,
        FrameItem::Child(child)
            if matches!(child.owner, FrameOwner::Skill { skill_id: DIRGE, .. })
    )));
    let after = activate_defenders(BattleAccess::new(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        defender_context,
    ))
    .unwrap();
    assert!(after.frames.is_empty());
}
