use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffAccumulateActValue, BuffCommand, BuffRemove, BuffRemoveSelector},
    },
    skill::{
        action::{SkillInvocation, SkillRequest, SkillTarget},
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::request::SELECTED_TARGET_CODE,
    },
};

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::CastChannel)
        || event.kind() != EventKind::RoundStart
    {
        return None;
    }
    let [skill_id, _, target_code, round_count] = subscriber.args.as_slice() else {
        return None;
    };
    if *round_count <= 0 {
        return None;
    }
    let origin = super::command_origin(subscriber)?;
    let completed_ticks = managers
        .buff
        .act_value(subscriber.buff_uid, subscriber.key.definition.opcode)
        .saturating_add(1);
    if completed_ticks < *round_count {
        return Some(vec![RuleOp::Command(BattleCommand::Buff(
            BuffCommand::AccumulateActValue(BuffAccumulateActValue {
                origin,
                target_uid: subscriber.owner_uid,
                buff_uid: subscriber.buff_uid,
                act_id: subscriber.key.definition.opcode,
                delta: 1,
            }),
        ))]);
    }
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: *skill_id,
    });
    invocation.target = if *target_code == SELECTED_TARGET_CODE {
        SkillTarget::Configured
    } else {
        SkillTarget::LogicRule(*target_code)
    };
    Some(vec![
        RuleOp::Skill(invocation),
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
            origin,
            target_uid: subscriber.owner_uid,
            selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
        }))),
    ])
}

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    rule_ops(managers, subscriber, event).map(|ops| {
        ops.into_iter()
            .enumerate()
            .map(|(index, op)| match index {
                0 => super::BuffActRuleOp::subscriber(op),
                _ => super::BuffActRuleOp::separate_subscriber_from_owner(op),
            })
            .collect()
    })
}

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [skill_id, _, target_code, round_count]
        if *skill_id > 0 && *target_code > 0 && *round_count > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{event::subscription::SubscriptionKey, skill::rule::DefinitionKey};

    fn channel_subscriber(target_code: i32, round_count: i32) -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid: 10,
            source_uid: 10,
            buff_uid: 20,
            buff_id: 30,
            team_type: 2,
            owner_alive: true,
            amount: 1,
            key: SubscriptionKey::new(
                EventKind::RoundStart,
                DefinitionKey::new(731, "CastChannel"),
            ),
            act_type: "CastChannel".to_owned(),
            effect_time: 1041,
            effect_condition: 0,
            args: vec![40, 1, target_code, round_count],
            raw: format!("731#40#1#{target_code}#{round_count}"),
        }
    }

    #[test]
    fn round_start_casts_then_removes_the_channel() {
        let managers = BattleManagers::default();
        let subscriber = channel_subscriber(210, 1);

        assert!(matches!(
            rule_ops(&managers, &subscriber, &BattleEvent::RoundStart).as_deref(),
            Some([
                RuleOp::Skill(SkillInvocation {
                    plan: SkillRequest {
                        source_uid: 10,
                        skill_id: 40,
                    },
                    target: SkillTarget::LogicRule(210),
                    ..
                }),
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    target_uid: 10,
                    selector: BuffRemoveSelector::Uid(20),
                    ..
                })))
            ])
        ));

        let configured_target = channel_subscriber(SELECTED_TARGET_CODE, 1);
        assert!(matches!(
            rule_ops(&managers, &configured_target, &BattleEvent::RoundStart).as_deref(),
            Some([
                RuleOp::Skill(SkillInvocation {
                    plan: SkillRequest {
                        source_uid: 10,
                        skill_id: 40,
                    },
                    target: SkillTarget::Configured,
                    ..
                }),
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    target_uid: 10,
                    selector: BuffRemoveSelector::Uid(20),
                    ..
                })))
            ])
        ));
    }

    #[test]
    fn multi_tick_channel_counts_privately_before_releasing() {
        let fight = sonettobuf::Fight {
            defender: Some(sonettobuf::FightTeam {
                entitys: vec![sonettobuf::FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(2),
                    current_hp: Some(100),
                    buffs: vec![sonettobuf::BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let subscriber = channel_subscriber(210, 2);

        let first_tick = rule_ops(&managers, &subscriber, &BattleEvent::RoundStart).unwrap();
        assert!(matches!(
            first_tick.as_slice(),
            [RuleOp::Command(BattleCommand::Buff(
                BuffCommand::AccumulateActValue(BuffAccumulateActValue {
                    target_uid: 10,
                    buff_uid: 20,
                    act_id: 731,
                    delta: 1,
                    ..
                })
            ))]
        ));
        let RuleOp::Command(BattleCommand::Buff(command)) = first_tick.into_iter().next().unwrap()
        else {
            unreachable!();
        };
        managers.execute_buff(command).unwrap();
        assert_eq!(managers.buff.act_value(20, 731), 1);

        assert!(matches!(
            rule_ops(&managers, &subscriber, &BattleEvent::RoundStart).as_deref(),
            Some([
                RuleOp::Skill(SkillInvocation {
                    plan: SkillRequest {
                        source_uid: 10,
                        skill_id: 40,
                    },
                    target: SkillTarget::LogicRule(210),
                    ..
                }),
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    target_uid: 10,
                    selector: BuffRemoveSelector::Uid(20),
                    ..
                })))
            ])
        ));
        assert!(!supports(&[40, 1, 210, 0]));
    }
}
