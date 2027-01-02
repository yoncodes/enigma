use crate::engine::mechanic::bloodtithe::progress as bloodtithe_progress;

use super::{
    act_order, active_skill, battle_tag, buff, card, career, conduit, entity_count, extra, hp,
    indicator, injury, lifecycle, magic_circle, no_action_unit, none,
    parse::{self, ParsedCondition, ParsedConditionKind},
    player, rank, resource, sovereign_card, target_identity, team_buff_layers, trigger,
};
use crate::engine::{
    entity::passive::PassiveSourceKind,
    event::{
        kind::EventKind,
        subscription::{PublicationPhase, ReactionTiming},
    },
    skill::{
        action::SkillPhase,
        behavior::classify::BehaviorKind,
        effect::SkillEffectSlot,
        rule::{DefinitionKey, SetupStage},
        target::{
            BehaviorTargetOrder,
            request::{ALL_ENEMIES_TARGET_CODE, ALLIED_SIDE_TARGET_CODE, SOURCE_TARGET_CODE},
        },
    },
};

mod metadata;
pub(crate) mod publication;

pub(crate) use publication::PublicationRule;
mod psychube_cast;
mod received_target_count;
pub(crate) mod round_limit;

use metadata::{
    defender_setup_after_power_clear, reaction_targets_delegated_anchor, received_target_count,
};

pub use metadata::{
    actions_only, active_actions_only, after_action, after_field_level_skill, after_shared_hit,
    after_skill, ally_action_buff_grant, attack_only, attack_target_observes, attacked_skills,
    battle_rule_after_shared_hit, before_publish, child_targets_event, companion_setup,
    condition_target_observes, definition, event_target_observes, event_trigger,
    filters_behavior_targets, hp_thresholds, in_causing_frame, in_event_sibling_frame,
    in_independent_frame, in_shared_independent_frame, incoming_attack_modifier,
    initial_critical_follow_up, late_ally_action, latest_holder_grant,
    matching_buff_act_owns_behavior, once_per_action, once_per_event_batch,
    opening_buff_maintenance, opening_owner_both_sides, opposing_array_entrant,
    opposing_array_event, opposing_array_setup, opposing_target_observes, opposing_team_observes,
    orders_behavior_targets, predicate, psychube_after_action,
    psychube_requires_synchronization_damage, reaction_targets_causing_frame,
    reaction_targets_event, reaction_targets_event_source, reaction_targets_owner,
    reaction_targets_owner_on_side, reactivates_on, reads_action_start,
    repeats_per_share_recipient, setup_in_side_frame, setup_route, side_reaction_frame,
    skip_energy_cards, team_observes, uses_active_skill_target_group, uses_active_skill_targets,
    uses_event_subject, uses_hit_targets,
};
use metadata::{
    after_each_hit, after_hit_observers, after_settlement, behavior_trigger, bloodtithe_gain,
    cast_psychube, enemy_buff_family_self_grant, group_reaction_v7, late_round_start_card,
    moxie_spend_targets, opens_field_level_grant, per_owned_passive_v7, phased_predicate,
    qualifies_drivers, reads_psychube_target_at_action_start, released_target_hit,
    requires_behaviors, requires_event_driver, self_origin_damage_targets, shows_empty_cast,
    strict_arguments, team_buff_layer_reward, timed_array_deployment, uses_inherited_skill_targets,
    with_attacker_setup_override, with_defender_companion_setup,
};
pub use table::DEFINITIONS;
pub(crate) use table::*;

