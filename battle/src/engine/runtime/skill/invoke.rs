use crate::engine::{
    event::payload::BattleEvent,
    runtime::determinism::RoundDeterminism,
    skill::{
        condition::{
            ParsedCondition, ParsedConditionKind, query,
            resource::{self, ResourceConditionContext, ResourceEvent},
        },
        rule::SetupStage,
        target::TargetContext,
    },
};

#[derive(Debug, Clone, PartialEq)]
pub enum SkillOpTrigger {
    Active,
    Event(BattleEvent),
    Setup { stage: SetupStage, priority: i32 },
}

pub(super) fn resource_event(
    event: &BattleEvent,
    managers: &crate::engine::manager::BattleManagers,
) -> Option<ResourceEvent> {
    match event {
        BattleEvent::IndicatorAdded { indicator_id } => Some(ResourceEvent::IndicatorAdded {
            indicator_id: *indicator_id,
        }),
        BattleEvent::ExPointChanged(change) => Some(ResourceEvent::ExPoint {
            target_uid: change.target_uid,
            kind: change.kind.as_wire(),
            delta: change.applied_delta,
        }),
        BattleEvent::EurekaChanged(change) => Some(ResourceEvent::Eureka {
            target_uid: change.target_uid,
            eureka_id: change.power_id,
            applied_delta: change.applied_delta,
            overflow: change.overflow,
        }),
        BattleEvent::ConduitActivated(change) => Some(ResourceEvent::Conduit {
            target_uid: change.source_uid,
            power_id: change.power_id,
            activation_cost: change.activation_cost,
            spent: change.spent,
        }),
        BattleEvent::SkillAction(action)
            if action.mode == crate::engine::skill::action::SkillExecutionMode::Device =>
        {
            let activation = managers
                .conduit
                .active_activation(action.source_uid, action.skill_id)?;
            Some(ResourceEvent::Conduit {
                target_uid: activation.source_uid,
                power_id: activation.power_id,
                activation_cost: activation.activation_cost,
                spent: activation.spent,
            })
        }
        BattleEvent::AllyAction(action)
            if action.mode == crate::engine::skill::action::SkillExecutionMode::Device =>
        {
            let activation = managers
                .conduit
                .active_activation(action.source_uid, action.skill_id)?;
            Some(ResourceEvent::Conduit {
                target_uid: activation.source_uid,
                power_id: activation.power_id,
                activation_cost: activation.activation_cost,
                spent: activation.spent,
            })
        }
        _ => None,
    }
}

pub(super) fn active_skill_targets(event: &BattleEvent) -> Option<&[i64]> {
    match event.skill_action_event() {
        Some(action) => Some(&action.target_uids),
        None => match event {
            BattleEvent::AllyAction(action) => Some(&action.target_uids),
            _ => None,
        },
    }
}

pub(super) fn active_skill_hit_targets(event: &BattleEvent) -> Option<&[i64]> {
    match event {
        BattleEvent::SkillAction(action) => Some(&action.attacked_target_uids),
        _ => None,
    }
}

pub(super) fn resource_fire_count(
    conditions: &[ParsedCondition],
    skill_id: i32,
    context: ResourceConditionContext<'_>,
    determinism: &mut RoundDeterminism,
) -> Option<i32> {
    if !resource::has_event_condition(conditions) {
        return None;
    }
    let count = resource::event_conditions_count(conditions, context);
    if count <= 0 {
        return Some(0);
    }
    let Some(random) = query::find(conditions, &|condition| {
        matches!(
            condition.kind,
            ParsedConditionKind::Random { .. } | ParsedConditionKind::Rouge2AttributeRandom { .. }
        )
    }) else {
        return Some(count);
    };
    Some(resource::event_conditions_count(
        conditions,
        ResourceConditionContext {
            random_roll: Some(determinism.condition_random_roll(
                skill_id,
                context.source_uid,
                random.opcode,
            )),
            ..context
        },
    ))
}

