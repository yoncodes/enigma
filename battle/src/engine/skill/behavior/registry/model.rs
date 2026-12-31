use crate::engine::event::kind::EventKind;
use crate::engine::round::modifier::RoundModifiers;
use crate::engine::skill::{
    action::SkillPhase,
    behavior::{AttackModifierContext, BehaviorOpContext, classify::BehaviorKind},
    condition::ParsedCondition,
    effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
    rule::{DefinitionKey, RuleReferences, SetupStage, output::RuleOp, route::ConditionTrigger},
};

pub type BehaviorPhase = SkillPhase;

pub(crate) type RuntimeOpEmitter = for<'a> fn(
    BehaviorOpContext<'a>,
    &SkillEffectSlot,
    &SkillEffectCatalog,
    Option<DefinitionKey>,
) -> Option<Vec<RuleOp>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FireCountMode {
    Repeat,
    Transfer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetEmissionMode {
    Each,
    EachSettled,
    Once,
    // Configures the casting owner itself, whatever the configured target resolves to.
    Owner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputOwner {
    Skill,
    ActionSkillReaction,
    NestedLifecycleMechanic,
    InitialSovereignBoost,
    Parent,
    CausingEvent,
    TriggerParent,
    SetupParent,
    SetupOrFinalSettlementParent,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DeathSettlement {
    #[default]
    ActionBoundary,
    Immediate,
}

impl OutputOwner {
    pub fn resolve(self, event: Option<EventKind>, setup_triggered: bool) -> Self {
        match self {
            Self::CausingEvent if event.is_some() => Self::Parent,
            Self::CausingEvent => Self::Skill,
            Self::TriggerParent if event.is_some() || setup_triggered => Self::Parent,
            Self::TriggerParent => Self::Skill,
            Self::SetupParent if setup_triggered => Self::Parent,
            Self::SetupParent => Self::Skill,
            Self::SetupOrFinalSettlementParent
                if setup_triggered
                    || matches!(
                        event,
                        Some(
                            EventKind::RoundEndFinalSettlement
                                | EventKind::RoundEndAfterSideFinalExpiry
                        )
                    ) =>
            {
                Self::Parent
            }
            Self::SetupOrFinalSettlementParent => Self::Skill,
            owner => owner,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardPlayRole {
    Action,
    QueuePreparation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionRouteOverride {
    ActiveCompletion(DefinitionKey),
    ActiveCompletionAndTriggers {
        completion: DefinitionKey,
        triggers: &'static [ConditionTrigger],
        passive_triggers: &'static [ConditionTrigger],
    },
    OwnerFrame(DefinitionKey),
    CausingFrame(&'static [DefinitionKey]),
    SubscriberFrame {
        key: DefinitionKey,
        target: crate::engine::skill::condition::registry::ReactionFrameTarget,
    },
    Trigger {
        key: DefinitionKey,
        event: EventKind,
        phase: Option<SkillPhase>,
    },
    Triggers(&'static [ConditionTrigger]),
    Setup {
        key: DefinitionKey,
        stage: SetupStage,
        priority: i32,
    },
}

pub type QueuePreparationCollector = fn(i32, &ParsedBehavior) -> Option<Vec<RuleOp>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BehaviorConfigError {
    MalformedCondition,
    MissingBuff,
    Unsupported,
}

pub struct BehaviorFireCountContext<'a> {
    pub managers: &'a crate::engine::manager::BattleManagers,
    pub source_team: i32,
}

pub struct BehaviorDefinition {
    pub key: DefinitionKey,
    pub kind: BehaviorKind,
    pub phase: BehaviorPhase,
    pub emit_ops: for<'a> fn(BehaviorOpContext<'a>, &ParsedBehavior) -> Option<Vec<RuleOp>>,
    pub(crate) emit_runtime_ops: RuntimeOpEmitter,
    pub collect_attack_modifier:
        Option<for<'a> fn(AttackModifierContext<'a>, &ParsedBehavior) -> bool>,
    pub attack_modifier_only: bool,
    pub attack_context: Option<fn(&[ParsedCondition]) -> bool>,
    pub supports_attack_modifier:
        Option<fn(&crate::engine::manager::BattleManagers, i32, &ParsedBehavior) -> bool>,
    pub collect_attack_modifier_from_committed_state:
        Option<fn(&crate::engine::manager::BattleManagers, i64, &ParsedBehavior) -> bool>,
    pub collect_round_modifier: Option<fn(&ParsedBehavior) -> Option<RoundModifiers>>,
    pub round_modifier_only: bool,
    pub collect_queue_preparation: Option<QueuePreparationCollector>,
    pub destination: bool,
    pub fire_count_mode: FireCountMode,
    pub resolve_fire_count: for<'a> fn(BehaviorFireCountContext<'a>, &ParsedBehavior, i32) -> i32,
    pub target_emission_mode: TargetEmissionMode,
    pub binds_primary_hits: bool,
    pub output_owner: OutputOwner,
    pub output_owner_for: fn(&ParsedBehavior, &RuleOp, usize) -> Option<OutputOwner>,
    pub reaction_frame_scope: Option<crate::engine::skill::condition::registry::ReactionFrameScope>,
    pub death_settlement: DeathSettlement,
    pub references: fn(&ParsedBehavior) -> RuleReferences,
    pub heals: bool,
    pub replaces_generic_leech: bool,
    pub defers_self_overflow_storage: bool,
    pub after_hit_consequence: Option<crate::engine::skill::condition::registry::ConsequencePolicy>,
    pub card_play_role: CardPlayRole,
    pub condition_route_override: Option<ConditionRouteOverride>,
    pub required_event: Option<EventKind>,
    pub setup_only: bool,
    pub completed_action_actor_only: bool,
    pub supports: Option<fn(&ParsedBehavior) -> bool>,
    allows_trailing_empty_argument: bool,
    pub unsupported_args: fn(&ParsedBehavior) -> bool,
    pub validate_config: fn(&config::GameDB, &ParsedBehavior) -> Result<(), BehaviorConfigError>,
    pub validate_slot: fn(&SkillEffectSlot, &str) -> Result<(), BehaviorConfigError>,
    pub supports_slot: fn(&crate::engine::skill::effect::SkillEffectSlot) -> bool,
}

impl BehaviorDefinition {
    pub(crate) fn supports_argument_cells(&self, behavior: &ParsedBehavior) -> bool {
        let mut cells = behavior.raw_args.as_slice();
        if self.allows_trailing_empty_argument
            && let [prefix @ .., last] = cells
            && last.trim().is_empty()
        {
            cells = prefix;
        }
        cells.iter().all(|cell| !cell.trim().is_empty())
    }

    pub(crate) fn active_completion_key(&self) -> Option<DefinitionKey> {
        match self.condition_route_override? {
            ConditionRouteOverride::ActiveCompletion(key)
            | ConditionRouteOverride::ActiveCompletionAndTriggers {
                completion: key, ..
            } => Some(key),
            ConditionRouteOverride::OwnerFrame(_)
            | ConditionRouteOverride::CausingFrame(_)
            | ConditionRouteOverride::SubscriberFrame { .. }
            | ConditionRouteOverride::Trigger { .. }
            | ConditionRouteOverride::Triggers(_)
            | ConditionRouteOverride::Setup { .. } => None,
        }
    }

    pub(crate) fn reaction_scope(
        &self,
        condition: DefinitionKey,
    ) -> Option<crate::engine::skill::condition::registry::ReactionFrameScope> {
        use crate::engine::skill::condition::registry::ReactionFrameScope;

        match self.condition_route_override {
            Some(ConditionRouteOverride::CausingFrame(keys)) if keys.contains(&condition) => {
                Some(ReactionFrameScope::Causing)
            }
            Some(ConditionRouteOverride::SubscriberFrame { key, .. }) if key == condition => {
                Some(ReactionFrameScope::Subscriber)
            }
            _ => self.reaction_frame_scope,
        }
    }

    pub(crate) fn reaction_target(
        &self,
        condition: DefinitionKey,
    ) -> Option<crate::engine::skill::condition::registry::ReactionFrameTarget> {
        use crate::engine::skill::condition::registry::ReactionFrameTarget;

        match self.condition_route_override? {
            ConditionRouteOverride::OwnerFrame(key) if key == condition => {
                Some(ReactionFrameTarget::Owner)
            }
            ConditionRouteOverride::SubscriberFrame { key, target } if key == condition => {
                Some(target)
            }
            ConditionRouteOverride::ActiveCompletion(_)
            | ConditionRouteOverride::ActiveCompletionAndTriggers { .. }
            | ConditionRouteOverride::OwnerFrame(_)
            | ConditionRouteOverride::CausingFrame(_)
            | ConditionRouteOverride::SubscriberFrame { .. }
            | ConditionRouteOverride::Trigger { .. }
            | ConditionRouteOverride::Triggers(_)
            | ConditionRouteOverride::Setup { .. } => None,
        }
    }
}

pub trait BehaviorHandler {
    const VALIDATES_ARGUMENTS: bool = false;
    const COMPLETED_ACTION_ACTOR_ONLY: bool = false;
    const SETUP_ONLY: bool = false;

    fn supports(_: &ParsedBehavior) -> bool {
        false
    }

    fn unsupported_args(_: &ParsedBehavior) -> bool {
        false
    }

    fn validate_config(_: &config::GameDB, _: &ParsedBehavior) -> Result<(), BehaviorConfigError> {
        Ok(())
    }

    fn validate_slot(_: &SkillEffectSlot, _: &str) -> Result<(), BehaviorConfigError> {
        Ok(())
    }

    fn supports_slot(_: &crate::engine::skill::effect::SkillEffectSlot) -> bool {
        true
    }

    fn references(_: &ParsedBehavior) -> RuleReferences {
        RuleReferences::default()
    }

    fn emit_ops(_: BehaviorOpContext<'_>, _: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        None
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        _: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        Self::emit_ops(context, &slot.behavior)
    }

    fn emit_resolved_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
        _condition_key: Option<DefinitionKey>,
    ) -> Option<Vec<RuleOp>> {
        Self::emit_runtime_ops(context, slot, catalog)
    }

    fn collect_attack_modifier(
        context: AttackModifierContext<'_>,
        behavior: &ParsedBehavior,
    ) -> bool {
        Self::emit_ops(context.operation, behavior).is_some()
    }

    fn supports_attack_modifier(
        _: &crate::engine::manager::BattleManagers,
        _: i32,
        _: &ParsedBehavior,
    ) -> bool {
        true
    }

    fn matches_attack_context(_: &[ParsedCondition]) -> bool {
        false
    }

    fn has_committed_attack_modifier(
        _: &crate::engine::manager::BattleManagers,
        _: i64,
        _: &ParsedBehavior,
    ) -> bool {
        false
    }

    fn collect_round_modifier(_: &ParsedBehavior) -> Option<RoundModifiers> {
        None
    }

    fn collect_queue_preparation(_: i32, _: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        None
    }

    fn output_owner(_: &ParsedBehavior, _: &RuleOp, _: usize) -> Option<OutputOwner> {
        None
    }

    fn resolve_fire_count(
        _: BehaviorFireCountContext<'_>,
        _: &ParsedBehavior,
        fallback: i32,
    ) -> i32 {
        fallback
    }
}

pub const fn definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        key: DefinitionKey::new(opcode, type_name),
        kind,
        phase,
        emit_ops: H::emit_ops,
        emit_runtime_ops: H::emit_resolved_runtime_ops,
        collect_attack_modifier: None,
        attack_modifier_only: false,
        attack_context: None,
        supports_attack_modifier: None,
        collect_attack_modifier_from_committed_state: None,
        collect_round_modifier: None,
        round_modifier_only: false,
        collect_queue_preparation: None,
        destination: false,
        fire_count_mode: FireCountMode::Repeat,
        resolve_fire_count: H::resolve_fire_count,
        target_emission_mode: TargetEmissionMode::Each,
        binds_primary_hits: false,
        output_owner: OutputOwner::Skill,
        output_owner_for: H::output_owner,
        reaction_frame_scope: None,
        death_settlement: DeathSettlement::ActionBoundary,
        references: H::references,
        heals: false,
        replaces_generic_leech: false,
        defers_self_overflow_storage: false,
        after_hit_consequence: None,
        card_play_role: CardPlayRole::Action,
        condition_route_override: None,
        required_event: None,
        setup_only: H::SETUP_ONLY,
        completed_action_actor_only: H::COMPLETED_ACTION_ACTOR_ONLY,
        supports: if H::VALIDATES_ARGUMENTS {
            Some(H::supports)
        } else {
            None
        },
        allows_trailing_empty_argument: false,
        unsupported_args: H::unsupported_args,
        validate_config: H::validate_config,
        validate_slot: H::validate_slot,
        supports_slot: H::supports_slot,
    }
}

pub const fn with_condition_route(
    mut definition: BehaviorDefinition,
    route: ConditionRouteOverride,
) -> BehaviorDefinition {
    definition.condition_route_override = Some(route);
    definition
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BehaviorFlag {
    Heals,
    AfterHitCast,
    AfterHitCastCleanup,
    ReplacesGenericLeech,
    DefersSelfOverflowStorage,
    AllowsTrailingEmptyArgument,
}

pub const fn with_flags(
    mut definition: BehaviorDefinition,
    flags: &[BehaviorFlag],
) -> BehaviorDefinition {
    let mut index = 0;
    while index < flags.len() {
        match flags[index] {
            BehaviorFlag::Heals => definition.heals = true,
            BehaviorFlag::ReplacesGenericLeech => definition.replaces_generic_leech = true,
            BehaviorFlag::DefersSelfOverflowStorage => {
                definition.defers_self_overflow_storage = true
            }
            BehaviorFlag::AfterHitCast => {
                definition.after_hit_consequence =
                    Some(crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCast)
            }
            BehaviorFlag::AfterHitCastCleanup => definition.after_hit_consequence = Some(
                crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCastCleanup,
            ),
            BehaviorFlag::AllowsTrailingEmptyArgument => {
                definition.allows_trailing_empty_argument = true
            }
        }
        index += 1;
    }
    definition
}

pub const fn with_argument_parser(
    mut definition: BehaviorDefinition,
    supports: fn(&ParsedBehavior) -> bool,
) -> BehaviorDefinition {
    definition.supports = Some(supports);
    definition
}

pub mod arguments {
    use crate::engine::skill::effect::ParsedBehavior;

    pub fn none(behavior: &ParsedBehavior) -> bool {
        behavior.args.is_empty() && behavior.raw_args.is_empty()
    }

    pub fn at_least_one(behavior: &ParsedBehavior) -> bool {
        !behavior.args.is_empty()
    }

    pub fn exactly_two(behavior: &ParsedBehavior) -> bool {
        behavior.args.len() == 2
    }

    pub fn exactly_three(behavior: &ParsedBehavior) -> bool {
        behavior.args.len() == 3
    }

    pub fn exactly_four(behavior: &ParsedBehavior) -> bool {
        behavior.args.len() == 4
    }
}

pub const fn queue_preparation_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        card_play_role: CardPlayRole::QueuePreparation,
        collect_queue_preparation: Some(H::collect_queue_preparation),
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn once_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        target_emission_mode: TargetEmissionMode::Once,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn owner_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        target_emission_mode: TargetEmissionMode::Owner,
        ..destination_definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn once_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        ..once_definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn parent_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        output_owner: OutputOwner::Parent,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn parent_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        ..parent_definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn setup_parent_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        output_owner: OutputOwner::SetupParent,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn trigger_owned_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        output_owner: OutputOwner::SetupOrFinalSettlementParent,
        reaction_frame_scope: Some(
            crate::engine::skill::condition::registry::ReactionFrameScope::Causing,
        ),
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn causing_event_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        output_owner: OutputOwner::CausingEvent,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn transfer_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        fire_count_mode: FireCountMode::Transfer,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn immediate_death_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        death_settlement: DeathSettlement::Immediate,
        ..destination_definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn ally_action_owner_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        required_event: Some(EventKind::AllyAction),
        ..owner_destination_definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn settled_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        target_emission_mode: TargetEmissionMode::EachSettled,
        death_settlement: DeathSettlement::Immediate,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub(crate) const fn primary_hit_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        binds_primary_hits: true,
        ..destination_definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn modifier_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        collect_attack_modifier: Some(H::collect_attack_modifier),
        attack_modifier_only: true,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn context_modifier_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        attack_context: Some(H::matches_attack_context),
        ..modifier_definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn round_modifier_only_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        collect_round_modifier: Some(H::collect_round_modifier),
        round_modifier_only: true,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn round_modifier_with_output_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        collect_round_modifier: Some(H::collect_round_modifier),
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn aggregated_destination_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        fire_count_mode: FireCountMode::Transfer,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

pub const fn aggregated_modifier_definition<H: BehaviorHandler>(
    opcode: i32,
    type_name: &'static str,
    kind: BehaviorKind,
    phase: BehaviorPhase,
) -> BehaviorDefinition {
    BehaviorDefinition {
        destination: true,
        collect_attack_modifier: Some(H::collect_attack_modifier),
        supports_attack_modifier: Some(H::supports_attack_modifier),
        collect_attack_modifier_from_committed_state: Some(H::has_committed_attack_modifier),
        fire_count_mode: FireCountMode::Transfer,
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}
