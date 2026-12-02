use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffGrant},
        gauge::{GaugeCommand, GaugeKey, GaugeKind, GaugeOperation},
    },
    skill::{
        behavior::{
            BehaviorOpContext,
            classify::BehaviorKind,
            registry::{BehaviorHandler, OutputOwner},
        },
        effect::ParsedBehavior,
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let origin = super::command_origin(behavior)?;
        if matches!(
            behavior.spec.kind,
            BehaviorKind::ConsumeBloodAddBuff | BehaviorKind::ConsumeBloodAddBuff2
        ) {
            let spend = ConsumeBloodAddBuff::from_behavior(behavior)?;
            let gauge_key = crate::engine::mechanic::bloodtithe::rule::key(context.source_team);
            return Some(vec![RuleOp::Command(BattleCommand::BloodtitheSpend(
                crate::engine::mechanic::bloodtithe::spend::SpendCommand {
                    gauge: GaugeCommand::new(
                        origin,
                        gauge_key,
                        GaugeOperation::ChangeValue { delta: -spend.cost },
                    )
                    .attributed_to(context.target_uid, 0)
                    .caused_by_skill(context.active_skill_id),
                    buff: BuffCommand::Grant(BuffGrant {
                        origin,
                        source_uid: context.source_uid,
                        target_uid: context.target_uid,
                        buff_id: spend.buff_id,
                        amount: spend.grant_amount(),
                        occurrences: 1,
                        child_uid_reservations: 0,
                    }),
                },
            ))]);
        }
        let mutation = SharedPoolMutation::from_behavior(behavior, context.source_team)?;
        let mut command = GaugeCommand::new(origin, mutation.key, mutation.operation)
            .attributed_to(
                context.source_uid,
                mutation.key.kind.shared_pool_config_effect(),
            )
            .caused_by_skill(context.active_skill_id);
        if let Some(raw_delta) = mutation.raw_delta {
            command = command.with_raw_delta(raw_delta);
        }
        if let Some(progress_raw_delta) = mutation.progress_raw_delta {
            command = command.with_progress_raw_delta(progress_raw_delta);
        }
        Some(route_shared_pool_change(context.managers, command))
    }

    fn output_owner(_: &ParsedBehavior, op: &RuleOp, _: usize) -> Option<OutputOwner> {
        let RuleOp::Command(BattleCommand::Gauge(command)) = op else {
            return None;
        };
        (command.key.kind == GaugeKind::Bloodtithe
            && matches!(command.operation, GaugeOperation::ChangeValue { delta } if delta > 0))
        .then_some(OutputOwner::TriggerParent)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        references(behavior)
    }
}

fn references(behavior: &ParsedBehavior) -> RuleReferences {
    RuleReferences {
        skills: Vec::new(),
        buffs: matches!(
            behavior.spec.kind,
            BehaviorKind::ConsumeBloodAddBuff | BehaviorKind::ConsumeBloodAddBuff2
        )
        .then(|| behavior.arg(1))
        .flatten()
        .into_iter()
        .collect(),
        models: Vec::new(),
        summons: Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConsumeBloodAddBuff {
    pub cost: i32,
    pub buff_id: i32,
    pub count: i32,
}

impl ConsumeBloodAddBuff {
    pub fn from_behavior(behavior: &ParsedBehavior) -> Option<Self> {
        if !matches!(
            behavior.spec.kind,
            BehaviorKind::ConsumeBloodAddBuff | BehaviorKind::ConsumeBloodAddBuff2
        ) {
            return None;
        }

        let cost = behavior.arg(0)?;
        let buff_id = behavior.arg(1)?;
        let count = behavior.arg(2).unwrap_or(1);
        (cost > 0 && buff_id > 0 && count > 0).then_some(Self {
            cost,
            buff_id,
            count,
        })
    }

    fn grant_amount(self) -> Option<i32> {
        crate::engine::manager::buff::BuffManager::configured_accepts_explicit_grant_amount(
            self.buff_id,
        )
        .then_some(self.count)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SharedPoolMutation {
    key: GaugeKey,
    operation: GaugeOperation,
    raw_delta: Option<i32>,
    progress_raw_delta: Option<i32>,
}

impl SharedPoolMutation {
    fn from_behavior(behavior: &ParsedBehavior, team: i32) -> Option<Self> {
        let raw_amount = behavior.arg(0)?;
        match behavior.spec.kind {
            BehaviorKind::BloodPoolMaxChange => Some(Self {
                key: crate::engine::mechanic::bloodtithe::rule::key(team),
                operation: GaugeOperation::ChangeMax { delta: raw_amount },
                raw_delta: None,
                progress_raw_delta: None,
            }),
            BehaviorKind::BloodPoolValueChange => {
                let kind =
                    GaugeKind::from_shared_pool_config_effect(behavior.arg(1).unwrap_or_default())?;
                let key = match kind {
                    GaugeKind::Bloodtithe => crate::engine::mechanic::bloodtithe::rule::key(team),
                    GaugeKind::LingeringGlow => crate::engine::mechanic::lingering_glow::key(team),
                    GaugeKind::TeamEnergy | GaugeKind::ImpromptuInspiration => return None,
                };
                let (delta, raw_delta) = match kind {
                    GaugeKind::LingeringGlow => (raw_amount / 1000, Some(raw_amount)),
                    GaugeKind::Bloodtithe => (raw_amount, None),
                    GaugeKind::TeamEnergy | GaugeKind::ImpromptuInspiration => return None,
                };
                Some(Self {
                    key,
                    operation: GaugeOperation::ChangeValue { delta },
                    raw_delta,
                    progress_raw_delta: raw_delta.filter(|_| kind == GaugeKind::LingeringGlow),
                })
            }
            _ => None,
        }
    }
}

pub(super) fn supports_shared_pool_mutation(behavior: &ParsedBehavior) -> bool {
    SharedPoolMutation::from_behavior(behavior, 1).is_some()
}

pub(super) fn supports_consume_blood_add_buff(behavior: &ParsedBehavior) -> bool {
    ConsumeBloodAddBuff::from_behavior(behavior).is_some()
}

fn route_shared_pool_change(
    managers: &crate::engine::manager::BattleManagers,
    command: GaugeCommand,
) -> Vec<RuleOp> {
    if matches!(command.operation, GaugeOperation::ChangeValue { .. })
        && managers.gauge.get(command.key).is_none()
    {
        return Vec::new();
    }
    match command.key.kind {
        GaugeKind::Bloodtithe => {
            crate::engine::mechanic::bloodtithe::rule::value_change_rule_ops(command)
        }
        GaugeKind::LingeringGlow => {
            crate::engine::mechanic::lingering_glow::value_change_rule_ops(managers, command)
        }
        GaugeKind::TeamEnergy | GaugeKind::ImpromptuInspiration => {
            vec![RuleOp::Command(BattleCommand::Gauge(command))]
        }
    }
}

#[cfg(test)]
mod tests;