pub type Parser = fn(i32, &str, &[String]) -> Option<ParsedConditionKind>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionRole {
    Predicate,
    Trigger {
        event: EventKind,
        phase: Option<SkillPhase>,
    },
    Setup {
        stage: SetupStage,
        priority: i32,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConditionReadTiming {
    #[default]
    Current,
    ActionStart,
    PsychubeTargetAtActionStart,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SetupFrameScope {
    Side,
    #[default]
    Entity,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum OpeningOwnerEligibility {
    #[default]
    PlayerSide,
    BothSides,
    BuffMaintenance,
}

impl OpeningOwnerEligibility {
    pub(crate) fn includes_defender(self, slot: &SkillEffectSlot) -> bool {
        match self {
            Self::PlayerSide => false,
            Self::BothSides => true,
            Self::BuffMaintenance => {
                let [condition] = slot.conditions.as_slice() else {
                    return false;
                };
                let ParsedConditionKind::BuffId {
                    mode: buff::BuffConditionMode::Absent,
                    buff_ids,
                } = &condition.kind
                else {
                    return false;
                };
                let [buff_id] = buff_ids.as_slice() else {
                    return false;
                };
                slot.behavior.spec.kind == BehaviorKind::AddBuff
                    && slot.behavior.arg(0) == Some(*buff_id)
                    && match (slot.condition_target.code, slot.target.code) {
                        (SOURCE_TARGET_CODE, SOURCE_TARGET_CODE) => true,
                        (ALLIED_SIDE_TARGET_CODE, ALLIED_SIDE_TARGET_CODE) => {
                            !slot.target_from_condition
                                && slot.condition_target.raw.is_empty()
                                && slot.target.raw.is_empty()
                        }
                        _ => false,
                    }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ConsequencePolicy {
    #[default]
    Default,
    NormalBuffGrant,
    AllyActionBuffGrant,
    LatestHolderGrant,
    AfterHitCast,
    AfterHitCastCleanup,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BehaviorOwnership {
    #[default]
    Skill,
    MatchingBuffAct,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BehaviorTargetSource {
    #[default]
    Resolved,
    ActiveSkillTargets,
    ActiveSkillTargetGroup,
    InheritedSkillTargets,
    HitTargets,
    EventSubject,
}

impl BehaviorTargetSource {
    pub fn uses_active_skill_targets(self, inherits_action_targets: bool) -> bool {
        matches!(
            self,
            Self::ActiveSkillTargets | Self::ActiveSkillTargetGroup
        ) || (inherits_action_targets && self == Self::InheritedSkillTargets)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChildTargetSource {
    #[default]
    Behavior,
    Event,
    MoxieSpender,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReactionFrameTarget {
    #[default]
    Counterparty,
    Owner,
    OwnerOnSide,
    EventTarget,
    EventSource,
    CausingFrame,
    DelegatedAnchor,
    EnemyBuffFamilySelfGrant,
    SelfOriginDamage,
}

impl ReactionFrameTarget {
    pub(crate) fn for_slot(self, slot: Option<&SkillEffectSlot>) -> Self {
        if self == Self::SelfOriginDamage {
            return if slot.is_some_and(|slot| {
                slot.condition_target.code == SOURCE_TARGET_CODE
                    && slot.target.code == SOURCE_TARGET_CODE
                    && crate::engine::skill::behavior::registry::find(&slot.behavior)
                        .is_some_and(|behavior| behavior.kind == BehaviorKind::OriginDamage)
            }) {
                Self::CausingFrame
            } else {
                Self::Counterparty
            };
        }
        if self != Self::EnemyBuffFamilySelfGrant {
            return self;
        }
        if slot.is_some_and(|slot| {
            slot.condition_target.code == ALL_ENEMIES_TARGET_CODE
                && slot.target.code == SOURCE_TARGET_CODE
                && matches!(
                    slot.conditions.as_slice(),
                    [ParsedCondition {
                        kind: ParsedConditionKind::BuffFamilyAdded(_),
                        ..
                    }]
                )
                && crate::engine::skill::behavior::registry::find(&slot.behavior).is_some_and(
                    |behavior| {
                        behavior.key == crate::engine::skill::behavior::registry::ADD_BUFF_KEY
                    },
                )
        }) {
            Self::Owner
        } else {
            Self::Counterparty
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReactionFrameSource {
    #[default]
    Subscriber,
    Side,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReactionObserverScope {
    #[default]
    AnySubscriber,
    EventTarget,
    ConditionTarget,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReactionFrameScope {
    #[default]
    Subscriber,
    Causing,
    EventSibling,
    Independent,
    // One root per event dispatch, one wrapper per reacting skill under it.
    SharedIndependent,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SkillActionObserver {
    #[default]
    Actor,
    AttackTarget,
    OpposingTarget,
    Team,
    OpposingTeam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackModifierSide {
    IncomingTarget,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SkillActionTriggerPolicy {
    #[default]
    Default,
    AttackOnly,
    ActionsOnly,
    ActiveActionsOnly,
    SkipEnergyCards,
    InitialCriticalFollowUp,
    PsychubeRequiresSynchronizationDamage,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ReactionMultiplicity {
    #[default]
    PerEvent,
    OncePerEventBatch,
    OncePerAction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactionTimingPolicy {
    Fixed(ReactionTiming),
    AfterFieldLevelSkill,
    CastPsychube,
    PsychubeAfterActionV6,
    ReceivedTargetCount,
    ByPassiveSource {
        psychube: ReactionTiming,
        battle_rule: ReactionTiming,
        fallback: ReactionTiming,
    },
}

impl ReactionTimingPolicy {
    pub const fn resolve(self, source: PassiveSourceKind) -> ReactionTiming {
        match self {
            Self::Fixed(timing) => timing,
            Self::AfterFieldLevelSkill => ReactionTiming::Immediate,
            Self::CastPsychube => ReactionTiming::AfterSkill,
            Self::PsychubeAfterActionV6 => match source {
                PassiveSourceKind::Psychube => ReactionTiming::AfterAction,
                _ => ReactionTiming::Immediate,
            },
            Self::ReceivedTargetCount => ReactionTiming::AfterSharedHit,
            Self::ByPassiveSource {
                psychube,
                battle_rule,
                fallback,
            } => match source {
                PassiveSourceKind::Psychube => psychube,
                PassiveSourceKind::BattleRule => battle_rule,
                _ => fallback,
            },
        }
    }

    pub(crate) fn resolve_slot(
        self,
        source: PassiveSourceKind,
        slot: Option<&SkillEffectSlot>,
        condition: DefinitionKey,
        version: crate::engine::fight::versions::FightVersion,
    ) -> ReactionTiming {
        match self {
            Self::CastPsychube => psychube_cast::resolve(source, slot, condition),
            Self::PsychubeAfterActionV6 => match (version, source) {
                (crate::engine::fight::versions::FightVersion::V6, PassiveSourceKind::Psychube) => {
                    ReactionTiming::AfterAction
                }
                _ => ReactionTiming::Immediate,
            },
            Self::ReceivedTargetCount => received_target_count::resolve(slot),
            _ => self.resolve(source),
        }
    }
}

impl SkillActionTriggerPolicy {
    pub const fn child_skill_kind(self) -> Option<extra::ExtraSkillKind> {
        match self {
            Self::Default
            | Self::AttackOnly
            | Self::ActionsOnly
            | Self::ActiveActionsOnly
            | Self::SkipEnergyCards
            | Self::PsychubeRequiresSynchronizationDamage => None,
            Self::InitialCriticalFollowUp => Some(extra::ExtraSkillKind::FollowUp),
        }
    }

    pub fn rejects_action(
        self,
        is_attack: bool,
        mode: crate::engine::skill::action::SkillExecutionMode,
        passive_source: PassiveSourceKind,
        damage_amount: i32,
        reacts_to_own_cast: bool,
    ) -> bool {
        match self {
            Self::AttackOnly => !is_attack,
            Self::ActionsOnly => !reacts_to_own_cast && !mode.completes_action(),
            Self::ActiveActionsOnly => {
                mode != crate::engine::skill::action::SkillExecutionMode::Active
            }
            Self::SkipEnergyCards => {
                mode == crate::engine::skill::action::SkillExecutionMode::DeviceCard
            }
            Self::PsychubeRequiresSynchronizationDamage => {
                passive_source == PassiveSourceKind::Psychube
                    && mode == crate::engine::skill::action::SkillExecutionMode::Synchronization
                    && damage_amount == 0
            }
            Self::Default | Self::InitialCriticalFollowUp => false,
        }
    }

    pub const fn rejects_extra_skill(self, extra_skill_kind: i32) -> bool {
        matches!(self, Self::InitialCriticalFollowUp) && extra_skill_kind != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupMultiplicity {
    PerSkill,
    PerOwnedPassiveV7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpposingArrayRoute {
    SetupBySide,
    SetupPerEntrant,
    Event,
}

pub struct ConditionDefinition {
    pub key: DefinitionKey,
    pub parse: Parser,
    pub(crate) strict_arguments: bool,
    pub role: ConditionRole,
    pub(crate) qualified_drivers: &'static [DefinitionKey],
    pub(crate) required_event_driver: Option<EventKind>,
    pub(crate) required_behaviors: &'static [DefinitionKey],
    pub(crate) behavior_trigger: Option<(DefinitionKey, ConditionRole)>,
    pub read_timing: ConditionReadTiming,
    pub dependencies: &'static [EventKind],
    pub dependency_phase: Option<SkillPhase>,
    pub publication: PublicationPhase,
    pub(crate) publication_rule: Option<PublicationRule>,
    pub reaction_timing: ReactionTimingPolicy,
    pub reaction_multiplicity: ReactionMultiplicity,
    pub(crate) grouped_reaction_v7: Option<BehaviorKind>,
    pub consequence: ConsequencePolicy,
    pub behavior_ownership: BehaviorOwnership,
    pub standalone_behavior: Option<DefinitionKey>,
    pub filters_behavior_targets: bool,
    pub repeats_per_share_recipient: bool,
    pub behavior_target_order: BehaviorTargetOrder,
    pub behavior_target_source: BehaviorTargetSource,
    pub child_target_source: ChildTargetSource,
    pub reaction_observer_scope: ReactionObserverScope,
    pub reaction_frame_source: ReactionFrameSource,
    pub reaction_frame_target: ReactionFrameTarget,
    pub reaction_frame_scope: ReactionFrameScope,
    pub shows_empty_cast: bool,
    pub opens_field_level_grant: bool,
    pub skill_action_observer: SkillActionObserver,
    pub skill_action_trigger: SkillActionTriggerPolicy,
    pub attack_modifier_side: Option<AttackModifierSide>,
    pub companion_setup: &'static [(SetupStage, i32)],
    defender_companion_setup: Option<(SetupStage, i32)>,
    pub reactivation_events: &'static [EventKind],
    pub setup_frame_scope: SetupFrameScope,
    pub setup_multiplicity: SetupMultiplicity,
    pub(crate) opposing_array: Option<OpposingArrayRoute>,
    pub(crate) defender_setup_after_power_clear: bool,
    round_start_card_behaviors: &'static [DefinitionKey],
    pub(crate) opening_owner_eligibility: OpeningOwnerEligibility,
    pub(crate) attacker_setup_override: Option<(SetupStage, i32)>,
}

impl ConditionDefinition {
    pub(crate) fn entry_setup_order(&self) -> (u8, i32) {
        let stage = match self.role {
            ConditionRole::Setup { stage, priority } => Some((stage, priority)),
            _ => self.companion_setup.first().copied(),
        };
        match stage {
            Some((stage, priority)) => (stage as u8, priority),
            None => (u8::MAX, i32::MAX),
        }
    }

    pub(crate) fn runs_after_card_reactions(
        &self,
        behavior: &crate::engine::skill::behavior::classify::BehaviorKey,
    ) -> bool {
        self.round_start_card_behaviors
            .iter()
            .any(|key| key.matches(behavior.opcode, &behavior.type_name))
    }

    pub(crate) fn defers_defender_entry(&self) -> bool {
        self.defender_companion_setup == Some((SetupStage::DefenderEntryActivation, 0))
    }

    pub(crate) fn has_companion_setup(
        &self,
        stage: SetupStage,
        priority: i32,
        owner: Option<(crate::engine::fight::versions::FightVersion, i32)>,
    ) -> bool {
        use crate::engine::fight::{rules::Side, versions::FightVersion};

        if let Some((FightVersion::V7, team)) = owner
            && Side::Defender.is(team)
            && let Some(route) = self.defender_companion_setup
        {
            return route == (stage, priority);
        }
        self.companion_setup.contains(&(stage, priority))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ConditionMetadata {
    pub role: ConditionRole,
    strict_arguments: bool,
    qualified_drivers: &'static [DefinitionKey],
    required_event_driver: Option<EventKind>,
    required_behaviors: &'static [DefinitionKey],
    behavior_trigger: Option<(DefinitionKey, ConditionRole)>,
    pub read_timing: ConditionReadTiming,
    pub dependencies: &'static [EventKind],
    pub dependency_phase: Option<SkillPhase>,
    pub publication: PublicationPhase,
    pub(crate) publication_rule: Option<PublicationRule>,
    pub reaction_timing: ReactionTimingPolicy,
    pub reaction_multiplicity: ReactionMultiplicity,
    grouped_reaction_v7: Option<BehaviorKind>,
    pub consequence: ConsequencePolicy,
    pub behavior_ownership: BehaviorOwnership,
    pub standalone_behavior: Option<DefinitionKey>,
    pub filters_behavior_targets: bool,
    pub repeats_per_share_recipient: bool,
    pub behavior_target_order: BehaviorTargetOrder,
    pub behavior_target_source: BehaviorTargetSource,
    pub child_target_source: ChildTargetSource,
    pub reaction_observer_scope: ReactionObserverScope,
    pub reaction_frame_source: ReactionFrameSource,
    pub reaction_frame_target: ReactionFrameTarget,
    pub reaction_frame_scope: ReactionFrameScope,
    pub shows_empty_cast: bool,
    pub opens_field_level_grant: bool,
    pub skill_action_observer: SkillActionObserver,
    pub skill_action_trigger: SkillActionTriggerPolicy,
    pub attack_modifier_side: Option<AttackModifierSide>,
    pub companion_setup: &'static [(SetupStage, i32)],
    defender_companion_setup: Option<(SetupStage, i32)>,
    pub reactivation_events: &'static [EventKind],
    pub setup_frame_scope: SetupFrameScope,
    setup_multiplicity: SetupMultiplicity,
    pub(crate) opposing_array: Option<OpposingArrayRoute>,
    pub(crate) defender_setup_after_power_clear: bool,
    round_start_card_behaviors: &'static [DefinitionKey],
    pub(crate) opening_owner_eligibility: OpeningOwnerEligibility,
    attacker_setup_override: Option<(SetupStage, i32)>,
}

macro_rules! condition_definitions {
    ($([$($opcode:literal $(as $name:ident)?),+ $(,)?] $type_name:literal => $parse:path, $role:expr);+ $(;)?) => {
        pub const DEFINITIONS: &[ConditionDefinition] =
            &[$($(definition($opcode, $type_name, $parse, $role)),+),+];
        $($($(pub(crate) const $name: DefinitionKey = DefinitionKey::new($opcode, $type_name);)?)+)+
    };
}

mod table;

/// Parses conditions only after an exact `(opcode, type_name)` registry match.
/// Evaluation consumes this predicate and remains separate from state mutation.
#[cfg(test)]
pub fn parse(opcode: i32, type_name: &str, args: &[String]) -> Option<ParsedConditionKind> {
    let definition = find_key(opcode, type_name)?;
    (definition.parse)(opcode, type_name, args)
}

pub fn find_key(opcode: i32, type_name: &str) -> Option<&'static ConditionDefinition> {
    definitions().find(|definition| definition.key.matches(opcode, type_name))
}

pub(crate) fn opening_owner_eligibility(
    opcode: i32,
    type_name: &str,
) -> Option<OpeningOwnerEligibility> {
    find_key(opcode, type_name).map(|definition| definition.opening_owner_eligibility)
}

pub fn definitions() -> impl Iterator<Item = &'static ConditionDefinition> {
    DEFINITIONS.iter()
}

pub fn conditions_filter_behavior_targets(conditions: &[ParsedCondition]) -> bool {
    super::query::find(conditions, &|condition| {
        find_key(condition.opcode, &condition.type_name)
            .is_some_and(|definition| definition.filters_behavior_targets)
    })
    .is_some()
}

pub fn behavior_target_order(conditions: &[ParsedCondition]) -> Option<BehaviorTargetOrder> {
    super::query::find(conditions, &|condition| {
        find_key(condition.opcode, &condition.type_name).is_some_and(|definition| {
            definition.behavior_target_order != BehaviorTargetOrder::Resolved
        })
    })
    .and_then(|condition| find_key(condition.opcode, &condition.type_name))
    .map(|definition| definition.behavior_target_order)
}

pub fn conditions_repeat_per_share_recipient(conditions: &[ParsedCondition]) -> bool {
    super::query::find(conditions, &|condition| {
        find_key(condition.opcode, &condition.type_name)
            .is_some_and(|definition| definition.repeats_per_share_recipient)
    })
    .is_some()
}

pub fn conditions_use_active_skill_targets(
    conditions: &[ParsedCondition],
    inherits_action_targets: bool,
) -> bool {
    super::query::find(conditions, &|condition| {
        find_key(condition.opcode, &condition.type_name).is_some_and(|definition| {
            definition
                .behavior_target_source
                .uses_active_skill_targets(inherits_action_targets)
        })
    })
    .is_some()
}

pub fn conditions_use_active_skill_target_group(conditions: &[ParsedCondition]) -> bool {
    super::query::find(conditions, &|condition| {
        find_key(condition.opcode, &condition.type_name).is_some_and(|definition| {
            definition.behavior_target_source == BehaviorTargetSource::ActiveSkillTargetGroup
        })
    })
    .is_some()
}

pub fn conditions_use_hit_targets(conditions: &[ParsedCondition]) -> bool {
    super::query::find(conditions, &|condition| {
        find_key(condition.opcode, &condition.type_name).is_some_and(|definition| {
            definition.behavior_target_source == BehaviorTargetSource::HitTargets
        })
    })
    .is_some()
}

pub fn attack_modifier_side(conditions: &[ParsedCondition]) -> Option<AttackModifierSide> {
    conditions
        .iter()
        .find_map(|condition| match &condition.kind {
            ParsedConditionKind::Any(groups) => {
                groups.iter().find_map(|group| attack_modifier_side(group))
            }
            _ => find_key(condition.opcode, &condition.type_name)
                .and_then(|definition| definition.attack_modifier_side),
        })
}

#[cfg(test)]
mod tests;
