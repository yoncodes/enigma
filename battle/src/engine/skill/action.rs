mod payment;
pub use payment::ActionPayment;

use std::{num::NonZeroI32, sync::Arc};

use crate::engine::damage::DamageRateComposition;
use crate::engine::entity::attr::AttrId;
use crate::engine::skill::rule::{CommandOrigin, DefinitionKey};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DirectCriticals {
    pub(crate) damage: bool,
    pub(crate) primary_damage: bool,
    pub(crate) origin_damage: bool,
    pub(crate) heal: bool,
}

impl DirectCriticals {
    pub(crate) fn count(self) -> i32 {
        i32::from(self.damage) + i32::from(self.heal)
    }

    pub(crate) fn count_with_origin(self) -> i32 {
        i32::from(self.primary_damage) + i32::from(self.origin_damage) + i32::from(self.heal)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SkillPhase {
    SourceOpening,
    Immediate,
    Damage,
    AdditionalDamage,
    AfterDamage,
    HitPassives,
    AfterHit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillRequest {
    pub source_uid: i64,
    pub skill_id: i32,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SkillExecutionMode {
    #[default]
    Nested,
    NoAct,
    Direct,
    ExtraRound,
    NestedExtra,
    Active,
    Synchronization,
    DirectBig,
    Device,
    DeviceCard,
    Cloth,
}

impl SkillExecutionMode {
    pub(crate) fn completes_action(self) -> bool {
        matches!(
            self,
            Self::Active
                | Self::Direct
                | Self::ExtraRound
                | Self::Synchronization
                | Self::DirectBig
                | Self::Device
                | Self::DeviceCard
        )
    }

    pub(crate) fn publishes_completion(self) -> bool {
        self.completes_action() || self == Self::NestedExtra
    }

    pub(crate) fn finishes_selected_conduit_phase(self) -> bool {
        self == Self::Device
    }

    pub(crate) fn publishes_skill_lifecycle(self) -> bool {
        self != Self::NoAct
    }

    pub(crate) fn runs_attack_modifier_hooks(self) -> bool {
        self != Self::NoAct
    }

    pub(crate) fn runs_inline_in_open_action(self) -> bool {
        matches!(self, Self::Nested | Self::NoAct)
    }
}

pub(crate) fn performs_extra_action(
    card_index: i32,
    mode: SkillExecutionMode,
    extra_skill_kind: i32,
) -> bool {
    crate::engine::skill::buff_act::additional_damage::uses_costed_lane(extra_skill_kind)
        || (card_index == 0
            && matches!(
                mode,
                SkillExecutionMode::Active
                    | SkillExecutionMode::Synchronization
                    | SkillExecutionMode::NoAct
            ))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SkillStart {
    #[default]
    Immediate,
    /// Runs after the current action and its reactions as a child of that action.
    AfterCurrentAction,
    AfterShellReceipts,
    AfterLossBatch,
    Banked,
}

impl SkillStart {
    pub(crate) fn waits_for_current_action(self) -> bool {
        self != Self::Immediate
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillLifecycle {
    EmitterAttackStarted(crate::engine::manager::emitter::EmitterAttack),
    EmitterSkillEnded { source_uid: i64 },
    PhaseCompleted(SkillActionEvent),
    ActionCompleted(ActionEvent),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AttackAfflatus {
    pub primary: Option<NonZeroI32>,
    pub additional: Option<NonZeroI32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillActionEvent {
    pub attack_afflatus: AttackAfflatus,
    pub trigger: SkillTrigger,
    pub source_uid: i64,
    pub card_index: i32,
    pub skill_id: i32,
    pub target_uid: i64,
    pub target_uids: Vec<i64>,
    pub attacked_target_uids: Vec<i64>,
    pub phase: SkillPhase,
    pub skill_slot: i32,
    pub is_attack: bool,
    pub rank: i32,
    pub skill_type: i32,
    pub effect_tag: i32,
    pub assassinate: bool,
    pub ignore_riposte: bool,
    pub damage_amount: i32,
    pub kill_count: i32,
    pub crit_count: i32,
    pub guard_break_count: i32,
    pub additional_moxie: i32,
    pub extra_skill_kind: i32,
    pub mode: SkillExecutionMode,
    pub teammate_injury_count: i32,
    pub teammate_injury_count_not_reset: i32,
    pub team_injury_count_round: i32,
    pub card_enchants: Vec<i32>,
    pub buff_additions: Box<[BuffAddition]>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BuffAddition {
    pub buff_id: i32,
    pub stored: i32,
    pub admitted: i32,
    pub main_burn_overflow: i32,
}

pub(crate) fn main_burn_overflow(additions: &[BuffAddition]) -> i32 {
    additions
        .iter()
        .map(|addition| addition.main_burn_overflow)
        .fold(0, i32::saturating_add)
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ActionEvent {
    pub source_uid: i64,
    pub skill_id: i32,
    pub target_uid: i64,
    pub attack_target_uid: Option<i64>,
    pub(crate) primary_target_uid: Option<i64>,
    pub target_uids: Vec<i64>,
    pub skill_slot: i32,
    // The played card's hand index; 0 for a cast made by a skill.
    pub card_index: i32,
    pub is_attack: bool,
    pub rank: i32,
    pub(crate) judged_rank: Option<i32>,
    pub(crate) ultimate_rank: Option<i32>,
    pub skill_type: i32,
    pub effect_tag: i32,
    pub additional_moxie: i32,
    pub moxie_spent: i32,
    pub trigger: SkillTrigger,
    pub extra_skill_kind: i32,
    pub mode: SkillExecutionMode,
    pub is_interval: bool,
    pub assassinate: bool,
    pub damage_amount: i32,
    pub kill_count: i32,
    pub crit_count: i32,
    pub(crate) direct_criticals: DirectCriticals,
    pub(crate) crit_progress_banked: bool,
    pub(crate) status_applications:
        Option<Arc<Vec<super::buff_act::probability_status_grant::Application>>>,
    pub teammate_injury_count: i32,
    pub teammate_injury_count_not_reset: i32,
    pub team_injury_count_round: i32,
    pub card_enchants: Vec<i32>,
}

impl ActionEvent {
    pub(crate) fn apply_context(&self, context: &mut crate::engine::skill::target::TargetContext) {
        context.event_source_uid = self.source_uid;
        context.runtime_target_uid = self.target_uid;
        context.active_skill_id = self.skill_id;
        context.active_skill_source_uid = self.source_uid;
        context.active_skill_primary_target = self.primary_target_uid;
        context.active_skill_slot = self.skill_slot;
        context.active_skill_is_attack = self.is_attack;
        context.active_skill_rank = self.rank;
        context.judged_skill_rank = self.ultimate_rank.or(self.judged_rank);
        context.active_skill_type = self.skill_type;
        context.damage_target_count_kind = self.skill_type;
        context.active_skill_effect_tag = self.effect_tag;
        context.additional_moxie = self.additional_moxie;
        context.active_skill_mode = self.mode;
        context.extra_skill_kind = self.extra_skill_kind;
        context.action_damage_amount = self.damage_amount;
        context.action_dealt_damage = self.damage_amount > 0;
        context.action_kill_count = self.kill_count;
        context.action_crit_count = self.crit_count;
        context.action_direct_criticals = self.direct_criticals;
        context.crit_progress_banked = self.crit_progress_banked;
        context.active_skill_assassinate = self.assassinate;
        context.teammate_injury_count = self.teammate_injury_count;
        context.teammate_injury_count_not_reset = self.teammate_injury_count_not_reset;
        context.team_injury_count_round = self.team_injury_count_round;
        context.direct_skill_body = true;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SkillTarget {
    Inherited,
    #[default]
    Configured,
    LogicRule(i32),
    Explicit(i64),
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SkillTrigger {
    #[default]
    None,
    Inherited,
    UltimateRepeat,
    RoundEndHeal,
    Explicit(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PaidUltimate {
    pub cost: crate::engine::manager::ex_point::ExPointChange,
    pub priority_buff: i32,
}

/// Consumed talons belong to the generated skill. Half units let mixed colors
/// contribute to the combined amount before either color is rounded down.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RedOrBlueCounts {
    pub justice_twice: i32,
    pub peace_twice: i32,
}

impl RedOrBlueCounts {
    pub(crate) fn repeats(self, color: i32, divisor: i32) -> i32 {
        let twice = match color {
            1 => self.peace_twice,
            2 => self.justice_twice,
            3 => self.justice_twice.saturating_add(self.peace_twice),
            _ => 0,
        };
        twice.max(0) / 2 / divisor.max(1)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillInvocation {
    pub(crate) red_or_blue_counts: RedOrBlueCounts,
    pub plan: SkillRequest,
    pub card_index: i32,
    pub additional_moxie: i32,
    pub moxie_spent: i32,
    pub(crate) paid_ultimate: Option<PaidUltimate>,
    pub(crate) action_payment: Option<ActionPayment>,
    pub condition_key: Option<DefinitionKey>,
    pub(crate) passive_source: crate::engine::entity::passive::PassiveSourceKind,
    pub(crate) reaction_multiplicity_key: Option<DefinitionKey>,
    pub condition_slots: ConditionSlots,
    pub(crate) reaction_batch_id: Option<u64>,
    pub(crate) reaction_occurrence: i32,
    pub(crate) reaction_action_path: Option<Vec<usize>>,
    pub phase: Option<SkillPhase>,
    pub target: SkillTarget,
    pub(crate) requires_live_pair: bool,
    pub frame_target: Option<i64>,
    pub extra_skill_kind: Option<crate::engine::skill::condition::extra::ExtraSkillKind>,
    /// Whether target-owned "when the attacker performs an extra action" rules observe this cast.
    /// Defaults to the configured extra-skill kind when the producer does not override it.
    pub target_observed_extra_action: Option<bool>,
    pub rate_modifier: Option<SkillRateModifier>,
    pub(crate) channel_rate_buff: Option<i32>,
    pub trigger: SkillTrigger,
    pub mode: SkillExecutionMode,
    pub(crate) converted_incantation: bool,
    pub start: SkillStart,
    /// Exact rule whose progress resumes when this cast starts.
    pub release_progress: Option<super::rule::ConfiguredRuleKey>,
    pub(crate) refund_rule_progress: Option<RuleProgressRefund>,
    /// Hand settlement owned by this generated action's start.
    pub action_hand_settlement: Option<CommandOrigin>,
    pub card_enchants: Vec<i32>,
    pub recorded_skill: Option<SkillRequest>,
    pub(crate) round_cap: Option<BuffActRoundCap>,
    pub(crate) target_hp_below_permille: Option<TargetHpBelowPermille>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub enum ConditionSlots {
    #[default]
    All,
    One(usize),
    Sequence(Vec<usize>),
}

impl ConditionSlots {
    pub(crate) fn includes(&self, index: usize) -> bool {
        match self {
            Self::All => true,
            Self::One(selected) => *selected == index,
            Self::Sequence(selected) => selected.contains(&index),
        }
    }

    pub(crate) fn settles_before_next(&self, index: usize) -> bool {
        matches!(
            self,
            Self::Sequence(selected) if selected.last().is_some_and(|&last| index < last)
        )
    }

    pub(crate) fn single(&self) -> Option<usize> {
        match self {
            Self::One(index) => Some(*index),
            _ => None,
        }
    }
}

impl From<Option<usize>> for ConditionSlots {
    fn from(slot: Option<usize>) -> Self {
        slot.map_or(Self::All, Self::One)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BuffActRoundCap {
    pub owner_uid: i64,
    pub buff_uid: i64,
    pub key: DefinitionKey,
    pub limit: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TargetHpBelowPermille {
    pub target_uid: i64,
    pub hp_permille: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuleProgressRefund {
    pub owner_uid: i64,
    pub instance_uid: i64,
    pub key: DefinitionKey,
    pub threshold: i32,
}

impl From<SkillRequest> for SkillInvocation {
    fn from(plan: SkillRequest) -> Self {
        Self {
            plan,
            card_index: 0,
            additional_moxie: 0,
            moxie_spent: 0,
            paid_ultimate: None,
            action_payment: None,
            condition_key: None,
            passive_source: Default::default(),
            reaction_multiplicity_key: None,
            condition_slots: ConditionSlots::All,
            reaction_batch_id: None,
            reaction_occurrence: 0,
            reaction_action_path: None,
            phase: None,
            target: SkillTarget::Configured,
            requires_live_pair: false,
            frame_target: None,
            extra_skill_kind: None,
            target_observed_extra_action: None,
            rate_modifier: None,
            channel_rate_buff: None,
            trigger: SkillTrigger::None,
            mode: SkillExecutionMode::Nested,
            converted_incantation: false,
            start: SkillStart::Immediate,
            release_progress: None,
            refund_rule_progress: None,
            action_hand_settlement: None,
            card_enchants: Vec::new(),
            red_or_blue_counts: RedOrBlueCounts::default(),
            recorded_skill: None,
            round_cap: None,
            target_hp_below_permille: None,
        }
    }
}

#[cfg(test)]
mod invocation_tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillRateAmount {
    Fixed(i32),
    GaugeCurrent {
        key: crate::engine::manager::gauge::GaugeKey,
        limit: i32,
        factor: i32,
        count: i32,
    },
    GaugeScaled {
        key: crate::engine::manager::gauge::GaugeKey,
        limit: i32,
        rate: i32,
        divisor: i32,
    },
    SelfBuffTypeAmount {
        owner_uid: i64,
        buff_type: i32,
        rate: i32,
    },
}

impl SkillRateAmount {
    pub const fn gauge_current(
        key: crate::engine::manager::gauge::GaugeKey,
        limit: i32,
        factor: i32,
        count: i32,
    ) -> Self {
        Self::GaugeCurrent {
            key,
            limit,
            factor,
            count,
        }
    }

    pub const fn gauge_scaled(
        key: crate::engine::manager::gauge::GaugeKey,
        limit: i32,
        rate: i32,
        divisor: i32,
    ) -> Self {
        Self::GaugeScaled {
            key,
            limit,
            rate,
            divisor,
        }
    }

    pub const fn self_buff_type_amount(owner_uid: i64, buff_type: i32, rate: i32) -> Self {
        Self::SelfBuffTypeAmount {
            owner_uid,
            buff_type,
            rate,
        }
    }

    pub const fn fixed_value(self) -> Option<i32> {
        match self {
            Self::Fixed(value) => Some(value),
            Self::GaugeCurrent { .. }
            | Self::GaugeScaled { .. }
            | Self::SelfBuffTypeAmount { .. } => None,
        }
    }

    pub(crate) const fn freezes_before_post_immediate_buffs(self) -> bool {
        matches!(self, Self::GaugeCurrent { .. })
    }

    pub fn resolve(self, gauges: &crate::engine::manager::gauge::GaugeManager) -> i32 {
        match self {
            Self::Fixed(value) => value,
            Self::GaugeCurrent {
                key,
                limit,
                factor,
                count,
            } if limit >= 0 && factor >= 0 && count >= 0 => {
                let current = i64::from(
                    gauges
                        .get(key)
                        .map(|state| state.current)
                        .unwrap_or_default()
                        .clamp(0, limit),
                );
                (current * i64::from(factor) * i64::from(count))
                    .try_into()
                    .unwrap_or(i32::MAX)
            }
            Self::GaugeScaled {
                key,
                limit,
                rate,
                divisor,
            } if divisor > 0 && rate > 0 && limit > 0 => {
                let current = i64::from(
                    gauges
                        .get(key)
                        .map(|state| state.current)
                        .unwrap_or_default()
                        .clamp(0, limit),
                );
                (current * i64::from(rate) * 1000 / i64::from(divisor))
                    .try_into()
                    .unwrap_or(i32::MAX)
            }
            Self::GaugeCurrent { .. }
            | Self::GaugeScaled { .. }
            | Self::SelfBuffTypeAmount { .. } => 0,
        }
    }

    pub fn resolve_for_damage(self, managers: &crate::engine::manager::BattleManagers) -> i32 {
        match self {
            Self::SelfBuffTypeAmount {
                owner_uid,
                buff_type,
                rate,
            } => rate.saturating_mul(managers.buff.buff_type_amount(owner_uid, buff_type)),
            other => other.resolve(&managers.gauge),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillRateModifier {
    pub target_uid: i64,
    pub opcode: i32,
    pub amount: SkillRateAmount,
    pub career_scaled: bool,
    pub composition: DamageRateComposition,
}

impl SkillRateModifier {
    pub const fn fixed_value(self) -> Option<i32> {
        self.amount.fixed_value()
    }

    pub const fn fixed(target_uid: i64, opcode: i32, delta: i32, career_scaled: bool) -> Self {
        Self::new(
            target_uid,
            opcode,
            SkillRateAmount::Fixed(delta),
            career_scaled,
        )
    }

    pub const fn new(
        target_uid: i64,
        opcode: i32,
        amount: SkillRateAmount,
        career_scaled: bool,
    ) -> Self {
        Self {
            target_uid,
            opcode,
            amount,
            career_scaled,
            composition: DamageRateComposition::Additive,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdditionalDamageModifier {
    pub origin: CommandOrigin,
    pub buff_id: i32,
    pub bound_buff: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PostImmediateTargetBuffModifier {
    pub origin: CommandOrigin,
    pub buff_id: i32,
    pub amount: i32,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SkillModifiers {
    pub rates: Vec<SkillRateModifier>,
    pub attack_attributes: Vec<(AttrId, i32)>,
    pub caster_attack_bonus: i32,
    pub caster_penetration: i32,
    pub origin_damage_rate_bonus: i32,
    pub shared_attack_attributes: Vec<(AttrId, i32)>,
    pub redirected_damage_targets: Vec<i64>,
    pub force_critical: bool,
    pub ignore_riposte: bool,
    pub excess_crit_conversion_rate: i32,
    pub standard_crit_conversion_rate: i32,
    pub bullet_crit_conversion_rate: i32,
    pub career_ratio_bonus: i32,
    pub attack_career: Option<i32>,
    pub additional_attack_career: Option<i32>,
    pub force_career_restraint: bool,
    pub additional_damage: Vec<AdditionalDamageModifier>,
    pub post_immediate_target_buffs: Vec<PostImmediateTargetBuffModifier>,
    pub target_attack_attributes: std::collections::HashMap<i64, Vec<(AttrId, i32)>>,
    pub consume_team_injury_count_round: Option<DefinitionKey>,
    pub applied_action_start_missing_hp: Vec<(i32, [i32; 4])>,
}

impl SkillModifiers {
    pub(crate) fn primary_attack_attributes(&self) -> Vec<(AttrId, i32)> {
        let mut attributes = self.attack_attributes.clone();
        if self.caster_penetration != 0 {
            attributes.push((AttrId::Penetration, self.caster_penetration));
        }
        attributes
    }

    pub(crate) fn origin_attack_attributes(&self, target_uid: i64) -> Vec<(AttrId, i32)> {
        let mut attributes = self.attack_attributes.clone();
        if let Some(target_attributes) = self.target_attack_attributes.get(&target_uid) {
            attributes.extend_from_slice(target_attributes);
        }
        attributes
    }

    pub(crate) fn critical_conversion_rate(&self) -> i32 {
        let selected = match (
            self.standard_crit_conversion_rate,
            self.bullet_crit_conversion_rate,
        ) {
            (0, rate) | (rate, 0) => rate,
            (standard, bullet) => standard.max(bullet),
        };
        self.excess_crit_conversion_rate.saturating_add(selected)
    }

    pub(crate) fn merge(&mut self, mut other: Self) {
        self.rates.append(&mut other.rates);
        self.attack_attributes.append(&mut other.attack_attributes);
        self.caster_attack_bonus = self
            .caster_attack_bonus
            .saturating_add(other.caster_attack_bonus);
        self.caster_penetration += other.caster_penetration;
        self.origin_damage_rate_bonus = self
            .origin_damage_rate_bonus
            .saturating_add(other.origin_damage_rate_bonus);
        self.shared_attack_attributes
            .append(&mut other.shared_attack_attributes);
        for target_uid in other.redirected_damage_targets {
            if !self.redirected_damage_targets.contains(&target_uid) {
                self.redirected_damage_targets.push(target_uid);
            }
        }
        self.force_critical |= other.force_critical;
        self.ignore_riposte |= other.ignore_riposte;
        self.excess_crit_conversion_rate += other.excess_crit_conversion_rate;
        self.standard_crit_conversion_rate += other.standard_crit_conversion_rate;
        self.bullet_crit_conversion_rate += other.bullet_crit_conversion_rate;
        self.career_ratio_bonus += other.career_ratio_bonus;
        self.attack_career = self.attack_career.or(other.attack_career);
        self.additional_attack_career = self
            .additional_attack_career
            .or(other.additional_attack_career);
        self.force_career_restraint |= other.force_career_restraint;
        self.additional_damage.append(&mut other.additional_damage);
        self.post_immediate_target_buffs
            .append(&mut other.post_immediate_target_buffs);
        for (target_uid, mut attributes) in other.target_attack_attributes {
            self.target_attack_attributes
                .entry(target_uid)
                .or_default()
                .append(&mut attributes);
        }
        self.consume_team_injury_count_round = self
            .consume_team_injury_count_round
            .or(other.consume_team_injury_count_round);
        for slot in other.applied_action_start_missing_hp {
            if !self.applied_action_start_missing_hp.contains(&slot) {
                self.applied_action_start_missing_hp.push(slot);
            }
        }
    }

    pub(crate) fn freeze_rate_amounts(
        &mut self,
        gauges: &crate::engine::manager::gauge::GaugeManager,
    ) {
        for modifier in &mut self.rates {
            if modifier.amount.freezes_before_post_immediate_buffs() {
                modifier.amount = SkillRateAmount::Fixed(modifier.amount.resolve(gauges));
            }
        }
    }
}

#[cfg(test)]
mod rate_amount_tests;
