pub mod absorb_hurt;
pub mod action_point;
pub mod add_action_point;
pub mod add_attr_by_other_buff_layer;
pub mod add_attr_by_special_count;
pub mod add_buff_after_attack;
pub mod add_buff_both;
pub mod add_buff_by_charging_times;
pub mod add_buff_by_other_ex_skill;
pub mod add_buff_to_enter;
pub mod add_buff_to_self;
pub mod add_card_by_no_card;
pub mod add_card_cast_channel;
pub mod add_self_skill3_card;
pub mod add_sp_temp_card;
pub mod add_temp_enchant_card;
pub mod add_to_buff_entity;
pub mod add_to_buff_entity_2;
pub mod add_to_target;
pub mod additional_damage;
pub mod adrenaline_add_card;
pub mod assassinate_create_additional_damage;
pub mod assassination;
pub mod assist_cooldown;
pub mod attack_skill_rate_up;
pub mod attr;
pub mod attr_and_layer_attr;
pub(crate) mod attr_as_halo;
pub mod attr_by_damage_type;
pub mod attr_by_heat_scale;
pub mod attr_by_hero_id;
pub(crate) mod attr_by_layer;
pub mod attr_by_lost_hp;
pub mod attr_by_shield;
pub mod attr_by_skill_target_count;
pub mod attr_from_entity;
pub mod attr_from_entity_no_layer;
pub mod attr_only_cal_damage_attack;
pub mod attr_only_cal_damage_hp_replace_attack;
pub mod attr_only_cal_damage_replace_attr_ad_creator;
pub mod be_attack_add_buff;
pub mod be_attack_attribute_accrual;
pub mod be_attack_by_emitter_damage;
pub mod be_attacked_from_use_skill;
pub mod bendith;
pub mod big_skill_no_use_action_point;
pub mod blood_pool;
pub mod buff_round_add;
pub mod bullet;
pub mod burn_real_hurt_fix;
pub mod butterfly_record_skill;
pub mod card_area_red_or_blue;
pub mod card_level_add;
pub mod card_record;
pub mod career_ratio_fix;
pub mod career_restraint;
pub mod cast_channel;
pub mod change_remove_buff_use_skill_param;
pub mod chant_add_buff_and_replace;
pub mod chant_clear_buff_on_remove;
pub mod charge_sovereign_card;
pub mod cold_saturday_hurt;
pub mod conduit_select;
pub mod consume_and_grant;
pub mod consume_buff_add_buff_continue_channel;
pub mod consume_buff_add_skill3;
mod consume_buff_continue_channel;
pub mod consume_buff_layer_cast_channel;
mod continue_channel;
pub mod contract_cast_channel;
pub mod control_team_injury_count_round;
pub mod count_continue_channel;
pub mod create_additional_damage;
pub mod create_hero_cards;
pub mod create_max_hp_additional_damage_and_remove;
pub mod create_sovereign_card;
pub mod create_temp_card;
pub mod crit_rate_alter;
pub mod crit_rate_alter2;
pub mod crit_rate_alter_by_other_buff;
pub mod crystal_add_buff;
pub mod cure;
pub mod cure_be_attacked;
pub mod cure_up_by_lost_hp;
pub(crate) mod cycle_to_sub;
pub(crate) mod damage_extra_with_skill;
pub mod damage_not_more_than;
pub mod damage_over_time;
pub mod deadly_poison;
pub mod device_cost_reduce;
pub mod device_ex_point_overflow_bank;
pub mod disarm;
pub mod disperse_by_tag;
pub mod dodge_spec_skill;
pub mod dot_no_limit;
pub mod dot_stable;
pub mod dream;
pub mod dudu_bone_continue_channel;
pub mod each_change_attr;
pub mod each_change_attr_one_way;
pub mod each_change_attr_one_way_after_add;
pub mod effect_time;
pub mod electric_channel;
pub mod electric_transform;
pub mod emitter_card_allocate_change;
pub mod emitter_card_energy_limit;
pub mod emitter_career;
pub mod emitter_damage_type;
pub mod emitter_energy_add_buff;
pub mod emitter_extra_damage;
pub mod emitter_main_target;
pub mod emitter_num_change;
pub mod emitter_rend_target;
pub mod emitter_skill;
pub mod emitter_tag;
pub mod enemy_exit_num_add_buff;
pub mod equip_attr;
pub mod eureka_to_inspiration;
pub mod ex_point_add_by_hit;
pub mod ex_point_del;
pub mod ex_point_fix;
pub mod ex_point_overflow_bank;
pub mod fantasy;
pub mod fiction_hp;
pub(crate) mod fix_attr_add_from;
pub mod fix_attr_by_sub_buff_layer;
pub mod fix_attr_by_teammate_injury_count;
pub mod fix_attr_team_energy;
pub mod fix_electric_upgrade;
pub mod fix_temp_attr_by_buff_layer;
pub mod fixed_damage;
pub mod fixed_hurt;
pub mod forbid;
pub mod foundation;
pub mod foundation_counter;
pub mod frozen;
pub mod guard_break_reward;
pub mod heat_scale_tag;
pub mod heat_scale_use_skill;
pub mod hedone_card;
pub mod hedone_fix_attr;
pub mod hedone_hurt_counter;
pub(crate) mod highest_energy;
pub mod hurt_to_progress;
pub mod injury;
pub mod injury_bank;
pub mod life_attack_fix_rate;
pub mod lock_hp;
pub mod lost_hp_add_extra_blood_pool_value;
pub mod lost_hp_count_add_buff;
pub mod lost_hp_to_fake_hp;
pub mod modify_attr_by_buff_layer;
pub mod monitor_continue_channel;
pub(crate) mod moxie_might_field;
pub mod must_crit_and_fix_temp_attr;
pub mod nuo_di_ka_cast_channel;
mod overflow_power_add_buff;
mod owner_attack_expiry;
pub mod paper_circle_continue_channel;
pub mod per_electric_add_buff;
pub mod petrified;
pub mod powerful_poison;
pub mod powerful_poison_remove_damage;
pub(crate) mod probability_status_grant;
pub mod qte_ally_add_buff;
pub mod qte_cost_modify;
pub mod qte_origin_damage;
pub mod qte_tag;
pub mod radiance_settle_count_add_buff;
pub mod random_buff_by_caster_damage;
pub(crate) mod rank_judgment;
pub mod raspberry;
pub mod real_damage_kill;
pub mod real_hurt_rate_by_origin_dmg;
pub mod rebound;
pub mod record_add_buff_layer_to_add_buff;
pub mod record_replace_magic_circle;
pub mod red_or_blue_count;
pub mod registry;
pub(crate) mod repeat_poison;
pub mod resistances_attr;
pub mod revive;
pub mod riposte;
pub(crate) mod ripple_accrual;
pub(crate) mod ripple_balance;
pub mod rouge2_attr_to_role;
pub(crate) mod rouge2_relic_might;
pub mod round_start_ex_point;
pub mod seed;
pub mod share_hurt;
pub mod shell;
pub mod shield;
pub(crate) mod shield_counter;
pub mod skill_rate_fix;
pub mod sleep;
pub mod special_count_cast_channel;
pub mod special_count_continue_channel;
pub(crate) mod stored_precast;
pub mod team_immunity_times;
pub mod team_per_power_add_buff;
pub mod team_share_shield;
pub mod tidal_tempo_settlement;
pub mod toughness;
mod toughness_recover;
pub mod transfer_energy_buff;
pub(crate) mod ultimate_attribute;
mod ultimate_cost;
pub mod ultimate_moxie_heal;
pub(crate) mod ultimate_rank;
pub mod unlock_sovereign_card;
pub mod use_damage_skill_add_to_target;
pub mod use_skill;
mod use_skill_by_target;
pub mod use_skill_modifier;
pub mod use_skill_team_add_emitter_energy;
pub mod wire;

