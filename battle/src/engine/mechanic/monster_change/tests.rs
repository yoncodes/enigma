use super::*;
use crate::engine::skill::rule::{CommandOrigin, DefinitionKey, RuleDomain};
use sonettobuf::{CardInfo, Fight, FightTeam};

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Behavior,
    key: DefinitionKey::new(40006, "MonsterChange"),
};

fn managers_with_ai_action() -> BattleManagers {
    crate::test_support::init_config();
    let entity = crate::engine::fight::defender::Defender::test_monster(251417, -7, 1, 2).unwrap();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_card(CardCommand::SetAiQueue(
            crate::engine::manager::card::CardSetAiQueue {
                origin: ORIGIN,
                cards: vec![CardInfo {
                    uid: Some(-7),
                    skill_id: Some(251401),
                    ..Default::default()
                }],
            },
        ))
        .unwrap();
    managers
}

fn command(reset_state: i32) -> MonsterChangeCommand {
    MonsterChangeCommand {
        cleanup: TransformCleanup::OnStateReset,
        entity: EntityCommand {
            origin: ORIGIN,
            source_uid: -7,
            target_uid: -7,
            operation: EntityOperation::Transform {
                model_id: 251407,
                parameters: [1000, reset_state],
            },
        },
    }
}

#[test]
fn reset_mode_invalidates_stale_ai_actions_and_resets_toughness() {
    let mut managers = managers_with_ai_action();

    let changes = execute(&mut managers, command(1)).unwrap();

    assert_eq!(changes.entity.entity.model_id, Some(251407));
    assert_eq!(changes.toughness.unwrap().target_uid, -7);
    let cards = changes.cards.unwrap();
    assert_eq!(cards.ai_invalidations.len(), 1);
    assert_eq!(cards.ai_invalidations[0].card_index, 1);
    assert_eq!(cards.ai_invalidations[0].team_type, 2);
    assert_eq!(cards.ai_invalidations[0].config_effect, 40006);
    assert!(managers.card.ai_queue().is_empty());
}

#[test]
fn preserve_mode_keeps_ai_actions_without_reset_markers() {
    let mut managers = managers_with_ai_action();

    let changes = execute(&mut managers, command(0)).unwrap();

    assert!(changes.toughness.is_none());
    assert!(changes.cards.is_none());
    assert_eq!(managers.card.ai_queue().len(), 1);
}

#[test]
fn clear_self_card_transform_preserves_state_and_invalidates_only_its_queue() {
    use crate::engine::manager::card::CardSetAiQueue;
    use sonettobuf::BuffInfo;

    crate::test_support::init_config();
    let mut boss =
        crate::engine::fight::defender::Defender::test_monster(900035101, -7, 1, 2).unwrap();
    boss.current_hp = Some(117);
    boss.ex_point = Some(2);
    boss.buffs.push(BuffInfo {
        buff_id: Some(7253500),
        uid: Some(8),
        from_uid: Some(-7),
        ..Default::default()
    });
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![boss],
            ..Default::default()
        }),
        ..Default::default()
    };
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(40008, "MonsterChangeClearSelfCard"),
    };

    for restore in [0, 1000] {
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::SetAiQueue(CardSetAiQueue {
                origin,
                cards: [-7, -8]
                    .into_iter()
                    .map(|uid| CardInfo {
                        uid: Some(uid),
                        skill_id: Some(716001013),
                        ..Default::default()
                    })
                    .collect(),
            }))
            .unwrap();
        let change = execute(
            &mut managers,
            MonsterChangeCommand {
                cleanup: TransformCleanup::ClearSelfCards,
                entity: EntityCommand {
                    origin,
                    source_uid: -7,
                    target_uid: -7,
                    operation: EntityOperation::Transform {
                        model_id: 900035102,
                        parameters: [restore, 0],
                    },
                },
            },
        )
        .unwrap();

        let expected_hp = if restore == 0 {
            117
        } else {
            managers.hp.max(-7)
        };
        assert_eq!(managers.hp.current(-7), expected_hp);
        assert_eq!(change.entity.entity.ex_point, Some(2));
        assert_eq!(
            managers.buff.snapshot(-7, 8).unwrap().buff_id,
            Some(7253500)
        );
        assert_eq!(managers.card.ai_queue().len(), 2);
        let cleanup = execute_cleanup(&mut managers, change.pending_cleanup.unwrap()).unwrap();
        assert_eq!(cleanup.toughness.target_uid, -7);
        let removed = cleanup.cards.unwrap().ai_invalidations;
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].config_effect, 40008);
        assert_eq!(removed[0].card.uid, Some(-7));
        assert_eq!(managers.card.ai_queue()[0].uid, Some(-8));
        assert_eq!(managers.card.ai_queue().len(), 1);
    }
}

#[test]
fn clear_self_card_route_restores_the_configured_hp_and_obeys_the_reset_flag() {
    use crate::engine::fight::defender::Defender;
    use sonettobuf::BuffInfo;
    crate::test_support::init_config();
    let mut original = Defender::test_monster(900035101, -7, 1, 2).unwrap();
    original.buffs.push(BuffInfo {
        uid: Some(8),
        buff_id: Some(7253500),
        from_uid: Some(-7),
        ..Default::default()
    });
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(40008, "MonsterChangeClearSelfCard"),
    };
    for (model, rate, reset) in [
        (106312004, 100, 1),
        (62115704, 200, 0),
        (61813501, 500, 1),
        (41816305, 1000, 1),
        (62111402, 0, 1),
        (900035102, 0, 0),
    ] {
        let mut boss = original.clone();
        boss.current_hp = Some(if rate == 0 { 117 } else { 0 });
        let mut managers = BattleManagers::seeded(&Fight {
            version: Some(7),
            defender: Some(FightTeam {
                entitys: vec![boss],
                ..Default::default()
            }),
            ..Default::default()
        });
        let before = managers.hp.current(-7);
        let change = execute(
            &mut managers,
            MonsterChangeCommand {
                cleanup: TransformCleanup::ClearSelfCards,
                entity: EntityCommand {
                    origin,
                    source_uid: -7,
                    target_uid: -7,
                    operation: EntityOperation::Transform {
                        model_id: model,
                        parameters: [rate, reset],
                    },
                },
            },
        )
        .unwrap();
        let max = managers.hp.max(-7);
        assert!(max > 0);
        let expected = (i64::from(before) + i64::from(max) * i64::from(rate) / 1000)
            .min(i64::from(max)) as i32;
        assert_eq!(managers.hp.current(-7), expected, "model {model}");
        assert_eq!(change.entity.entity.current_hp, Some(expected));
        assert_eq!(managers.entity.model_id(-7), Some(model));
        assert_eq!(managers.entity.team_type(-7), Some(2));
        assert_eq!(managers.buff.snapshot(-7, 8).is_some(), reset == 0);
        assert!(change.pending_cleanup.is_some());
        execute_cleanup(&mut managers, change.pending_cleanup.unwrap()).unwrap();
    }
}

#[test]
fn clear_self_card_transform_rejects_a_zero_owner_before_replacing_it() {
    crate::test_support::init_config();
    let boss = crate::engine::fight::defender::Defender::test_monster(900035101, 0, 1, 2).unwrap();
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![boss],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let original = managers.entity.snapshot(0);
    let mut transform = command(0);
    transform.cleanup = TransformCleanup::ClearSelfCards;
    transform.entity.target_uid = 0;
    assert_eq!(
        execute(&mut managers, transform),
        Err(MonsterChangeError::InvalidCommand)
    );
    assert_eq!(managers.entity.snapshot(0), original);
}
