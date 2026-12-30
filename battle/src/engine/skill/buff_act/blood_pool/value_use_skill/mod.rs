use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        gauge::{GaugeChangeKind, GaugeKind, GaugeOwner},
    },
    skill::{
        action::{SkillRequest, SkillStart},
        effect::SkillEffectCatalog,
        rule::output::{BattleCommand, RuleOp, ThresholdSkillCommand},
        subscriber::BuffActSubscriber,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [_, threshold, skill_id] if *threshold > 0 && *skill_id > 0)
}

pub fn rule_ops(
    managers: &BattleManagers,
    _catalog: &SkillEffectCatalog,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let BattleEvent::GaugeChanged(change) = event else {
        return None;
    };
    let GaugeOwner::Team(team) = change.key.owner else {
        return Some(Vec::new());
    };
    let progress_delta = change.progress_raw_delta;
    if change.key.kind != GaugeKind::Bloodtithe
        || change.kind != GaugeChangeKind::Value
        || team != subscriber.team_type
        || progress_delta <= 0
    {
        return Some(Vec::new());
    }
    let [required_buff_id, threshold, skill_id] = subscriber.args.as_slice() else {
        return None;
    };
    if !managers
        .buff
        .has_buff_id_or_type(subscriber.owner_uid, *required_buff_id)
    {
        return Some(Vec::new());
    }
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Gauge) {
        eprintln!(
            "bloodtithe threshold source_skill={} owner={} delta={} threshold={} emitted_skill={}",
            change.source_skill_id,
            subscriber.owner_uid,
            progress_delta,
            threshold.saturating_mul(1000),
            skill_id,
        );
    }
    let mut invocation: crate::engine::skill::action::SkillInvocation = SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id: *skill_id,
    }
    .into();
    invocation.start = if crate::engine::skill::buff_act::raspberry::owns_loss(change.origin) {
        SkillStart::AfterLossBatch
    } else if crate::engine::skill::buff_act::lost_hp_add_extra_blood_pool_value::owns_loss(
        change.origin,
    ) {
        SkillStart::Banked
    } else {
        SkillStart::AfterCurrentAction
    };
    Some(vec![RuleOp::Command(BattleCommand::ThresholdSkill(
        Box::new(ThresholdSkillCommand {
            owner_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            key: subscriber.key.definition,
            threshold: threshold.saturating_mul(1000),
            delta: progress_delta,
            invocation,
        }),
    ))])
}

pub fn action_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(crate::engine::manager::buff::ActiveBuffFeature, RuleOp)> {
    let BattleEvent::AllyAction(action) = event else {
        return Vec::new();
    };
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter_map(|feature| {
            if !feature.owner_alive
                || !crate::engine::skill::buff_act::is_kind(
                    &feature,
                    crate::engine::skill::buff_act::registry::BuffActKind::BloodValueUseSkill,
                )
            {
                return None;
            }
            let [_, required_buff_id, threshold, skill_id] = feature.values.as_slice() else {
                return None;
            };
            if *threshold <= 0
                || *skill_id <= 0
                || (action.source_uid == feature.owner_uid && action.skill_id == *skill_id)
                || !managers
                    .buff
                    .has_buff_id_or_type(feature.owner_uid, *required_buff_id)
            {
                return None;
            }
            let key = crate::engine::skill::buff_act::feature_command_origin(&feature)?.key;
            let scaled_threshold = threshold.saturating_mul(1000);
            if managers.rule_progress(feature.owner_uid, feature.buff_uid, key, scaled_threshold)
                < scaled_threshold
            {
                return None;
            }
            let invocation: crate::engine::skill::action::SkillInvocation = SkillRequest {
                source_uid: feature.owner_uid,
                skill_id: *skill_id,
            }
            .into();
            let op = RuleOp::Command(BattleCommand::ThresholdSkill(Box::new(
                ThresholdSkillCommand {
                    owner_uid: feature.owner_uid,
                    buff_uid: feature.buff_uid,
                    key,
                    threshold: scaled_threshold,
                    delta: 0,
                    invocation,
                },
            )));
            Some((feature, op))
        })
        .collect()
}

pub fn setup_rule_ops(
    managers: &BattleManagers,
    feature: &crate::engine::manager::buff::ActiveBuffFeature,
    key: crate::engine::skill::rule::DefinitionKey,
) -> Option<Vec<RuleOp>> {
    let [_, required_buff_id, threshold, skill_id] = feature.values.as_slice() else {
        return None;
    };
    if !managers
        .buff
        .has_buff_id_or_type(feature.owner_uid, *required_buff_id)
    {
        return Some(Vec::new());
    }
    let invocation: crate::engine::skill::action::SkillInvocation = SkillRequest {
        source_uid: feature.owner_uid,
        skill_id: *skill_id,
    }
    .into();
    Some(vec![RuleOp::Command(BattleCommand::ThresholdSkill(
        Box::new(ThresholdSkillCommand {
            owner_uid: feature.owner_uid,
            buff_uid: feature.buff_uid,
            key,
            threshold: threshold.saturating_mul(1000),
            delta: 0,
            invocation,
        }),
    ))])
}

#[cfg(test)]
mod tests;
