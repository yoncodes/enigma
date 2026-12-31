use super::*;

pub fn transaction_publication(
    feature: &ActiveBuffFeature,
    op: &RuleOp,
    event: &BattleEvent,
    managers: &BattleManagers,
) -> Option<crate::engine::event::subscription::PublicationPhase> {
    use crate::engine::event::{payload::BuffExpiry, subscription::PublicationPhase};

    if matches!(op, RuleOp::BuffFeatureMarker(_)) {
        return Some(PublicationPhase::AfterPublish);
    }
    if let BattleEvent::BuffRemoved(change) = event
        && let BuffExpiry::Duration(stage) = change.expiry
        && let Some(phase) = registry::expiry_publication(&feature.values, &feature.act_type, stage)
    {
        return Some(phase);
    }
    let definition = registry::find(feature.act_id()?, &feature.act_type)?;
    if matches!(event, BattleEvent::BuffRemoved(_))
        && let Some(phase) = definition.transaction.replacement_publication
        && managers
            .buff
            .replacement_uid(
                feature.source_uid,
                feature.owner_uid,
                feature.buff_id,
                feature.buff_uid,
            )
            .is_some()
    {
        return Some(phase);
    }
    Some(registry::runtime_publication(
        feature.act_id()?,
        &feature.act_type,
        event.kind(),
    ))
}

#[cfg(test)]
pub fn transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    transaction_rule_ops_for(managers, event, |_| true)
}

pub fn transaction_rule_ops_for(
    managers: &BattleManagers,
    event: &BattleEvent,
    accepts: impl Fn(&registry::BuffActDefinition) -> bool,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let mut ops = Vec::new();
    let definitions =
        registry::transaction_definitions(event.kind()).filter(|definition| accepts(definition));
    let mut emit = |definition: &registry::BuffActDefinition| {
        ops.extend(definition
            .transaction
            .handler
            .expect("a transaction route has a handler")(
            managers, event
        ));
    };
    if ultimate_cost::cost_precedes_cap(managers, event) {
        let mut definitions = definitions.collect::<Vec<_>>();
        ultimate_cost::order_grant(&mut definitions);
        definitions.into_iter().for_each(emit);
    } else {
        definitions.for_each(&mut emit);
    }
    with_feature_runtime_markers(ops)
}

pub(super) fn changed_features(
    managers: &BattleManagers,
    event: &BattleEvent,
    kind: registry::BuffActKind,
) -> Vec<(ActiveBuffFeature, i32)> {
    let change = match event {
        BattleEvent::BuffAdded(change)
        | BattleEvent::BuffChanged(change)
        | BattleEvent::BuffRemoved(change) => change,
        _ => return Vec::new(),
    };
    let amount_delta = change.after_amount - change.before_amount;
    managers
        .buff
        .definition_features(change.buff_id)
        .into_iter()
        .filter_map(|mut feature| {
            (feature_kind(&feature) == Some(kind)).then(|| {
                feature.owner_uid = change.target_uid;
                feature.source_uid = change.source_uid;
                feature.buff_uid = change.buff_uid;
                feature.amount = change.after_amount;
                (feature, amount_delta)
            })
        })
        .collect()
}

pub(super) fn attribute_transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
    kind: registry::BuffActKind,
    rule_op: fn(&BattleManagers, &ActiveBuffFeature, i32) -> Option<RuleOp>,
    owns_refresh_markers: bool,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    changed_features(managers, event, kind)
        .into_iter()
        .flat_map(|(feature, amount_delta)| {
            let op = rule_op(managers, &feature, amount_delta);
            let owns_marker = op.is_some()
                || (owns_refresh_markers
                    && matches!(event, BattleEvent::BuffChanged(_))
                    && !managers
                        .buff
                        .is_fanout_instance(feature.owner_uid, feature.buff_uid));
            if !owns_marker {
                return Vec::new();
            }
            let mut ops = op
                .into_iter()
                .map(|op| (feature.clone(), op))
                .collect::<Vec<_>>();
            if !matches!(event, BattleEvent::BuffRemoved(_))
                && let Some(wire) =
                    wire::find(feature.act_id().unwrap_or_default(), &feature.act_type)
            {
                let phase = if matches!(event, BattleEvent::BuffAdded(_)) {
                    wire::WirePhase::Add
                } else {
                    wire::WirePhase::Refresh
                };
                ops.extend(wire.markers(phase).iter().map(|effect_type| {
                    (
                        feature.clone(),
                        RuleOp::BuffFeatureMarker(
                            crate::engine::manager::buff::BuffMarkerResult::new(
                                feature.owner_uid,
                                *effect_type,
                                0,
                                0,
                            ),
                        ),
                    )
                }));
            }
            ops
        })
        .collect()
}

