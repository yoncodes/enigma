use super::*;

pub(super) fn with_runtime_marker(
    definition: &registry::BuffActDefinition,
    subscriber: &BuffActSubscriber,
    event: Option<&BattleEvent>,
    mut ops: Vec<BuffActRuleOp>,
) -> Vec<BuffActRuleOp> {
    let Some(marker) = definition
        .runtime
        .frame
        .marker
        .filter(|_| event.is_some() && !ops.is_empty())
    else {
        return ops;
    };
    let position = marker.position;
    let template = &ops[0];
    let marker_op = BuffActRuleOp {
        op: runtime_marker_op(
            definition,
            subscriber.owner_uid,
            subscriber.source_uid,
            subscriber.buff_id,
            event,
        )
        .expect("the definition has runtime marker metadata"),
        scope: template.scope,
        source: template.source,
        group_with_siblings: true,
        frame_owner: template.frame_owner,
        timing: template.timing,
    };
    let index = match position {
        registry::RuntimeMarkerPosition::BeforeChanges => 0,
    };
    ops.insert(index.min(ops.len()), marker_op);
    ops
}

pub(super) fn with_feature_runtime_markers(
    ops: Vec<(ActiveBuffFeature, RuleOp)>,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let mut decorated = Vec::with_capacity(ops.len());
    let mut marked = Vec::<ActiveBuffFeature>::new();
    for (feature, op) in ops {
        let definition = feature
            .act_id()
            .and_then(|act_id| registry::find(act_id, &feature.act_type));
        let marker = definition
            .filter(|_| !marked.contains(&feature))
            .and_then(|definition| {
                let marker = definition.runtime.frame.marker?;
                runtime_marker_op(
                    definition,
                    feature.owner_uid,
                    feature.source_uid,
                    feature.buff_id,
                    None,
                )
                .map(|op| (marker.position, op))
            });
        match marker {
            Some((registry::RuntimeMarkerPosition::BeforeChanges, marker)) => {
                marked.push(feature.clone());
                decorated.push((feature.clone(), marker));
                decorated.push((feature, op));
            }
            None => decorated.push((feature, op)),
        }
    }
    decorated
}

fn runtime_marker_op(
    definition: &registry::BuffActDefinition,
    owner_uid: i64,
    source_uid: i64,
    buff_id: i32,
    event: Option<&BattleEvent>,
) -> Option<RuleOp> {
    let marker = definition.runtime.frame.marker?;
    let target_uid = match marker.target {
        registry::RuntimeMarkerTarget::Owner => owner_uid,
        registry::RuntimeMarkerTarget::Source => source_uid,
        registry::RuntimeMarkerTarget::EventSource => event_source_uid(event?)?,
    };
    let effect_type = marker.effect_type.unwrap_or_else(|| {
        wire::find(definition.key.opcode, definition.key.type_name)
            .and_then(|wire| {
                wire.markers(wire::WirePhase::Static)
                    .first()
                    .or_else(|| wire.markers(wire::WirePhase::Add).first())
            })
            .copied()
            .unwrap_or(sonettobuf::effect_type_enum::EffectType::None as i32)
    });
    Some(RuleOp::BuffFeatureMarker(
        crate::engine::manager::buff::BuffMarkerResult::new(
            target_uid,
            effect_type,
            buff_id,
            definition.key.opcode,
        ),
    ))
}
