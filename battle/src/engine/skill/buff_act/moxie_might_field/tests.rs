use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector},
        card::CARD_PLAY_ORIGIN,
        ex_point::{ExPointChange, ExPointCommand},
    },
    runtime::{determinism::RoundDeterminism, drain},
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest},
        effect::SkillEffectCatalog,
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn moxie_field_samples_only_its_lifetime_payments_at_ally_preparation() {
    crate::test_support::init_config();
    let unit = |uid, team, position, moxie| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(position),
        current_hp: Some(1_000),
        ex_point: Some(moxie),
        ex_point_max: Some(30),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                unit(10, 1, 1, 30),
                FightEntityInfo {
                    skill_group1: vec![31570111],
                    ..unit(11, 1, 2, 0)
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 2, 1, 10)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();
    let mut run = |managers: &mut BattleManagers, op| {
        drain::run_command_group(
            managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
            [op],
        )
        .unwrap()
    };
    let pay = |source_uid, amount: i32| RuleOp::PaySkillAction {
        action: SkillRequest {
            source_uid,
            skill_id: 31571131,
        },
        cost: ExPointCommand::Spend(ExPointChange {
            origin: CARD_PLAY_ORIGIN,
            source_uid,
            target_uid: source_uid,
            delta: -amount,
            config_effect: 0,
            effect_type: 0,
        }),
    };
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let grant = || {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id: 31571007,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })))
    };
    let cast = |mode| {
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: 11,
            skill_id: 31570111,
        });
        invocation.mode = mode;
        RuleOp::Skill(invocation)
    };

    run(&mut managers, pay(10, 5));
    run(&mut managers, grant());
    let uid = managers.buff.buff_id_uid(10, 31571007).unwrap();
    let value =
        |managers: &BattleManagers| managers.buff.snapshot(10, uid).unwrap().act_info[0].param[0];
    assert_eq!(value(&managers), 0);
    assert!(managers.buff.has_force_field(10));
    assert_eq!(managers.origin_attribute(11, AttrId::UltimateMight), 400);

    run(&mut managers, pay(-1, 5));
    run(&mut managers, pay(10, 5));
    let state = managers.buff.moxie_field(10, uid).unwrap();
    assert_eq!((state.credited, state.sampled), (5, 0));
    assert_eq!(managers.origin_attribute(11, AttrId::UltimateMight), 400);
    let mut observed = managers.buff.snapshot(10, uid).unwrap();
    observed.duration = Some(1);
    assert!(managers.buff.resync_observed_present(10, observed).unwrap());
    assert_eq!(managers.buff.moxie_field(10, uid), Some(state));
    run(&mut managers, grant());
    assert_eq!(managers.buff.buff_id_uid(10, 31571007), Some(uid));
    assert_eq!(value(&managers), 0);
    run(&mut managers, cast(SkillExecutionMode::Active));
    assert_eq!(value(&managers), 5);
    assert_eq!(managers.origin_attribute(11, AttrId::UltimateMight), 500);
    assert_eq!(managers.origin_attribute(-1, AttrId::UltimateMight), 0);

    run(&mut managers, pay(10, 13));
    run(&mut managers, cast(SkillExecutionMode::Nested));
    assert_eq!(value(&managers), 5);
    run(&mut managers, cast(SkillExecutionMode::NestedExtra));
    assert_eq!(value(&managers), 18);
    assert_eq!(managers.origin_attribute(11, AttrId::UltimateMight), 760);

    run(&mut managers, pay(10, 5));
    run(&mut managers, grant());
    assert_eq!(value(&managers), 18);
    run(&mut managers, cast(SkillExecutionMode::Active));
    assert_eq!(value(&managers), 20);
    assert_eq!(managers.origin_attribute(11, AttrId::UltimateMight), 800);

    run(
        &mut managers,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(
            BuffRemove {
                origin,
                target_uid: 10,
                selector: BuffRemoveSelector::Uid(uid),
            },
        ))),
    );
    assert_eq!(managers.buff.moxie_field(10, uid), None);
    assert_eq!(managers.origin_attribute(11, AttrId::UltimateMight), 0);
}

