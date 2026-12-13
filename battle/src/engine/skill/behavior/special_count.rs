use crate::engine::{
    event::{
        kind::EventKind,
        payload::{BattleEvent, BuffChangeEvent, FieldChangeEvent},
    },
    manager::{buff::SpecialCountPublication, field::FieldChangeKind},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        condition::{
            ParsedConditionKind,
            registry::{BUFF_ID_ADD_KEY, FIELD_PRESENT_PREDICATE_KEY, ROUND_END_KEY, find_key},
        },
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::{
            DefinitionKey, RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        target::request::SOURCE_TARGET_CODE,
    },
};

pub(super) struct Handler;

pub(super) fn supports_add_buff_and_count(behavior: &ParsedBehavior) -> bool {
    matches!(
        (
            behavior.arg(0),
            behavior.arg(1),
            behavior.arg(2),
            behavior.arg_list(3)
        ),
        (Some(buff_id), Some(buff_count), Some(special_count), Some(marker_ids))
            if buff_id > 0
                && buff_count > 0
                && special_count > 0
                && (marker_ids == [-1] || marker_ids.iter().all(|marker_id| *marker_id > 0))
    )
}

pub(super) fn supports_add_count(behavior: &ParsedBehavior) -> bool {
    matches!(
        (behavior.arg(0), behavior.arg_list(1)),
        (Some(count), Some(marker_ids))
            if count > 0 && marker_ids.iter().all(|marker_id| *marker_id > 0)
    )
}

pub(super) fn supports_rate(behavior: &ParsedBehavior) -> bool {
    matches!(
        (behavior.arg(0), behavior.arg_list(1)),
        (Some(rate), Some(marker_ids))
            if rate != 0 && marker_ids.iter().all(|marker_id| *marker_id > 0)
    )
}

fn has_analysis_field_grant(
    catalog: &SkillEffectCatalog,
    skill_id: i32,
    field_id: i32,
    marker_id: i32,
) -> bool {
    catalog.get(skill_id).is_some_and(|effect| {
        effect.slots.iter().any(|grant| {
            let [condition] = grant.conditions.as_slice() else {
                return false;
            };
            grant
                .behavior
                .spec
                .is(super::registry::ADD_BUFF_SPECIAL_COUNT_KEY)
                && supports_add_count(&grant.behavior)
                && grant.target.code == SOURCE_TARGET_CODE
                && grant.compiled_route.is_ok()
                && find_key(condition.opcode, &condition.type_name)
                    .is_some_and(|rule| rule.opens_field_level_grant)
                && matches!(
                    &condition.kind,
                    ParsedConditionKind::AddedMagicCircle(ids) if ids.as_slice() == [field_id]
                )
                && grant
                    .behavior
                    .arg_list(1)
                    .is_some_and(|ids| ids.contains(&marker_id))
        })
    })
}

fn supports_analysis_entry_receipt(
    context: &BehaviorOpContext<'_>,
    slot: &SkillEffectSlot,
    catalog: &SkillEffectCatalog,
    gain: &BuffChangeEvent,
) -> bool {
    let Some(field) = context.managers.field.get(context.source_team) else {
        return false;
    };
    gain.target_uid == context.source_uid
        && gain.target_uid == context.target_uid
        && gain.after_amount > gain.before_amount
        && slot
            .behavior
            .arg_list(1)
            .is_some_and(|ids| ids == [gain.buff_id])
        && slot.conditions.iter().any(|condition| {
            BUFF_ID_ADD_KEY.matches(condition.opcode, &condition.type_name)
                && matches!(
                    &condition.kind,
                    ParsedConditionKind::BuffAdded(ids) if ids.as_slice() == [gain.buff_id]
                )
        })
        && slot.conditions.iter().any(|condition| {
            FIELD_PRESENT_PREDICATE_KEY.matches(condition.opcode, &condition.type_name)
                && matches!(
                    &condition.kind,
                    ParsedConditionKind::InMagicCircleId(ids)
                        if ids.contains(&field.definition.field_id)
                )
        })
        && has_analysis_field_grant(
            catalog,
            context.active_skill_id,
            field.definition.field_id,
            gain.buff_id,
        )
}

