use super::*;
use crate::engine::{
    event::{kind::EventKind, subscription::SubscriptionKey},
    skill::{
        action::{SkillActionEvent, SkillExecutionMode},
        buff_act::{BuffActFrameScope, BuffActFrameSource},
        rule::DefinitionKey,
    },
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn grants_configured_buffs_to_enemy_and_allies_then_removes_carrier() {
    crate::test_support::init_config();
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100),
        ..Default::default()
    };
    let mut owner = entity(10);
    owner.buffs.push(BuffInfo {
        uid: Some(22),
        buff_id: Some(30091120),
        from_uid: Some(10),
        layer: Some(2),
        count: Some(1),
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![owner, entity(11)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1), entity(-2), entity(-3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 22,
        buff_id: 30091120,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::SkillAction,
            DefinitionKey::new(850, "AddBuffBoth"),
        ),
        act_type: "AddBuffBoth".to_owned(),
        effect_time: 208,
        effect_condition: 0,
        args: vec![300901412, 101, 30091111],
        raw: "850#300901412#101#30091111".to_owned(),
    };
    let event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 1,
        target_uid: -1,
        target_uids: vec![-1, -2, -3],
        attacked_target_uids: vec![-2, 11, -3],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 0,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });

    let grant_ops = scoped_rule_ops(
        &managers,
        &pool,
        &mut Default::default(),
        &subscriber,
        &event,
    )
    .unwrap();
    let grants = grant_ops
        .iter()
        .filter_map(|scoped| match &scoped.op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => {
                assert_eq!(scoped.scope, BuffActFrameScope::SubscriberFrame);
                assert_eq!(scoped.source, BuffActFrameSource::Owner);
                assert!(scoped.group_with_siblings);
                Some((grant.target_uid, grant.buff_id, grant.amount))
            }
            _ => None,
        })
        .collect::<Vec<_>>();

    assert_eq!(
        grants,
        vec![
            (-2, 300901412, None),
            (-3, 300901412, None),
            (10, 30091111, None),
            (11, 30091111, None),
            (-2, 300901412, None),
            (-3, 300901412, None),
            (10, 30091111, None),
            (11, 30091111, None)
        ]
    );
    assert_eq!(grant_ops.len(), 8);

    let mut hit_passives = event.clone();
    let BattleEvent::SkillAction(action) = &mut hit_passives else {
        unreachable!()
    };
    action.phase = SkillPhase::HitPassives;
    let consume_ops = scoped_rule_ops(
        &managers,
        &pool,
        &mut Default::default(),
        &subscriber,
        &hit_passives,
    )
    .unwrap();
    assert_eq!(consume_ops.len(), 1);
    let consume = consume_ops.last().expect("trailing depletion op");
    assert_eq!(consume.scope, BuffActFrameScope::SubscriberFrame);
    assert_eq!(consume.source, BuffActFrameSource::Owner);
    assert!(!consume.group_with_siblings);
    assert!(matches!(
        consume.op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeCount(
            BuffConsume {
                target_uid: 10,
                selector: BuffSelector::Uid(22),
                amount: 1,
                depleted: DepletedBuff::Remove,
                ..
            }
        )))
    ));
    let ops = grant_ops.into_iter().chain(consume_ops).collect::<Vec<_>>();

    let mut non_attack = event.clone();
    let BattleEvent::SkillAction(action) = &mut non_attack else {
        unreachable!()
    };
    action.is_attack = false;
    assert!(
        scoped_rule_ops(
            &managers,
            &pool,
            &mut Default::default(),
            &subscriber,
            &non_attack,
        )
        .unwrap()
        .is_empty()
    );

    let mut ally_attack = event.clone();
    let BattleEvent::SkillAction(action) = &mut ally_attack else {
        unreachable!()
    };
    action.source_uid = 11;
    assert!(
        scoped_rule_ops(
            &managers,
            &pool,
            &mut Default::default(),
            &subscriber,
            &ally_attack,
        )
        .unwrap()
        .is_empty()
    );

    let mut wrong_phase = event;
    let BattleEvent::SkillAction(action) = &mut wrong_phase else {
        unreachable!()
    };
    action.phase = SkillPhase::AfterHit;
    assert!(
        scoped_rule_ops(
            &managers,
            &pool,
            &mut Default::default(),
            &subscriber,
            &wrong_phase,
        )
        .unwrap()
        .is_empty()
    );

    let mut removal = None;
    for scoped in ops {
        let RuleOp::Command(BattleCommand::Buff(command)) = scoped.op else {
            panic!("Duality Potion should emit buff commands");
        };
        let changes = managers.execute_buff(command).unwrap();
        if let Some(removed) = changes.change.removed.into_iter().next() {
            removal = Some(removed);
        }
    }
    let removed = removal.expect("depleting count removes Duality Potion");
    assert_eq!(removed.buff.uid, Some(22));
    assert_eq!(removed.buff.layer, Some(2));
    assert_eq!(removed.buff.count, Some(0));
    assert_eq!(removed.config_effect, 0);
    for target_uid in [-2, -3] {
        assert_eq!(
            managers
                .buff
                .active_for(target_uid)
                .filter(|buff| buff.buff_id == Some(300901412))
                .count(),
            2
        );
    }
    for target_uid in [10, 11] {
        let cure = managers
            .buff
            .active_for(target_uid)
            .find(|buff| buff.buff_id == Some(30091111))
            .unwrap();
        assert_eq!(cure.layer, Some(2));
    }
    assert!(
        managers
            .buff
            .active_for(10)
            .all(|buff| buff.uid != Some(22))
    );
}

#[test]
fn duality_potion_includes_attacked_special_enemies_and_excludes_reserves() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1_000),
                buffs: vec![BuffInfo {
                    uid: Some(22),
                    buff_id: Some(30091120),
                    from_uid: Some(10),
                    count: Some(1),
                    layer: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            sp_entitys: vec![FightEntityInfo {
                uid: Some(-6),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            sub_entitys: vec![FightEntityInfo {
                uid: Some(-9),
                team_type: Some(2),
                current_hp: Some(1_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 22,
        buff_id: 30091120,
        team_type: 1,
        owner_alive: true,
        amount: 2,
        key: SubscriptionKey::new(
            EventKind::SkillAction,
            DefinitionKey::new(850, "AddBuffBoth"),
        ),
        act_type: "AddBuffBoth".to_owned(),
        effect_time: 208,
        effect_condition: 0,
        args: vec![300901412, 101, 30091111],
        raw: "850#300901412#101#30091111".to_owned(),
    };
    let event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 1,
        skill_id: 30090114,
        target_uid: -6,
        target_uids: vec![-6, -2, -9],
        attacked_target_uids: vec![-6, -2, -9],
        phase: SkillPhase::AfterDamage,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 2,
        effect_tag: 2,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 100,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Box::default(),
    });

    let ops = scoped_rule_ops(
        &managers,
        &pool,
        &mut Default::default(),
        &subscriber,
        &event,
    )
    .unwrap();
    let enemy_targets: Vec<i64> = ops
        .iter()
        .filter_map(|scoped| match &scoped.op {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.buff_id == 300901412 =>
            {
                Some(grant.target_uid)
            }
            _ => None,
        })
        .collect();
    assert_eq!(enemy_targets, vec![-6, -2, -6, -2]);
}