pub(super) fn ex_point_max_transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    use crate::engine::manager::ex_point::{ExPointKind, ExPointMaxWire};

    ex_point_max_rule_ops(
        managers,
        event,
        registry::BuffActKind::ExPointMaxAdd,
        |feature| {
            (managers.ex_point.kind(feature.owner_uid) == ExPointKind::Common.as_wire())
                .then_some(ExPointMaxWire::Delta)
        },
    )
}

pub(super) fn sp_ex_point_max_transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    ex_point_max_rule_ops(
        managers,
        event,
        registry::BuffActKind::SpExPointMaxAdd,
        |feature| {
            (crate::engine::manager::ex_point::ExPointKind::from_wire(
                managers.ex_point.kind(feature.owner_uid),
            ) == crate::engine::manager::ex_point::ExPointKind::Common)
                .then(
                    || crate::engine::manager::ex_point::ExPointMaxWire::Special {
                        max_add: managers.buff.buff_act_argument_scalar(
                            feature.owner_uid,
                            registry::BuffActKind::SpExPointMaxAdd,
                            0,
                        ),
                        ultimate_cost_offset: managers.buff.buff_act_argument_scalar(
                            feature.owner_uid,
                            registry::BuffActKind::SpExPointMaxAdd,
                            1,
                        ),
                    },
                )
        },
    )
}

fn ex_point_max_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
    kind: registry::BuffActKind,
    wire: impl Fn(&ActiveBuffFeature) -> Option<crate::engine::manager::ex_point::ExPointMaxWire>,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    changed_features(managers, event, kind)
        .into_iter()
        .filter_map(|(feature, amount_delta)| {
            let [_, delta, ..] = feature.values.as_slice() else {
                return None;
            };
            let delta = delta.saturating_mul(amount_delta);
            let wire = wire(&feature)?;
            (delta != 0).then(|| {
                (
                    feature.clone(),
                    RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::ExPoint(
                        crate::engine::manager::ex_point::ExPointCommand::ChangeMax(
                            crate::engine::manager::ex_point::ExPointMaxChange {
                                origin: feature_command_origin(&feature)
                                    .expect("a registered feature has an origin"),
                                target_uid: feature.owner_uid,
                                delta,
                                wire,
                            },
                        ),
                    )),
                )
            })
        })
        .collect()
}

pub(super) fn power_max_transaction_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    changed_features(managers, event, registry::BuffActKind::PowerMaxAdd)
        .into_iter()
        .filter_map(|(feature, amount_delta)| {
            let [_, power_id, delta] = feature.values.as_slice() else {
                return None;
            };
            let delta = *delta * amount_delta;
            if *power_id <= 0 || delta == 0 {
                return None;
            }
            let op = RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Eureka(
                crate::engine::manager::eureka::EurekaCommand::ChangeMax {
                    origin: feature_command_origin(&feature)?,
                    source_uid: feature.source_uid,
                    target_uid: feature.owner_uid,
                    power_id: *power_id,
                    delta,
                },
            ));
            Some((feature, op))
        })
        .collect()
}

pub(crate) fn precedes_cant_get_exskill_grant_marker(act_id: i32, act_type: &str) -> bool {
    use crate::engine::event::subscription::PublicationPhase;

    registry::find(act_id, act_type).is_some_and(|definition| {
        definition.transaction.handler.is_some()
            && definition
                .transaction
                .events
                .contains(&EventKind::BuffAdded)
            && !definition
                .transaction
                .wire_marker_events
                .contains(&EventKind::BuffAdded)
            && registry::runtime_publication(act_id, act_type, EventKind::BuffAdded)
                == PublicationPhase::AfterPublish
    })
}

pub(super) fn cant_get_exskill_grant_rule_ops(
    managers: &BattleManagers,
    event: &BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let BattleEvent::BuffAdded(change) = event else {
        return Vec::new();
    };
    if !managers
        .buff
        .is_effective(change.target_uid, change.buff_uid)
        || managers
            .buff
            .is_fanout_instance(change.target_uid, change.buff_uid)
    {
        return Vec::new();
    }
    managers
        .buff
        .after_publish_cant_get_exskill_features(change)
        .into_iter()
        .map(|feature| {
            let op =
                RuleOp::BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult::new(
                    change.target_uid,
                    sonettobuf::effect_type_enum::EffectType::Cantgetexskill as i32,
                    0,
                    0,
                ));
            (feature, op)
        })
        .collect()
}