pub(super) fn apply_event_context(
    managers: &crate::engine::manager::BattleManagers,
    effects: &crate::engine::skill::effect::SkillEffectCatalog,
    context: &mut TargetContext,
    event: &BattleEvent,
) {
    let catalog = managers.catalog();
    context.event_source_uid = event.source_uid().unwrap_or_default();
    context.action_hit_target_count =
        active_skill_hit_targets(event).map(|targets| targets.len() as i32);
    context.main_burn_overflow = 0;
    context.action_order = 0;
    if let Some(action) = event.skill_action_event() {
        context.main_burn_overflow =
            crate::engine::skill::action::main_burn_overflow(&action.buff_additions);
        context.runtime_target_uid = action.target_uid;
        context.active_skill_id = action.skill_id;
        context.active_skill_source_uid = action.source_uid;
        context.active_skill_slot = action.skill_slot;
        context.action_order = managers
            .action_order
            .order_for(
                action.source_uid,
                action.skill_id,
                action.card_index,
                action.mode,
            )
            .unwrap_or_default();
        context.active_skill_is_attack = action.is_attack;
        context.active_attack_afflatus = action.attack_afflatus;
        context.active_skill_rank = action.rank;
        context.judged_skill_rank =
            judged_skill_rank(managers, action.source_uid, action.skill_id, action.rank);
        context.active_skill_type = action.skill_type;
        context.damage_target_count_kind = action.skill_type;
        context.active_skill_effect_tag = action.effect_tag;
        context.active_skill_assassinate = action.assassinate;
        context.active_skill_mode = action.mode;
        context.action_damage_amount = action.damage_amount;
        context.action_dealt_damage = action.damage_amount > 0;
        context.action_kill_count = action.kill_count;
        context.action_crit_count = action.crit_count;
        context.action_guard_break_count = action.guard_break_count;
        context.additional_moxie = action.additional_moxie;
        context.extra_skill_kind = action.extra_skill_kind;
        context.teammate_injury_count = action.teammate_injury_count;
        context.teammate_injury_count_not_reset = action.teammate_injury_count_not_reset;
        context.team_injury_count_round = action.team_injury_count_round;
        context.direct_skill_body = true;
        return;
    }
    match event {
        BattleEvent::TeamBuffLayersSettled(settled) => {
            context.team_buff_layers = Some(*settled);
        }
        BattleEvent::BuffAdded(change) | BattleEvent::BuffChanged(change) => {
            context.runtime_target_uid = change.target_uid;
            context.added_buff_id = change.buff_id;
            context.added_buff_type_id = catalog.buff_type_id(change.buff_id);
            context.added_buff_amount = change
                .added_totals
                .map(|totals| totals.added_amount)
                .unwrap_or_else(|| (change.after_amount - change.before_amount).max(0));
            context.added_buff_type_total =
                change.added_totals.map(|totals| totals.owner_type_total);
            context.added_buff_owner_total = change.added_totals.map(|totals| totals.owner_total);
            context.added_buff_team_total =
                change.added_totals.and_then(|totals| totals.team_total);
            context.added_buff_target_uid = change.target_uid;
            context.direct_buff_addition = managers
                .buff
                .direct_buff_addition(change, matches!(event, BattleEvent::BuffChanged(_)));
            context.added_buff_status_id = catalog
                .buff_status(change.buff_id)
                .map(|status| status as i32)
                .unwrap_or_default();
        }
        BattleEvent::BuffRemoved(change) => {
            context.runtime_target_uid = change.target_uid;
            context.removed_buff_id = change.buff_id;
            context.removed_buff_type_id = catalog.buff_type_id(change.buff_id);
            context.removed_buff_target_uid = change.target_uid;
            context.removed_buff_duration_expired = change.expiry.expired();
        }
        BattleEvent::BuffRejected(change) => {
            context.runtime_target_uid = change.target_uid;
            context.rejected_buff_id = change.buff_id;
            context.rejected_buff_type_id = change.type_id;
        }
        BattleEvent::BuffStateChanged(change) => {
            context.runtime_target_uid = change.target_uid;
        }
        BattleEvent::BuffFeatureTriggered(trigger) => {
            context.runtime_target_uid = trigger.target_uid;
            context.triggered_buff_act_id = trigger.act_id;
            context.triggered_buff_uid = trigger.buff_uid;
        }
        BattleEvent::DamageShared {
            target_uid,
            recipients,
            damage_from,
            ..
        } => {
            context.runtime_target_uid = *target_uid;
            let recipient = recipients
                .iter()
                .find(|recipient| recipient.uid == context.active_skill_source_uid);
            context.damage_shared_uid = recipient.map_or(0, |recipient| recipient.uid);
            context.damage_shared_count = recipient.map_or(0, |recipient| recipient.action_count);
            context.hit_damage_from = Some(*damage_from);
        }
        BattleEvent::HpLost { target_uid, .. }
        | BattleEvent::HpHealed { target_uid, .. }
        | BattleEvent::AttackAvoided { target_uid, .. } => context.runtime_target_uid = *target_uid,
        BattleEvent::HealResolved(heal) => {
            context.runtime_target_uid = heal.target_uid;
            context.heal_from_buff = heal.from_buff;
        }
        BattleEvent::ToughnessBroken {
            target_uid,
            target_defeated,
            ..
        } => {
            context.runtime_target_uid = *target_uid;
            context.toughness_broken_uid = *target_uid;
            context.toughness_break_defeated = *target_defeated;
        }
        BattleEvent::Hit(hit) => {
            context.runtime_target_uid = hit.target_uid;
            context.hit_source_uid = hit.source_uid;
            context.hit_target_uid = hit.target_uid;
            context.hit_resolved_damage = hit.resolved_damage;
            context.action_crit_count = i32::from(hit.is_crit);
            context.hit_career_restraint = Some(hit.career_restraint);
            context.hit_damage_from = Some(hit.damage_from);
            context.damage_shared_uid = if hit.received_share_count > 0 {
                hit.target_uid
            } else {
                0
            };
            context.damage_shared_count = hit.received_share_count;
            context.active_skill_id = hit.skill_id;
            context.active_skill_source_uid = hit.source_uid;
            context.active_skill_rank = catalog.skill_rank(hit.skill_id);
            context.judged_skill_rank = judged_skill_rank(
                managers,
                hit.source_uid,
                hit.skill_id,
                context.active_skill_rank,
            );
            context.logic_target = effects.logic_target(hit.skill_id);
            context.damage_target_count_kind =
                catalog.damage_target_count_kind(context.logic_target);
            context.active_skill_is_attack = catalog.skill_is_attack(hit.skill_id);
            if context.active_skill_mode
                != crate::engine::skill::action::SkillExecutionMode::Synchronization
            {
                context.active_skill_mode =
                    if managers.conduit.owns_skill(hit.source_uid, hit.skill_id) {
                        crate::engine::skill::action::SkillExecutionMode::Device
                    } else {
                        crate::engine::skill::action::SkillExecutionMode::Active
                    };
            }
        }
        BattleEvent::SovereignCardCreated(change) => {
            context.runtime_target_uid = change.owner_uid;
        }
        BattleEvent::EntityDied(death) => context.runtime_target_uid = death.target_uid,
        BattleEvent::EntityEntered { target_uid, .. }
        | BattleEvent::EntityTransformed { target_uid, .. } => {
            context.runtime_target_uid = *target_uid
        }
        BattleEvent::ExPointChanged(change) | BattleEvent::ExPointOverflow(change) => {
            context.runtime_target_uid = change.target_uid;
            context.ex_point_changed_uid = change.target_uid;
            context.ex_point_kind = change.kind.as_wire();
            context.ex_point_delta = change.applied_delta;
            context.additional_moxie = change.applied_delta.max(0);
        }
        BattleEvent::EurekaChanged(change) => {
            context.runtime_target_uid = change.target_uid;
            if change.applied_delta < 0 {
                context.lost_power_id = change.power_id;
                context.lost_power_amount = -change.applied_delta;
            }
        }
        BattleEvent::ConduitActivated(change) => {
            context.runtime_target_uid = change.source_uid;
        }
        BattleEvent::GaugeChanged(change) => match change.key.kind {
            crate::engine::manager::gauge::GaugeKind::Bloodtithe => {
                context.blood_pool_value = change.after;
                context.blood_pool_max = change.after_max.unwrap_or_default();
            }
            crate::engine::manager::gauge::GaugeKind::LingeringGlow => {
                if change.kind != crate::engine::manager::gauge::GaugeChangeKind::Accumulated {
                    context.heat_scale_value = change.after;
                    context.heat_scale_raw_value = change.after.saturating_mul(1000);
                }
            }
            _ => {}
        },
        BattleEvent::FieldChanged(change) => {
            context.magic_circle_id = change.field_id;
            if matches!(
                change.kind,
                crate::engine::manager::field::FieldChangeKind::Deployed
                    | crate::engine::manager::field::FieldChangeKind::Level
            ) {
                context.added_magic_circle_id = change.field_id;
            }
            if matches!(
                change.kind,
                crate::engine::manager::field::FieldChangeKind::Removed
                    | crate::engine::manager::field::FieldChangeKind::Replacing
            ) {
                context.removed_magic_circle_id = change.field_id;
            }
        }
        BattleEvent::ShellChanged(change) => {
            context.runtime_target_uid = change.target_uid;
            context.shell_change_amount = change.amount;
            context.shell_deployed_buff_id = change.deployed_buff_id;
        }
        BattleEvent::ImpromptuResolved {
            critical_action_count,
            ..
        } => {
            context.critical_action_count = *critical_action_count;
        }
        BattleEvent::EnterFight
        | BattleEvent::BattleTerminalCommitted { .. }
        | BattleEvent::RoundStart
        | BattleEvent::ActionQueueSubmitted { .. }
        | BattleEvent::ActionQueueCommitted { .. }
        | BattleEvent::EmptyActionAreaResolving { .. }
        | BattleEvent::PlayerActionsResolved { .. }
        | BattleEvent::UltimateMoxiePaid(_)
        | BattleEvent::BuffsSettled(_)
        | BattleEvent::PostSettlement(_)
        | BattleEvent::AfterSideFinalExpiry(_)
        | BattleEvent::CardChanged(_)
        | BattleEvent::FieldTransferred { .. }
        | BattleEvent::SummonChanged(_)
        | BattleEvent::BloodtitheChanged { .. }
        | BattleEvent::QteRoundEnter { .. }
        | BattleEvent::QteRoundExit { .. }
        | BattleEvent::PositionChanged(_)
        | BattleEvent::IndicatorAdded { .. }
        | BattleEvent::Kind(_) => {}
        BattleEvent::SkillEffectStarted(_)
        | BattleEvent::SkillEffectsPrepared(_)
        | BattleEvent::SkillAction(_) => unreachable!(),
        BattleEvent::AllyAction(action) => {
            action.apply_context(context);
            context.action_order = managers
                .action_order
                .order_for(
                    action.source_uid,
                    action.skill_id,
                    action.card_index,
                    action.mode,
                )
                .unwrap_or_default();
        }
    }
}

fn judged_skill_rank(
    managers: &crate::engine::manager::BattleManagers,
    source_uid: i64,
    skill_id: i32,
    rank: i32,
) -> Option<i32> {
    if rank == 0 {
        crate::engine::skill::buff_act::ultimate_rank::for_skill(managers, source_uid, skill_id)
    } else {
        let judged = crate::engine::skill::buff_act::rank_judgment::incantation_rank(
            &managers.buff,
            source_uid,
            rank,
        );
        (judged != rank).then_some(judged)
    }
}