use crate::engine::{
    entity::attr::AttrId,
    event::{kind::EventKind, payload::BattleEvent, subscription::SubscriptionKey},
    manager::{
        BattleManagers,
        buff::{ActiveBuffFeature, CommandOrigin},
    },
    skill::{
        rule::{RuleDomain, output::RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub fn feature_kind(feature: &ActiveBuffFeature) -> Option<registry::BuffActKind> {
    registry::kind(feature.act_id()?, &feature.act_type)
}

pub fn is_kind(feature: &ActiveBuffFeature, kind: registry::BuffActKind) -> bool {
    feature_kind(feature) == Some(kind)
}

pub fn subscriber_kind(subscriber: &BuffActSubscriber) -> Option<registry::BuffActKind> {
    registry::kind(subscriber.key.definition.opcode, &subscriber.act_type)
}

pub fn subscriber_is_kind(subscriber: &BuffActSubscriber, kind: registry::BuffActKind) -> bool {
    subscriber_kind(subscriber) == Some(kind)
}

pub(crate) fn is_primary_team_feature(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    kind: registry::BuffActKind,
) -> bool {
    primary_team_buff(managers, feature.team_type, kind)
        == Some((feature.owner_uid, feature.buff_uid))
}

pub(crate) fn is_primary_team_subscriber(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    kind: registry::BuffActKind,
) -> bool {
    primary_team_buff(managers, subscriber.team_type, kind)
        == Some((subscriber.owner_uid, subscriber.buff_uid))
}

fn primary_team_buff(
    managers: &BattleManagers,
    team: i32,
    kind: registry::BuffActKind,
) -> Option<(i64, i64)> {
    managers
        .buff
        .active_features_where(&managers.hp, |act_id, act_type, _| {
            act_id.and_then(|act_id| registry::kind(act_id, act_type)) == Some(kind)
        })
        .into_iter()
        .filter(|candidate| candidate.team_type == team)
        .map(|candidate| (candidate.owner_uid, candidate.buff_uid))
        .min()
}

fn origin(opcode: i32, type_name: &str) -> Option<CommandOrigin> {
    registry::find(opcode, type_name).map(|definition| CommandOrigin {
        domain: RuleDomain::BuffAct,
        key: definition.key,
    })
}

pub fn command_origin(subscriber: &BuffActSubscriber) -> Option<CommandOrigin> {
    origin(subscriber.key.definition.opcode, &subscriber.act_type)
}

pub fn feature_command_origin(feature: &ActiveBuffFeature) -> Option<CommandOrigin> {
    origin(feature.act_id()?, &feature.act_type)
}

pub fn subscriber_from_feature(
    feature: ActiveBuffFeature,
    event: EventKind,
) -> Option<BuffActSubscriber> {
    let (&act_id, args) = feature.values.split_first()?;
    let definition = registry::find(act_id, &feature.act_type)?;
    Some(BuffActSubscriber {
        owner_uid: feature.owner_uid,
        source_uid: feature.source_uid,
        buff_uid: feature.buff_uid,
        buff_id: feature.buff_id,
        team_type: feature.team_type,
        owner_alive: feature.owner_alive,
        amount: feature.amount,
        key: SubscriptionKey::new(event, definition.key)
            .with_timing(definition.runtime.schedule.reaction_timing),
        act_type: feature.act_type,
        effect_time: feature.effect_time,
        effect_condition: feature.effect_condition,
        args: args.to_vec(),
        raw: feature.raw,
    })
}

fn collect_attack_consumption_rule_ops(
    managers: &BattleManagers,
    source_uid: i64,
    select: impl Fn(&ActiveBuffFeature) -> Option<RuleOp>,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| feature.owner_uid == source_uid)
        .filter_map(|feature| select(&feature).map(|op| (feature, op)))
        .collect()
}

pub fn big_skill_attack_consumption_rule_ops(
    managers: &BattleManagers,
    source_uid: i64,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    collect_attack_consumption_rule_ops(managers, source_uid, |feature| {
        (feature_kind(feature) == Some(registry::BuffActKind::AttrOnlyCalDamageAttackBigSkill))
            .then(|| attr_only_cal_damage_attack::ultimate::consume(managers, feature))
            .flatten()
    })
}

pub fn hit_observer_attack_consumption_rule_ops(
    managers: &BattleManagers,
    source_uid: i64,
    is_big_skill: bool,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    collect_attack_consumption_rule_ops(managers, source_uid, |feature| {
        let applies = feature_kind(feature) == Some(registry::BuffActKind::AttrOnlyCalDamageAttack)
            && (attr_only_cal_damage_attack::applies_to_skill(feature, is_big_skill)
                || managers.buff.buff_has_act(
                    feature.owner_uid,
                    feature.buff_uid,
                    registry::BuffActKind::Bullet,
                ));
        applies
            .then(|| attr_only_cal_damage_attack::consume_rule_op(managers, feature))
            .flatten()
    })
}

#[cfg(test)]
pub fn attack_consumption_rule_ops(
    managers: &BattleManagers,
    source_uid: i64,
    is_big_skill: bool,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let mut ops = hit_observer_attack_consumption_rule_ops(managers, source_uid, is_big_skill);
    if is_big_skill {
        ops.extend(big_skill_attack_consumption_rule_ops(managers, source_uid));
    }
    ops
}

pub fn be_attacked_consumption_rule_ops(
    managers: &BattleManagers,
    target_uid: i64,
    damage_types: &[crate::engine::skill::target::EntityDamageType],
    is_big_skill: bool,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .filter(|feature| feature.owner_uid == target_uid)
        .filter(|feature| {
            attr_only_cal_damage_attack::applies_to_any_incoming_damage(
                feature,
                damage_types,
                is_big_skill,
            )
        })
        .filter_map(|feature| {
            attr_only_cal_damage_attack::consume_rule_op(managers, &feature).map(|op| (feature, op))
        })
        .collect()
}

#[cfg(test)]
pub fn configured_command_origin(
    act_id: i32,
    expected_kind: registry::BuffActKind,
) -> Option<CommandOrigin> {
    crate::catalog::BattleCatalog::try_global()?.buff_act_origin(act_id, expected_kind)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffActFrameScope {
    CausingFrame,
    ParentFrame,
    SubscriberFrame,
    ActionFrame,
    ActionOrSubscriberFrame,
    IndependentEvent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffActFrameSource {
    Counterparty,
    EventTarget,
    Owner,
    Applier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffActFrameOwner {
    Subscriber,
    Instance,
    Reward {
        buff_id: i32,
    },
    SkillActionEffect {
        source_uid: i64,
        target_uid: i64,
        skill_id: i32,
    },
    Event,
    UntargetedEvent,
    Command,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BuffActRuleOp {
    pub op: RuleOp,
    pub scope: BuffActFrameScope,
    pub source: BuffActFrameSource,
    pub group_with_siblings: bool,
    pub frame_owner: BuffActFrameOwner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffActRuleError {
    MissingAssistCooldown(i64),
    ChargeSovereignCard(charge_sovereign_card::ChargeError),
    UnlockSovereignCard(unlock_sovereign_card::UnlockError),
    CreateSovereignCard(create_sovereign_card::CreateSovereignCardError),
    HedoneCounter(crate::engine::manager::hedone_counter::HedoneCounterError),
    HedoneCard(hedone_card::HedoneCardError),
    RecordReplaceMagicCircle(record_replace_magic_circle::RecordReplaceMagicCircleError),
}

impl From<record_replace_magic_circle::RecordReplaceMagicCircleError> for BuffActRuleError {
    fn from(value: record_replace_magic_circle::RecordReplaceMagicCircleError) -> Self {
        Self::RecordReplaceMagicCircle(value)
    }
}

impl From<crate::engine::manager::hedone_counter::HedoneCounterError> for BuffActRuleError {
    fn from(value: crate::engine::manager::hedone_counter::HedoneCounterError) -> Self {
        Self::HedoneCounter(value)
    }
}

impl From<hedone_card::HedoneCardError> for BuffActRuleError {
    fn from(value: hedone_card::HedoneCardError) -> Self {
        Self::HedoneCard(value)
    }
}

impl BuffActRuleOp {
    pub fn causing(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::CausingFrame,
            source: BuffActFrameSource::Counterparty,
            group_with_siblings: true,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn causing_parent(op: RuleOp) -> Self {
        Self {
            scope: BuffActFrameScope::ParentFrame,
            ..Self::causing(op)
        }
    }

    pub fn subscriber(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::SubscriberFrame,
            source: BuffActFrameSource::Counterparty,
            group_with_siblings: true,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn subscriber_from_owner(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::SubscriberFrame,
            source: BuffActFrameSource::Owner,
            group_with_siblings: true,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn instance(op: RuleOp) -> Self {
        Self {
            frame_owner: BuffActFrameOwner::Instance,
            ..Self::subscriber_from_owner(op)
        }
    }

    pub fn instance_from_applier(op: RuleOp) -> Self {
        Self {
            frame_owner: BuffActFrameOwner::Instance,
            ..Self::subscriber_from_applier(op)
        }
    }

    pub fn separate_subscriber_from_owner(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::SubscriberFrame,
            source: BuffActFrameSource::Owner,
            group_with_siblings: false,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn subscriber_from_applier(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::SubscriberFrame,
            source: BuffActFrameSource::Applier,
            group_with_siblings: true,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn separate_subscriber_from_applier(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::SubscriberFrame,
            source: BuffActFrameSource::Applier,
            group_with_siblings: false,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn independent_event(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::IndependentEvent,
            source: BuffActFrameSource::Counterparty,
            group_with_siblings: true,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn separate_independent_event(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::IndependentEvent,
            source: BuffActFrameSource::Counterparty,
            group_with_siblings: false,
            frame_owner: BuffActFrameOwner::Subscriber,
        }
    }

    pub fn separate_independent_command(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::IndependentEvent,
            source: BuffActFrameSource::Counterparty,
            group_with_siblings: false,
            frame_owner: BuffActFrameOwner::Command,
        }
    }

    pub fn skill_action_effect(
        op: RuleOp,
        source_uid: i64,
        target_uid: i64,
        skill_id: i32,
    ) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::ActionFrame,
            source: BuffActFrameSource::Owner,
            group_with_siblings: false,
            frame_owner: BuffActFrameOwner::SkillActionEffect {
                source_uid,
                target_uid,
                skill_id,
            },
        }
    }

    pub fn event(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::ActionFrame,
            source: BuffActFrameSource::EventTarget,
            group_with_siblings: false,
            frame_owner: BuffActFrameOwner::Event,
        }
    }

    pub fn untargeted_event_from_owner(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::ActionFrame,
            source: BuffActFrameSource::Owner,
            group_with_siblings: false,
            frame_owner: BuffActFrameOwner::UntargetedEvent,
        }
    }

    pub fn grouped_event(op: RuleOp) -> Self {
        Self {
            op,
            scope: BuffActFrameScope::SubscriberFrame,
            source: BuffActFrameSource::EventTarget,
            group_with_siblings: true,
            frame_owner: BuffActFrameOwner::Event,
        }
    }
}

#[cfg(test)]
pub fn rule_ops(
    managers: &BattleManagers,
    pool: &crate::engine::skill::target::TargetPool,
    catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    subscriber: &BuffActSubscriber,
    event: Option<&BattleEvent>,
) -> Option<Vec<BuffActRuleOp>> {
    try_rule_ops(registry::RuntimeContext {
        managers,
        pool,
        catalog,
        determinism,
        subscriber,
        event,
        paid_assist_grants: &[],
    })
    .ok()
    .flatten()
}

pub fn try_rule_ops(
    mut context: registry::RuntimeContext<'_>,
) -> Result<Option<Vec<BuffActRuleOp>>, BuffActRuleError> {
    let subscriber = context.subscriber;
    let event = context.event;
    let Some(definition) = registry::find(subscriber.key.definition.opcode, &subscriber.act_type)
    else {
        return Ok(None);
    };
    let ops = if subscriber.key.timing
        == crate::engine::event::subscription::ReactionTiming::AfterSettlement
        && let Some(handler) = definition.runtime.execution.after_settlement_handler
    {
        let Some(ops) = handler(&mut context) else {
            return Ok(None);
        };
        ops
    } else {
        match definition.runtime.execution.handler {
            registry::RuntimeHandlerSpec::Simple(handler) => {
                let Some(ops) = handler(&mut context) else {
                    return Ok(None);
                };
                scoped_rule_ops(
                    definition.runtime.frame.frame_scope,
                    definition.runtime.frame.frame_source,
                    ops,
                )
            }
            registry::RuntimeHandlerSpec::Scoped(handler) => {
                let Some(ops) = handler(&mut context) else {
                    return Ok(None);
                };
                ops
            }
            registry::RuntimeHandlerSpec::FallibleScoped(handler) => handler(&mut context)?,
            registry::RuntimeHandlerSpec::None => {
                let Some(ops) = registry::linked_rule_ops(
                    subscriber.owner_uid,
                    subscriber.key.definition.opcode,
                    &subscriber.act_type,
                    &subscriber.args,
                ) else {
                    return Ok(None);
                };
                scoped_rule_ops(
                    definition.runtime.frame.frame_scope,
                    definition.runtime.frame.frame_source,
                    ops,
                )
            }
        }
    };
    Ok(Some(with_runtime_marker(
        definition, subscriber, event, ops,
    )))
}

fn event_source_uid(event: &BattleEvent) -> Option<i64> {
    match event {
        BattleEvent::SkillAction(action) => Some(action.source_uid),
        BattleEvent::AllyAction(action) => Some(action.source_uid),
        BattleEvent::Hit(hit) => Some(hit.source_uid),
        BattleEvent::EntityDied(death) => Some(death.source_uid),
        BattleEvent::BuffAdded(change)
        | BattleEvent::BuffChanged(change)
        | BattleEvent::BuffRemoved(change) => Some(change.source_uid),
        BattleEvent::BuffStateChanged(change) => Some(change.source_uid),
        BattleEvent::HpLost { source_uid, .. } | BattleEvent::HpHealed { source_uid, .. } => {
            Some(*source_uid)
        }
        BattleEvent::ExPointChanged(change) | BattleEvent::ExPointOverflow(change) => {
            Some(change.source_uid)
        }
        BattleEvent::EurekaChanged(change) => Some(change.source_uid),
        BattleEvent::BuffFeatureTriggered(trigger) => Some(trigger.owner_uid),
        _ => None,
    }
}

fn scoped_rule_ops(
    scope: registry::RuntimeFrameScope,
    source: registry::RuntimeFrameSource,
    ops: Vec<RuleOp>,
) -> Vec<BuffActRuleOp> {
    let wrap = match scope {
        registry::RuntimeFrameScope::CausingFrame => BuffActRuleOp::causing,
        registry::RuntimeFrameScope::SubscriberFrame
        | registry::RuntimeFrameScope::SubscriberFramePublishAfter => BuffActRuleOp::subscriber,
        registry::RuntimeFrameScope::IndependentEvent => BuffActRuleOp::independent_event,
    };
    ops.into_iter()
        .map(wrap)
        .map(|mut op| {
            op.source = match source {
                registry::RuntimeFrameSource::Counterparty => BuffActFrameSource::Counterparty,
                registry::RuntimeFrameSource::Owner => BuffActFrameSource::Owner,
                registry::RuntimeFrameSource::Applier => BuffActFrameSource::Applier,
                registry::RuntimeFrameSource::EventTarget => BuffActFrameSource::EventTarget,
            };
            op
        })
        .collect()
}

pub fn setup_rule_ops(
    pool: &crate::engine::skill::target::TargetPool,
    managers: &BattleManagers,
    catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    subscriber: &crate::engine::skill::subscriber::BuffActSetupSubscriber,
    defender_start_round: Option<i32>,
) -> Option<Vec<RuleOp>> {
    let definition = registry::find(subscriber.key.opcode, subscriber.key.type_name)?;
    definition.setup.handler?(&registry::SetupContext {
        pool,
        managers,
        catalog,
        subscriber,
        defender_start_round,
    })
}

pub(crate) struct AttackAttributeScope {
    pub(crate) is_big_skill: bool,
    pub(crate) extra_action: bool,
    pub(crate) performs_extra_action: bool,
    pub(crate) source_performs_extra_action: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HpLossStateUpdate {
    pub command: crate::engine::manager::buff::BuffCommand,
    pub marker: crate::engine::manager::buff::BuffActInfoMarkerResult,
    pub after_hp: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttackReplacement {
    pub replaced_attr: AttrId,
    pub source_attr: AttrId,
    pub amount: i32,
    pub formula: crate::engine::damage::DamageFormula,
}

pub fn attack_replacement_rule(
    feature: &ActiveBuffFeature,
    hp: &crate::engine::manager::hp::HpManager,
) -> Option<AttackReplacement> {
    let definition = registry::find(feature.act_id()?, &feature.act_type)?;
    (definition.state.hooks.attack_replacement?)(feature, hp)
}

#[cfg(test)]
pub fn attack_replacement(
    feature: &ActiveBuffFeature,
    hp: &crate::engine::manager::hp::HpManager,
) -> Option<i32> {
    attack_replacement_rule(feature, hp).map(|replacement| replacement.amount)
}

pub fn direct_attack_replacement_rule_with_life_attack_rate(
    feature: &ActiveBuffFeature,
    hp: &crate::engine::manager::hp::HpManager,
    life_attack_rate_bonus: i32,
) -> Option<AttackReplacement> {
    if is_kind(
        feature,
        registry::BuffActKind::AttrOnlyCalDamageHpReplaceAttackCalSkillDamage,
    ) {
        return attr_only_cal_damage_hp_replace_attack::skill_attack_replacement_with_rate_bonus(
            feature,
            hp,
            life_attack_rate_bonus,
        );
    }
    direct_attack_replacement_rule(feature, hp)
}

pub fn direct_attack_replacement_rule(
    feature: &ActiveBuffFeature,
    hp: &crate::engine::manager::hp::HpManager,
) -> Option<AttackReplacement> {
    attack_replacement_rule(feature, hp).filter(|replacement| {
        replacement.formula != crate::engine::damage::DamageFormula::AdditionalDamage
    })
}

pub fn career_ratio_bonus(feature: &ActiveBuffFeature) -> i32 {
    match feature_kind(feature) {
        Some(registry::BuffActKind::CareerRatioFix) => career_ratio_fix::bonus(feature),
        _ => 0,
    }
}

pub fn forces_career_restraint(feature: &ActiveBuffFeature) -> bool {
    match feature_kind(feature) {
        Some(registry::BuffActKind::CareerRestraint) => career_restraint::active(feature),
        _ => false,
    }
}

#[cfg(test)]
mod tests;

mod attribute_delta;
mod runtime_marker;
mod transaction;

pub use attribute_delta::attack_attribute_delta;
#[cfg(test)]
pub use attribute_delta::attack_attribute_delta_for_skill;
pub use attribute_delta::calculated_attack_attribute_delta_for_skill;
pub use attribute_delta::dynamic_attribute_delta;
pub use attribute_delta::extra_action_performer_attribute_delta;
pub use attribute_delta::hp_loss_state_updates;
#[cfg(test)]
pub use attribute_delta::incoming_target_attack_attribute_delta;
pub use attribute_delta::incoming_target_attack_attributes;
pub use attribute_delta::target_attack_attribute_delta;
use runtime_marker::with_feature_runtime_markers;
use runtime_marker::with_runtime_marker;
use transaction::attribute_transaction_rule_ops;
use transaction::changed_features;
use transaction::ex_point_max_transaction_rule_ops;
use transaction::power_max_transaction_rule_ops;
pub(crate) use transaction::precedes_cant_get_exskill_grant_marker;
use transaction::sp_ex_point_max_transaction_rule_ops;
pub use transaction::transaction_publication;
#[cfg(test)]
pub use transaction::transaction_rule_ops;
pub use transaction::transaction_rule_ops_for;