impl Handler {
    fn emit_ops_with_publication(
        context: BehaviorOpContext<'_>,
        behavior: &ParsedBehavior,
        publication: SpecialCountPublication,
    ) -> Option<Vec<RuleOp>> {
        let origin = super::command_origin(behavior)?;
        match behavior.spec.kind {
            BehaviorKind::AddBuffAndAddSpecialCount => {
                let buff_id = behavior.arg(0)?;
                let buff_count = behavior.arg(1)?;
                let special_count = behavior
                    .arg(2)?
                    .max(0)
                    .saturating_mul(context.transfer_count);
                let marker_ids = behavior
                    .arg_list(3)?
                    .into_iter()
                    .filter(|id| *id > 0)
                    .collect::<Vec<_>>();
                let mut ops = Vec::new();
                if buff_id > 0 && buff_count > 0 {
                    ops.push(RuleOp::Command(BattleCommand::Buff(
                        crate::engine::manager::buff::BuffCommand::Grant(
                            crate::engine::manager::buff::BuffGrant {
                                origin,
                                source_uid: context.source_uid,
                                target_uid: context.target_uid,
                                buff_id,
                                amount: Some(buff_count.saturating_mul(context.transfer_count)),
                                occurrences: 1,
                                child_uid_reservations: 0,
                            },
                        ),
                    )));
                }
                if special_count > 0 && !marker_ids.is_empty() {
                    ops.push(RuleOp::Command(BattleCommand::Buff(
                        crate::engine::manager::buff::BuffCommand::AddSpecialCount(
                            crate::engine::manager::buff::BuffSpecialCount {
                                origin,
                                target_uid: context.target_uid,
                                marker_ids,
                                count: special_count,
                                publication,
                            },
                        ),
                    )));
                }
                Some(ops)
            }
            BehaviorKind::AddBuffSpecialCount => {
                let transfer_unit = behavior.arg(0)?.max(0);
                let marker_ids = behavior
                    .arg_list(1)?
                    .into_iter()
                    .filter(|id| *id > 0)
                    .collect::<Vec<_>>();
                let count = transfer_unit.saturating_mul(context.transfer_count);
                if count <= 0 || marker_ids.is_empty() {
                    return None;
                }
                Some(vec![RuleOp::Command(BattleCommand::Buff(
                    crate::engine::manager::buff::BuffCommand::AddSpecialCount(
                        crate::engine::manager::buff::BuffSpecialCount {
                            origin,
                            target_uid: context.target_uid,
                            marker_ids,
                            count,
                            publication,
                        },
                    ),
                ))])
            }
            BehaviorKind::AddSkillRateBySpecialCount => {
                let rate = behavior.arg(0)?;
                let marker_ids = behavior.arg_list(1)?;
                let count = context
                    .managers
                    .buff
                    .special_count(context.source_uid, &marker_ids);
                if context.active_skill_id != 0 && rate != 0 && count > 0 {
                    context.modifiers.rates.push(
                        crate::engine::skill::action::SkillRateModifier::fixed(
                            0,
                            behavior.spec.key.opcode,
                            rate * count,
                            true,
                        ),
                    );
                }
                Some(Vec::new())
            }
            _ => None,
        }
    }
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::emit_ops_with_publication(context, behavior, SpecialCountPublication::CountOnly)
    }

    fn emit_resolved_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
        condition_key: Option<DefinitionKey>,
    ) -> Option<Vec<RuleOp>> {
        let publication = match (slot.behavior.spec.kind, condition_key, context.event) {
            (BehaviorKind::AddBuffAndAddSpecialCount, Some(ROUND_END_KEY), Some(event))
                if event.kind() == EventKind::RoundEnd =>
            {
                SpecialCountPublication::DecryptionKey
            }
            (
                BehaviorKind::AddBuffSpecialCount,
                Some(key),
                Some(BattleEvent::FieldChanged(FieldChangeEvent {
                    kind: FieldChangeKind::Level,
                    before_level,
                    after_level,
                    ..
                })),
            ) if after_level > before_level
                && find_key(key.opcode, key.type_name)
                    .is_some_and(|rule| rule.opens_field_level_grant) =>
            {
                SpecialCountPublication::FieldLevelDecryptionKey
            }
            (
                BehaviorKind::AddBuffSpecialCount,
                Some(BUFF_ID_ADD_KEY),
                Some(BattleEvent::BuffAdded(gain)),
            ) if supports_analysis_entry_receipt(&context, slot, catalog, gain) => {
                SpecialCountPublication::AnalysisEntryDecryptionKey {
                    marker_uid: gain.buff_uid,
                }
            }
            _ => SpecialCountPublication::CountOnly,
        };
        Self::emit_ops_with_publication(context, &slot.behavior, publication)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        references(behavior)
    }

    fn resolve_fire_count(
        context: super::registry::BehaviorFireCountContext<'_>,
        behavior: &ParsedBehavior,
        fallback: i32,
    ) -> i32 {
        if behavior.spec.kind == BehaviorKind::AddBuffAndAddSpecialCount {
            context
                .managers
                .field
                .round_transfer_count(context.source_team)
        } else {
            fallback
        }
    }
}

fn references(behavior: &ParsedBehavior) -> RuleReferences {
    RuleReferences {
        skills: Vec::new(),
        buffs: (behavior.spec.kind == BehaviorKind::AddBuffAndAddSpecialCount)
            .then(|| behavior.arg(0))
            .flatten()
            .into_iter()
            .collect(),
        models: Vec::new(),
        summons: Vec::new(),
    }
}

#[cfg(test)]
mod tests;
