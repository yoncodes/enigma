use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector},
    },
    skill::{
        buff_act::{BuffActRuleOp, registry::BuffActKind, registry::ParsedBuffAct},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        subscriber::BuffActSubscriber,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ChannelSpec {
    add_buff: i32,
    layers: i32,
    threshold: i32,
    replace_buff: i32,
}

impl ChannelSpec {
    fn parse(args: &[i32]) -> Option<Self> {
        let &[add_buff, layers, threshold, replace_buff] = args else {
            return None;
        };
        (add_buff > 0 && layers > 0 && threshold > 0 && replace_buff > 0).then_some(Self {
            add_buff,
            layers,
            threshold,
            replace_buff,
        })
    }
}

pub fn supports(args: &[i32]) -> bool {
    ChannelSpec::parse(args).is_some()
}

pub fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    let Some(spec) = ChannelSpec::parse(&feature.args) else {
        return RuleReferences::default();
    };
    RuleReferences {
        buffs: vec![spec.add_buff, spec.replace_buff],
        ..Default::default()
    }
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::ChantAddBuffAndReplace) {
        return None;
    }
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let spec = ChannelSpec::parse(&subscriber.args)?;
    let origin = super::command_origin(subscriber)?;

    match event {
        BattleEvent::Kind(EventKind::SmallRoundEnd) => {
            Some(vec![BuffActRuleOp::subscriber_from_owner(RuleOp::Command(
                BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: subscriber.owner_uid,
                    target_uid: subscriber.owner_uid,
                    buff_id: spec.add_buff,
                    amount: Some(spec.layers),
                    occurrences: 1,
                    child_uid_reservations: 0,
                })),
            ))])
        }
        BattleEvent::RoundStart => {
            if managers
                .buff
                .buff_id_or_type_amount(subscriber.owner_uid, spec.add_buff)
                < spec.threshold
            {
                return Some(Vec::new());
            }
            Some(vec![
                BuffActRuleOp::subscriber_from_owner(RuleOp::Command(BattleCommand::Buff(
                    BuffCommand::GrantUsingChildUid(BuffGrant {
                        origin,
                        source_uid: subscriber.owner_uid,
                        target_uid: subscriber.owner_uid,
                        buff_id: spec.replace_buff,
                        amount: None,
                        occurrences: 1,
                        child_uid_reservations: 0,
                    }),
                ))),
                BuffActRuleOp::separate_subscriber_from_owner(RuleOp::Command(
                    BattleCommand::Buff(BuffCommand::EndChannel(BuffRemove {
                        origin,
                        target_uid: subscriber.owner_uid,
                        selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
                    })),
                )),
            ])
        }
        _ => Some(Vec::new()),
    }
}

#[cfg(test)]
mod tests;
