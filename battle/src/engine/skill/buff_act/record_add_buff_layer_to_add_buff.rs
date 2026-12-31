use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffAccumulateActValue, BuffCommand, BuffGrant},
    },
    skill::{
        buff_act::{
            BuffActRuleOp,
            registry::{BuffActKind, ParsedBuffAct},
        },
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [threshold, watched_buff_id, granted_buff_id]
            if *threshold > 0 && *watched_buff_id > 0 && *granted_buff_id > 0
    )
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    let mut refs = RuleReferences::default();
    if let [threshold, watched_buff_id, granted_buff_id] = feature.args.as_slice()
        && *threshold > 0
        && *watched_buff_id > 0
        && *granted_buff_id > 0
    {
        refs.buffs.push(*watched_buff_id);
        refs.buffs.push(*granted_buff_id);
    }
    refs
}

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::RecordAddBuffLayerToAddBuff)
        || !supports(&subscriber.args)
    {
        return None;
    }
    let [threshold, watched_buff_id, granted_buff_id] = subscriber.args.as_slice() else {
        return None;
    };
    let origin = super::command_origin(subscriber)?;
    let act_id = subscriber.key.definition.opcode;
    match event {
        BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change) => {
            if change.target_uid != subscriber.owner_uid || change.buff_id != *watched_buff_id {
                return Some(Vec::new());
            }
            let gained = change.after_amount.saturating_sub(change.before_amount);
            if gained <= 0 {
                return Some(Vec::new());
            }
            Some(vec![BuffActRuleOp::causing(RuleOp::Command(
                BattleCommand::Buff(BuffCommand::AccumulateActValue(BuffAccumulateActValue {
                    origin,
                    target_uid: subscriber.owner_uid,
                    buff_uid: subscriber.buff_uid,
                    act_id,
                    delta: gained,
                })),
            ))])
        }
        BattleEvent::Kind(EventKind::RoundEndAfterSettlement) => {
            if !subscriber.owner_alive {
                return Some(Vec::new());
            }
            let recorded = managers.buff.act_value(subscriber.buff_uid, act_id);
            if recorded < *threshold {
                return Some(Vec::new());
            }
            let groups = recorded / *threshold;
            let spend = BuffCommand::AccumulateActValue(BuffAccumulateActValue {
                origin,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                act_id,
                delta: -(groups * threshold),
            });
            let grant = BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: subscriber.owner_uid,
                target_uid: subscriber.owner_uid,
                buff_id: *granted_buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            });
            // Settle every complete group now. Each grant follows the reward's own stacking rules.
            let mut ops = vec![BuffActRuleOp::subscriber(RuleOp::Command(
                BattleCommand::Buff(spend),
            ))];
            ops.extend((0..groups).map(|_| {
                BuffActRuleOp::subscriber(RuleOp::Command(BattleCommand::Buff(grant.clone())))
            }));
            Some(ops)
        }
        _ => Some(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::{
        event::{payload::BuffChangeEvent, subscription::SubscriptionKey},
        skill::rule::DefinitionKey,
    };

    fn subscriber() -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid: 10,
            source_uid: 10,
            buff_uid: 1002,
            buff_id: 30650203,
            team_type: 1,
            owner_alive: true,
            amount: 1,
            key: SubscriptionKey::new(
                EventKind::RoundEndAfterSettlement,
                DefinitionKey::new(10009, "RecordAddBuffLayerToAddBuff"),
            ),
            act_type: "RecordAddBuffLayerToAddBuff".into(),
            effect_time: 304,
            effect_condition: 0,
            args: vec![8, 30650201, 30650205],
            raw: "10009#8#30650201#30650205".into(),
        }
    }

    fn seeded_managers() -> BattleManagers {
        crate::test_support::init_config();
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(1002),
                        buff_id: Some(30650203),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        BattleManagers::seeded(&fight)
    }

    fn layer_change(buff_id: i32, before: i32, after: i32) -> BuffChangeEvent {
        BuffChangeEvent {
            source_uid: 10,
            target_uid: 10,
            buff_uid: 1100,
            buff_id,
            before_amount: before,
            after_amount: after,
            added_totals: None,
            act_id: 0,
            act_value: 0,
            replaced_fixed_max_hp: None,
            replaced_buff_id: None,
            depleted_by: None,
            expiry: Default::default(),
        }
    }

    #[test]
    fn validates_exact_three_positive_args_and_references() {
        assert!(supports(&[8, 30650201, 30650205]));
        assert!(!supports(&[0, 30650201, 30650205]));
        assert!(!supports(&[8, 30650201]));
        let parsed = ParsedBuffAct {
            raw: "10009#8#30650201#30650205".into(),
            raw_cells: vec![
                "10009".into(),
                "8".into(),
                "30650201".into(),
                "30650205".into(),
            ],
            raw_args: vec!["8".into(), "30650201".into(), "30650205".into()],
            act_id: Some(10009),
            values: vec![10009, 8, 30650201, 30650205],
            args: vec![8, 30650201, 30650205],
            act_type: "RecordAddBuffLayerToAddBuff".into(),
            effect_time: 304,
            effect_condition: 0,
            kind: Some(BuffActKind::RecordAddBuffLayerToAddBuff),
            arguments_supported: true,
            parse_error: None,
            definition: None,
        };
        let refs = references(None, &parsed);
        assert_eq!(refs.buffs, vec![30650201, 30650205]);
    }

    #[test]
    fn records_positive_watched_layer_gains_and_grants_reward_at_round_end_after_settlement() {
        let mut managers = seeded_managers();
        let sub = subscriber();

        // Unrelated buff and layer decrease are ignored.
        assert!(
            scoped_rule_ops(
                &managers,
                &sub,
                &BattleEvent::BuffAdded(layer_change(30650204, 0, 5)),
            )
            .unwrap()
            .is_empty()
        );
        assert!(
            scoped_rule_ops(
                &managers,
                &sub,
                &BattleEvent::BuffChanged(layer_change(30650201, 5, 3)),
            )
            .unwrap()
            .is_empty()
        );

        // Gain 5 layers -> below threshold (8) at RoundEndAfterSettlement.
        let add_ops = scoped_rule_ops(
            &managers,
            &sub,
            &BattleEvent::BuffAdded(layer_change(30650201, 0, 5)),
        )
        .unwrap();
        assert_eq!(add_ops.len(), 1);
        let RuleOp::Command(BattleCommand::Buff(cmd)) = add_ops[0].op.clone() else {
            panic!("expected BuffCommand::AccumulateActValue");
        };
        managers.execute_buff(cmd).unwrap();
        assert_eq!(managers.buff.act_value(1002, 10009), 5);
        assert!(
            scoped_rule_ops(
                &managers,
                &sub,
                &BattleEvent::Kind(EventKind::RoundEndAfterSettlement),
            )
            .unwrap()
            .is_empty()
        );

        // Gain 4 more layers (5 -> 9 >= 8) -> RoundEndAfterSettlement deducts 8 and grants 30650205.
        let update_ops = scoped_rule_ops(
            &managers,
            &sub,
            &BattleEvent::BuffChanged(layer_change(30650201, 5, 9)),
        )
        .unwrap();
        assert_eq!(update_ops.len(), 1);
        let RuleOp::Command(BattleCommand::Buff(cmd)) = update_ops[0].op.clone() else {
            panic!("expected BuffCommand::AccumulateActValue");
        };
        managers.execute_buff(cmd).unwrap();
        assert_eq!(managers.buff.act_value(1002, 10009), 9);

        let settle_ops = scoped_rule_ops(
            &managers,
            &sub,
            &BattleEvent::Kind(EventKind::RoundEndAfterSettlement),
        )
        .unwrap();
        assert_eq!(settle_ops.len(), 2);
        for op in settle_ops {
            let RuleOp::Command(BattleCommand::Buff(cmd)) = op.op else {
                panic!("expected BuffCommand");
            };
            managers.execute_buff(cmd).unwrap();
        }
        assert_eq!(managers.buff.act_value(1002, 10009), 1);
        assert!(managers.buff.has_buff_id(10, 30650205));
    }
}
