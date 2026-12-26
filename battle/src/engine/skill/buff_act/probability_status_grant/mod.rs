use std::collections::HashMap;

use crate::engine::{
    event::payload::BattleEvent,
    manager::buff::{BuffCommand, BuffGrant, BuffStatus},
    runtime::record::FramePath,
    skill::{
        buff_act::{
            self, BuffActRuleOp,
            registry::{ParsedBuffAct, RuntimeContext},
        },
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Application {
    pub(crate) source_uid: i64,
    pub(crate) target_uid: i64,
    pub(crate) status: BuffStatus,
}

#[derive(Default)]
pub(crate) struct Tally {
    actions: HashMap<FramePath, Vec<Application>>,
}

impl Tally {
    pub(crate) fn record(
        &mut self,
        path: FramePath,
        events: &[BattleEvent],
        catalog: crate::catalog::BattleCatalog,
    ) {
        let mut applications = events.iter().filter_map(|event| {
            let (BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change)) = event else {
                return None;
            };
            if change.after_amount <= change.before_amount {
                return None;
            }
            let status = catalog
                .buff_status(change.buff_id)
                .filter(|status| status.is_bad())?;
            Some(Application {
                source_uid: change.source_uid,
                target_uid: change.target_uid,
                status,
            })
        });
        if let Some(first) = applications.next() {
            self.actions
                .entry(path)
                .or_default()
                .extend(std::iter::once(first).chain(applications));
        }
    }

    pub(crate) fn take(&mut self, path: &[usize]) -> Option<Vec<Application>> {
        self.actions.remove(path)
    }
}

fn grant(args: &[i32]) -> Option<(i32, i32, &[i32])> {
    let [chance, buff_id, categories @ ..] = args else {
        return None;
    };
    if !(1..1000).contains(chance)
        || *buff_id <= 0
        || categories.is_empty()
        || !categories
            .iter()
            .all(|id| BuffStatus::from_id(*id).is_bad())
    {
        return None;
    }
    Some((*chance, *buff_id, categories))
}

pub(crate) fn replay_spec(game: &'static config::GameDB, carrier: i32) -> Option<(i32, Vec<i32>)> {
    let tokens = crate::catalog::BattleCatalog::new(game).buff_feature_tokens(carrier);
    let mut rules = tokens.iter().filter_map(|raw| {
        let feature = buff_act::registry::resolve_feature(Some(game), raw)?;
        if feature.kind != Some(buff_act::registry::BuffActKind::ProbabilityStatusGrant) {
            return None;
        }
        let (_, buff_id, categories) = grant(&feature.args)?;
        Some((buff_id, categories.to_vec()))
    });
    let spec = rules.next()?;
    rules.next().is_none().then_some(spec)
}

pub(crate) fn supports(args: &[i32]) -> bool {
    grant(args).is_some()
}

pub(crate) fn parse_args(fields: &[String]) -> Option<Vec<i32>> {
    let [chance, buff, categories] = fields else {
        return None;
    };
    let mut parsed = vec![chance.parse().ok()?, buff.parse().ok()?];
    parsed.extend(
        categories
            .split(',')
            .map(|id| id.parse().ok())
            .collect::<Option<Vec<i32>>>()?,
    );
    supports(&parsed).then_some(parsed)
}

pub(crate) fn references(_: Option<&config::GameDB>, feature: &ParsedBuffAct) -> RuleReferences {
    RuleReferences {
        buffs: grant(&feature.args)
            .map(|(_, buff, _)| buff)
            .into_iter()
            .collect(),
        ..Default::default()
    }
}

pub(crate) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let BattleEvent::AllyAction(action) = context.event? else {
        return None;
    };
    if context.subscriber.owner_uid != action.source_uid {
        return Some(Vec::new());
    }
    let (chance, buff_id, categories) = grant(&context.subscriber.args)?;
    let origin = buff_act::command_origin(context.subscriber)?;
    let team = context.pool.team_type(action.source_uid)?;
    let eligible = action
        .status_applications
        .iter()
        .flat_map(|applications| applications.iter())
        .filter(|application| {
            application.source_uid == action.source_uid
                && categories.contains(&(application.status as i32))
                && context
                    .pool
                    .team_type(application.target_uid)
                    .is_some_and(|target_team| target_team != team)
                && context.managers.hp.current(application.target_uid) > 0
        });
    let recipients = context
        .determinism
        .take_status_grants(
            action.source_uid,
            action.skill_id,
            context.subscriber.source_uid,
            context.subscriber.buff_id,
            eligible
                .clone()
                .map(|application| (application.target_uid, application.status as i32)),
        )
        .unwrap_or_else(|| {
            eligible
                .filter(|_| context.determinism.roll_permille(chance))
                .map(|application| application.target_uid)
                .collect()
        });
    let mut grouped: Vec<(i64, usize)> = Vec::new();
    for target_uid in recipients {
        if let Some((_, count)) = grouped.iter_mut().find(|(uid, _)| *uid == target_uid) {
            *count += 1;
        } else {
            grouped.push((target_uid, 1));
        }
    }
    let child_copies = crate::engine::manager::buff::grants_stacks_as_copies(buff_id);
    Some(
        grouped
            .into_iter()
            .flat_map(|(target_uid, count)| {
                let single = BuffGrant {
                    origin,
                    source_uid: action.source_uid,
                    target_uid,
                    buff_id,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                };
                (0..count).map(move |index| {
                    let command = if index > 0 && child_copies {
                        BuffCommand::GrantUsingChildUid(single)
                    } else {
                        BuffCommand::Grant(single)
                    };
                    BuffActRuleOp::subscriber_from_applier(RuleOp::Command(BattleCommand::Buff(
                        command,
                    )))
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests;