#[test]
fn consume_buff_continue_channel_samples_credited_moxie_field_on_round_end() {
    crate::test_support::init_config();
    let entity = |uid, team, model_id, moxie, buffs| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(10_000),
        ex_point: Some(moxie),
        ex_point_max: Some(30),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let channel_buff = |uid, buff_id| sonettobuf::BuffInfo {
        uid: Some(uid),
        buff_id: Some(buff_id),
        from_uid: Some(11),
        ..Default::default()
    };
    let mut bullet = channel_buff(21, 31020111);
    bullet.count = Some(6);
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(10, 1, 3157, 30, Vec::new()),
                entity(11, 1, 3102, 0, vec![channel_buff(20, 310201231), bullet]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1000, 10, Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(
        config::configs::get(),
        [310201231, 310201421, 31571131],
        [310201231, 31020111, 31571007],
    );
    let mut determinism = RoundDeterminism::default();

    drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31571007,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))),
            RuleOp::PaySkillAction {
                action: SkillRequest {
                    source_uid: 10,
                    skill_id: 31571131,
                },
                cost: ExPointCommand::Spend(ExPointChange {
                    origin: CARD_PLAY_ORIGIN,
                    source_uid: 10,
                    target_uid: 10,
                    delta: -5,
                    config_effect: 0,
                    effect_type: 0,
                }),
            },
        ],
    )
    .unwrap();
    let uid = managers.buff.buff_id_uid(10, 31571007).unwrap();
    assert_eq!(managers.buff.moxie_field(10, uid).unwrap().sampled, 0);

    let round_end = drain::run_group_event(
        drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        crate::engine::event::payload::BattleEvent::Kind(
            crate::engine::event::kind::EventKind::RoundEnd,
        ),
        drain::ReactionLane::BuffActs,
        Some(&[11]),
    )
    .unwrap();

    let steps = crate::engine::packet::timeline::project_test(&round_end.frames).unwrap();
    assert!(
        steps
            .iter()
            .any(|step| crate::test_support::find_step(step, 310201421).is_some())
    );
    assert_eq!(managers.buff.moxie_field(10, uid).unwrap().sampled, 5);
    assert!(managers.buff.has_buff_id(11, 310201231));
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].act_effect.len(), 1);
}

#[test]
fn attacker_cloth_skill_samples_credited_moxie_field_for_attackers_only() {
    crate::test_support::init_config();
    let unit = |uid, team, moxie| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        position: Some(1),
        current_hp: Some(1_000),
        ex_point: Some(moxie),
        ex_point_max: Some(30),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![unit(10, 1, 30)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 2, 30)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog =
        SkillEffectCatalog::from_roots(config::configs::get(), [30010202, 31571131], [31571007]);
    let mut determinism = RoundDeterminism::default();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let grant = |uid| {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: uid,
            target_uid: uid,
            buff_id: 31571007,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })))
    };
    let pay = |source_uid, amount: i32| RuleOp::PaySkillAction {
        action: SkillRequest {
            source_uid,
            skill_id: 31571131,
        },
        cost: ExPointCommand::Spend(ExPointChange {
            origin: CARD_PLAY_ORIGIN,
            source_uid,
            target_uid: source_uid,
            delta: -amount,
            config_effect: 0,
            effect_type: 0,
        }),
    };
    let cast_side_skill = |managers: &mut BattleManagers,
                           determinism: &mut RoundDeterminism,
                           mode: SkillExecutionMode| {
        let mut invocation = SkillInvocation::from(SkillRequest {
            source_uid: crate::engine::fight::rules::ATTACKER_SIDE_UID,
            skill_id: 30010202,
        });
        invocation.mode = mode;
        drain::run_skill(
            managers,
            &pool,
            &catalog,
            determinism,
            TargetContext::default(),
            invocation,
            crate::engine::skill::action::SkillModifiers::default(),
        )
        .unwrap()
    };

    drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [grant(10), grant(-1)],
    )
    .unwrap();
    let attacker_buff_uid = managers.buff.buff_id_uid(10, 31571007).unwrap();
    let defender_buff_uid = managers.buff.buff_id_uid(-1, 31571007).unwrap();

    // Credited == 0: cloth skill does not sample.
    let uncredited = cast_side_skill(&mut managers, &mut determinism, SkillExecutionMode::Cloth);
    assert_eq!(
        managers
            .buff
            .moxie_field(10, attacker_buff_uid)
            .unwrap()
            .sampled,
        0
    );
    assert!(uncredited.outcomes.iter().all(|outcome| !matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::BuffActInfoMarker(_)
    )));

    // Credited > 0 on both sides: side-owned Nested passive still does not sample,
    // while an attacker Cloth skill samples only the attacker holder.
    drain::run_command_group(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        TargetContext::default(),
        [pay(10, 5), pay(-1, 5)],
    )
    .unwrap();
    let nested = cast_side_skill(&mut managers, &mut determinism, SkillExecutionMode::Nested);
    assert_eq!(
        managers
            .buff
            .moxie_field(10, attacker_buff_uid)
            .unwrap()
            .sampled,
        0
    );
    assert!(nested.outcomes.iter().all(|outcome| !matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::BuffActInfoMarker(_)
    )));
    let credited = cast_side_skill(&mut managers, &mut determinism, SkillExecutionMode::Cloth);
    assert_eq!(
        managers
            .buff
            .moxie_field(10, attacker_buff_uid)
            .unwrap()
            .sampled,
        5
    );
    assert_eq!(
        managers
            .buff
            .moxie_field(-1, defender_buff_uid)
            .unwrap()
            .sampled,
        0
    );
    assert!(credited.outcomes.iter().any(|outcome| matches!(
        outcome,
        crate::engine::runtime::executor::RuleOutcome::BuffActInfoMarker(marker)
            if marker.target_uid == 10 && marker.buff_uid == attacker_buff_uid && marker.params == [5]
    )));
}
