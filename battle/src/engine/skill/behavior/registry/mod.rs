use crate::engine::event::kind::EventKind;
use crate::engine::round::modifier::RoundModifiers;
use crate::engine::skill::{
    action::SkillPhase,
    behavior::{AttackModifierContext, BehaviorOpContext, classify::BehaviorKind},
    condition::{ParsedCondition, registry::SKILL_KILL_COUNT},
    effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
    rule::{DefinitionKey, RuleReferences, SetupStage, output::RuleOp, route::ConditionTrigger},
};

pub type BehaviorPhase = SkillPhase;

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
    OwnerFrame(DefinitionKey),
    CausingFrame(DefinitionKey),
    SubscriberFrame {
        key: DefinitionKey,
        target: crate::engine::skill::condition::registry::ReactionFrameTarget,
    },
    ActiveBuffPresence {
        key: DefinitionKey,
        phase: SkillPhase,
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

    pub(crate) fn reaction_scope(
        &self,
        condition: DefinitionKey,
    ) -> Option<crate::engine::skill::condition::registry::ReactionFrameScope> {
        use crate::engine::skill::condition::registry::ReactionFrameScope;

        match self.condition_route_override {
            Some(ConditionRouteOverride::CausingFrame(key)) if key == condition => {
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

        match self.condition_route_override {
            Some(ConditionRouteOverride::OwnerFrame(key)) if key == condition => {
                Some(ReactionFrameTarget::Owner)
            }
            Some(ConditionRouteOverride::SubscriberFrame { key, target }) if key == condition => {
                Some(target)
            }
            _ => None,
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
        ..definition::<H>(opcode, type_name, kind, phase)
    }
}

const fn primary_hit_destination_definition<H: BehaviorHandler>(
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

macro_rules! behavior_definitions {
    ($([$opcode:literal $(as $name:ident)?] $type_name:literal => $handler:ty, $kind:ident, $phase:ident, $mode:ident $(, @route($route:expr))? $(, @flags[$($flag:ident),+])? $(, $supports:path)?);+ $(;)?) => {
        pub const DEFINITIONS: &[BehaviorDefinition] =
            &[$($crate::engine::skill::behavior::registry::with_flags(
                behavior_definitions!(@maybe_support $mode, $handler, $opcode, $type_name, $kind, $phase $(, @route($route))? $(, $supports)?),
                &[$($($crate::engine::skill::behavior::registry::BehaviorFlag::$flag),+)?],
            )),+];
        const RUNTIME_EMITTERS: &[for<'a> fn(
            BehaviorOpContext<'a>,
            &SkillEffectSlot,
            &SkillEffectCatalog,
            Option<DefinitionKey>,
        ) -> Option<Vec<RuleOp>>] = &[$(<$handler as BehaviorHandler>::emit_resolved_runtime_ops),+];
        $($(pub(crate) const $name: DefinitionKey = DefinitionKey::new($opcode, $type_name);)?)+
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident, @route($route:expr), $supports:path) => {
        $crate::engine::skill::behavior::registry::with_argument_parser(
            $crate::engine::skill::behavior::registry::with_condition_route(
                behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase),
                $route,
            ),
            $supports,
        )
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident, @route($route:expr)) => {
        $crate::engine::skill::behavior::registry::with_condition_route(
            behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase),
            $route,
        )
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident, $supports:path) => {
        $crate::engine::skill::behavior::registry::with_argument_parser(
            behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase),
            $supports,
        )
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase)
    };
    (@definition plain, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition immediate_death_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::immediate_death_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition ally_action_owner_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::ally_action_owner_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition settled_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::settled_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition primary_hit_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::primary_hit_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition queue_preparation, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::queue_preparation_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition owner_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::owner_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition once_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::once_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition parent, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::parent_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition parent_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::parent_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition setup_parent_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::setup_parent_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition trigger_owned_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::trigger_owned_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition causing_event_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::causing_event_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition transfer, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::transfer_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition modifier, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::modifier_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition context_modifier, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::context_modifier_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition round_modifier_only, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::round_modifier_only_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition round_modifier_with_output, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::round_modifier_with_output_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition aggregated_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::aggregated_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition aggregated_modifier, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::aggregated_modifier_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
}

pub(crate) fn emit_runtime_ops(
    definition: &BehaviorDefinition,
    context: BehaviorOpContext<'_>,
    slot: &SkillEffectSlot,
    catalog: &SkillEffectCatalog,
    condition_key: Option<DefinitionKey>,
) -> Option<Vec<RuleOp>> {
    let index = DEFINITIONS
        .iter()
        .position(|candidate| std::ptr::eq(candidate, definition))?;
    RUNTIME_EMITTERS[index](context, slot, catalog, condition_key)
}

behavior_definitions! {
    [60295] "UnnamedStrengthen" => super::sovereign_enhancement::Handler, SovereignEnhancement, SourceOpening, destination;
    [60296] "UnnamedMoveCard" => super::sovereign_boost::Handler, InitialSovereignBoost, Immediate, destination;
    [20002] "AddExPoint" => super::resource::Handler, AddExPoint, AfterDamage, aggregated_destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(726304, "BloodPoolValue"), event: EventKind::RoundEndAfterOwnerSettlement, phase: None }), @flags[DefersSelfOverflowStorage], arguments::at_least_one;
    [100004] "AddAdrenalineExPoint" => super::resource::Handler, AddAdrenalineExPoint, AfterDamage, destination, super::resource::supports_ex_point_gain;
    [100014] "EzioAddSynchronization" => super::resource::Handler, AddSynchronization, AfterDamage, destination, @route(ConditionRouteOverride::CausingFrame(SKILL_KILL_COUNT)), super::resource::supports_ex_point_gain;
    [30001] "DelExPoint" => super::resource::Handler, DelExPoint, AfterDamage, destination, super::resource::supports_ex_point_loss;
    [30007] "DelExPoint" => super::resource::Handler, DelExPoint, AfterDamage, destination;
    [30013] "DelExPointNotImmunity" => super::resource::Handler, DelExPointNotImmunity, AfterDamage, destination;
    [30002] "AbsorbExPoint" => super::resource::Handler, AbsorbExPoint, Immediate, destination, super::resource::supports_ex_point_absorption;
    [30011] "AbsorbExPoint" => super::resource::Handler, AbsorbExPoint, Immediate, destination, super::resource::supports_ex_point_absorption;
    [20011] "AverageLife" => super::resource::Handler, AverageLife, Immediate, destination, super::resource::supports_average_life;
    [50017 as CHANGE_POWER_KEY] "ChangePower" => super::resource::Handler, ChangePower, Immediate, destination, @route(ConditionRouteOverride::Triggers(&[
        ConditionTrigger { key: DefinitionKey::new(19201, "HasBuffId"), event: EventKind::SkillEffectStarted, phase: Some(SkillPhase::Immediate) },
    ])), super::resource::supports_power_change;
    [50037] "ChangePower" => super::resource::Handler, ChangePower, Immediate, destination;
    [60144] "RecoverPower" => super::resource::Handler, RecoverPower, Immediate, destination, super::resource::supports_recover_power;
    [60125] "RecoverPowerAndDelCardsUseSkill" => super::resource::Handler, RecoverPowerAndDelCardsUseSkill, Immediate, destination, super::resource::supports_recover_power_and_cast_cards;
    [60187] "AddPowerByCritCount" => super::resource::Handler, AddPowerByCritCount, Immediate, destination, super::resource::supports_power_by_critical_count;
    [60115] "TotalSkillRankToPower" => super::resource::Handler, TotalSkillRankToPower, Immediate, destination, super::resource::supports_total_skill_rank_power;
    [60152] "AddEmitterEnergy" => super::resource::Handler, AddEmitterEnergy, Immediate, destination, super::resource::supports_emitter_energy;
    [60153] "AddTeamEnergy" => super::resource::Handler, AddTeamEnergy, Immediate, setup_parent_destination, super::resource::supports_team_energy;
    [60264] "PerTypeBuffAddEnergyToTeam" => super::resource::Handler, PerTypeBuffAddEnergyToTeam, Immediate, setup_parent_destination, super::resource::supports_per_type_buff_energy;
    [60266] "PerTypeBuffAddEnergyToEmitter" => super::resource::Handler, PerTypeBuffAddEnergyToEmitter, Immediate, destination, super::resource::supports_per_type_buff_emitter_energy;
    [60154] "AddRedOrBlueCount" => super::resource::Handler, AddRedOrBlueCount, Immediate, destination, super::resource::supports_red_or_blue_count;
    [60298] "AddMeiLeiErCharge" => super::resource::Handler, AddBuffOwnedCharge, Immediate, destination, super::resource::supports_buff_owned_charge;
    [60305] "ConsumeBuffMeiLeiEr" => super::resource::Handler, ConsumeBuffIntoChargeAndRewards, Immediate, destination, super::resource::supports_consume_buff_into_charge_and_rewards;
    [60291 as ADD_DEVICE_POWER_KEY] "AddDevicePower" => super::resource::Handler, AddConduitPower, Immediate, destination, super::resource::supports_conduit_power;
    [60292] "AddDeviceExPoint" => super::resource::harmonization::Handler, AddConduitExPoint, Immediate, trigger_owned_destination, super::resource::supports_ex_point_gain;
    [60293 as SET_DEVICE_SKILL_INDEX_KEY] "SetDeviceSkillIndex" => super::resource::Handler, SetConduitSkillGroup, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(19210, "HasBuffId"), event: EventKind::SkillAction, phase: Some(SkillPhase::AfterHit) }), super::resource::supports_conduit_skill_group;
    [60294] "StopDeviceSkill" => super::resource::Handler, StopConduitSkill, Immediate, destination, arguments::none;
    [60308] "ConsumeBuffResetDevice" => super::resource::Handler, ConsumeBuffResetDevice, Immediate, ally_action_owner_destination, super::resource::supports_consume_buff_reset_device;
    [60297] "AddDeviceCounter" => super::resource::Handler, AddConduitCounter, Immediate, causing_event_destination, super::resource::supports_conduit_counter;
    [100034] "StopDeviceSkill" => super::resource::Handler, StopConduitSkill, Immediate, destination, arguments::none;
    [60231] "RaspberryAddCount" => super::resource::Handler, RaspberryAddCount, Immediate, destination, super::resource::supports_raspberry_add_count;
    [60233] "RaspberryBigSkill" => super::resource::Handler, RaspberryBigSkill, Immediate, destination, super::resource::supports_raspberry_big_skill;
    [60189] "AddEnergyToCard" => super::card::Handler, AddEnergyToCard, Immediate, destination, super::card::supports_basic_card_energy;
    [60041] "Enchant" => super::card::Handler, EnchantHand, Immediate, once_destination, super::card::supports_enchant_hand;
    [60285] "RemoveBuffToEnchant" => super::card::Handler, RemoveBuffToEnchant, Immediate, once_destination, super::card::supports_remove_buff_to_enchant;
    [50023] "ChangeToTempCards" => super::card::Handler, ChangeHandToTemporary, Immediate, once_destination, super::card::supports_mark_hand_temporary;
    [60075] "AroundChangeRank" => super::card::Handler, AroundChangeRank, Immediate, queue_preparation, super::card::supports_around_change_rank;
    [50011] "CardLevelChange" => super::card::Handler, CardLevelChange, Immediate, destination, super::card::supports_card_level_change;
    [60116] "CardDeckTopRankCorrect" => super::card::Handler, CardDeckTopRankCorrect, Immediate, destination, super::card::supports_deck_top_rank_correct;
    [50034] "ConsumePowerUpgradeSkillCard" => super::card::Handler, ConsumePowerUpgradeSkillCard, Immediate, destination, super::card::supports_power_card_upgrade;
    [60265] "ConsumePowerUpdateActorCard" => super::power_queue_rank::Handler, ConsumePowerUpdateActorCard, Immediate, parent_destination, super::power_queue_rank::supports_arguments;
    [60002] "AddUniversalCard" => super::card::Handler, AddUniversalCard, Immediate, destination;
    [60026] "MasterAddPower" => super::tuning_power::Handler, MasterAddPower, Immediate, destination;
    [100032] "MasterAddMaxPower" => super::tuning_power_cap::Handler, MasterAddMaxPower, Immediate, destination;
    [60031] "RemoveRightCard" => super::tuning_remove::Handler, RemoveRightCard, Immediate, once_destination;
    [60032] "AddSkillCard" => super::tuning_precast::Handler, AddSkillCard, Immediate, once_destination;
    [60012] "RedealCardKeepStar2" => super::card::Handler, RedealCardKeepStar2, Immediate, destination, super::card::supports_redeal;
    [60070] "AddUseSkillCard" => super::card::Handler, AddQueuedSkillCard, Immediate, destination, super::card::supports_queued_skill_card;
    [50031] "AddSpTempCard" => super::card::Handler, AddSpTempCard, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(19106, "HasBuffId"), event: EventKind::RoundStartCard, phase: None }), super::card::supports_temporary_skill_card;
    [60300] "AddSpTempCard2" => super::card::Handler, AddSpTempCard2, Immediate, destination, super::card::supports_temporary_skill_card;
    [100024] "UseCardCopy" => super::card_copy::Handler, UseCardCopy, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(1061, "None"), event: EventKind::ActionQueueSubmitted, phase: None }), super::card_copy::supports_arguments;
    [100018] "ConsumeBuffCreateTempCardOrder" => super::precast::Handler, ConsumeBuffCreatePrecast, Immediate, destination, super::precast::supports_arguments;
    [50036] "ConsumePowerDirectUseSkill" => super::use_skill::Handler, ConsumePowerDirectUseSkill, Immediate, destination, super::use_skill::supports_consume_power_direct_skill;
    [60262] "PerConsumeExPointDirectUseSkill" => super::use_skill::Handler, PerConsumeExPointDirectUseSkill, Immediate, destination, super::use_skill::supports_per_consume_ex_point_direct_use_skill;
    [60188] "ConsumePowerUseSkill" => super::use_skill::Handler, ConsumePowerUseSkill, Immediate, destination, super::use_skill::supports_consume_power_skill;
    [60121] "ConsumeBuffUseSkill" => super::use_skill::Handler, ConsumeBuffUseSkill, Immediate, once_destination, super::use_skill::supports_consume_buff_use_skill;
    [60128] "ConsumeBuffUseSkill2" => super::use_skill::Handler, ConsumeBuffUseSkill2, Immediate, once_destination, super::use_skill::supports_consume_buff_use_skill2;
    [60311] "ConsumeBuffUseSkill3" => super::use_skill::Handler, ConsumeBuffUseSkill3, Immediate, once_destination, super::use_skill::supports_consume_buff_use_skill3;
    [100007] "EzioReuse" => super::use_skill::Handler, ConsumeTargetBuffUseSkill, Immediate, destination, super::use_skill::supports_consume_target_buff_use_skill;
    [50018] "RemoveBuffUseSkill" => super::use_skill::Handler, RemoveBuffUseSkill, AfterDamage, destination, super::use_skill::supports_remove_buff_use_skill;
    [50008] "DirectUseSkill" => super::use_skill::Handler, DirectUseSkill, Immediate, destination, @route(ConditionRouteOverride::OwnerFrame(DefinitionKey::new(19307, "HasBuffId"))), @flags[AfterHitCast], arguments::at_least_one;
    [60053] "DirectUseSkill2" => super::use_skill::Handler, DirectUseSkill2, Immediate, destination, super::use_skill::supports_direct_use_skill_two;
    [60014] "DirectUseSkillPrev" => super::use_skill::Handler, DirectUseSkillPrev, Immediate, destination, arguments::none;
    [50039] "DirectUseSkillCard" => super::use_skill::Handler, DirectUseSkillCard, Immediate, plain, super::use_skill::supports_direct_skill_card;
    [50012] "DirectUseSkillNoAct" => super::use_skill::no_action::Handler, DirectUseSkillNoAct, Immediate, once_destination, super::use_skill::supports_direct_no_action_skill;
    [50038] "DirectUseSkillNoAct2" => super::use_skill::Handler, DirectUseSkillNoAct2, Immediate, destination, super::use_skill::supports_nested_skill;
    [60223] "DirectUseSkillNotExtra" => super::use_skill::Handler, DirectUseSkillNotExtra, Immediate, parent_destination, super::use_skill::supports_not_extra_skill;
    [60225] "RandomUseSkill" => super::use_skill::Handler, RandomUseSkill, Immediate, destination, super::use_skill::supports_random_skill;
    [60172] "Drive" => super::use_skill::Handler, Drive, Immediate, destination, super::use_skill::supports_drive;
    [60175] "DirectUseBigSkill" => super::use_skill::delegated_ultimate::Handler, DirectUseBigSkill, Immediate, parent_destination, arguments::none;
    [60196 as FREE_ULTIMATE_KEY] "DirectUseExSkillNoConsumeExPoint" => super::use_skill::Handler, FreeUltimate, Immediate, destination, arguments::none;
    [50010] "DirectUseGroupAndStarSkill" => super::use_skill::Handler, DirectUseGroupAndStarSkill, Immediate, destination, super::use_skill::supports_group_and_star_skill;
    [50015] "UseExtraSkill" => super::prepare_skill::Handler, UseExtraSkill, Immediate, destination;
    [60242] "CrystalReuse" => super::use_skill::Handler, CrystalReuse, Immediate, destination, super::use_skill::supports_crystal_reuse;
    [60222] "ConsumeCardAddBuff" => super::buff::Handler, ConsumeCardAddBuff, Immediate, destination, super::buff::supports_consume_card_add_buff;
    [60112] "AddTargetBuffByPoison" => super::buff::Handler, AddTargetBuffByPoison, AfterDamage, destination, super::buff::supports_add_target_buff_by_poison;
    [60142] "ConsumePowerAddBuff" => super::buff::Handler, ConsumePowerAddBuff, Immediate, destination, super::buff::supports_consume_power_add_buff;
    [60150] "ConsumePowerAddMultiBuff1" => super::buff::Handler, ConsumePowerAddMultiBuff1, Immediate, destination, super::buff::supports_consume_power_add_multi_buff;
    [1 as ADD_BUFF_KEY] "AddBuff" => super::buff::Handler, AddBuff, Immediate, aggregated_modifier, @route(ConditionRouteOverride::ActiveBuffPresence { key: DefinitionKey::new(19210, "HasBuffId"), phase: SkillPhase::AfterHit }), arguments::at_least_one;
    [2] "AddBuffPowerUse" => super::buff::Handler, AddBuffPowerUse, AfterDamage, aggregated_destination, arguments::at_least_one;
    [1210001] "AddBuff" => super::buff::Handler, AddBuff, AfterDamage, aggregated_destination;
    [1210002] "AddBuff" => super::buff::Handler, AddBuff, AfterDamage, aggregated_destination;
    [20005] "AddBuffRound" => super::buff::Handler, AddBuffRound, AfterDamage, aggregated_destination, super::buff::supports_duration_change;
    [20017] "AddBuffRound2" => super::buff::status_duration::Handler, AddBuffRound2, AfterDamage, aggregated_destination;
    [20021] "AddBuffRanId" => super::buff::Handler, AddBuffRanId, AfterDamage, destination, super::buff::supports_random_pool;
    [20022] "AddBuffRanTypeId" => super::buff::Handler, AddBuffRanTypeId, AfterDamage, destination, super::buff::supports_random_pool;
    [100006] "AddBuffByHeroId" => super::buff::Handler, AddBuffByHeroId, AfterDamage, destination, super::buff::supports_add_buff_by_hero_id;
    [60028] "ConsumePowerSkillRateUp" => super::power_skill_rate::Handler, ConsumePowerSkillRateUp, Immediate, destination, super::power_skill_rate::supports;
    [60029] "RemoveBuffToAddBuff" => super::buff::Handler, RemoveBuffToAddBuff, AfterDamage, destination, arguments::exactly_two;
    [60030] "ConvertAndUseCard" => super::convert_and_use::Handler, ConvertAndUseCard, AfterHit, destination;
    [60145] "AddBuffDuration" => super::buff::Handler, AddBuffDuration, Immediate, destination, arguments::exactly_two;
    [60094] "ReduceCastChannelCount" => super::buff::Handler, ReduceCastChannelCount, AfterDamage, destination, super::buff::supports_channel_count_reduction;
    [50014] "ConsumeBuffByTypeId" => super::buff::Handler, ConsumeBuffByTypeId, AfterDamage, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(203, "None"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) }), arguments::exactly_two;
    [50016] "ConsumeBuffByTypeId2" => super::buff::Handler, ConsumeBuffByTypeId2, AfterDamage, destination, arguments::exactly_two;
    [60260] "ConsumeBuffLayerAndOtherAddBuff" => super::buff::Handler, ConsumeBuffLayerAndOtherAddBuff, AfterDamage, destination, arguments::exactly_four;
    [30003] "Disperse1" => super::buff::Handler, Disperse1, Immediate, destination, super::buff::supports_status_dispel;
    [30008] "Disperse1" => super::buff::Handler, Disperse1, Immediate, destination;
    [30016] "Disperse3" => super::buff::Handler, OrderedStatusDispel, Immediate, destination, super::buff::supports_ordered_status_dispel;
    [30004] "Disperse2" => super::buff::Handler, Disperse2, Immediate, destination, super::buff::supports_exact_buff_dispel;
    [30009 as DIRECT_DISPEL_KEY] "Disperse2" => super::buff::Handler, Disperse2, Immediate, destination, super::buff::supports_exact_buff_dispel;
    [90002] "Disperse2" => super::buff::Handler, DisperseTypeId, Immediate, destination, super::buff::supports_type_family_dispel;
    [60060] "DisperseExclude" => super::buff::Handler, DisperseExclude, Immediate, destination, super::buff::supports_excluded_dispel;
    [60010] "DisperseForce2" => super::buff::Handler, DisperseForce2, Immediate, destination, @route(ConditionRouteOverride::ActiveCompletion(DefinitionKey::new(212, "None"))), @flags[AfterHitCastCleanup], super::buff::supports_disperse_force;
    [60252] "DisperseForce3" => super::buff::Handler, DisperseForce3, Immediate, destination, super::buff::supports_disperse_force3;
    [20003] "Purify1" => super::buff::Handler, Purify1, Immediate, destination, super::buff::supports_dispel;
    [20004] "Purify2" => super::buff::Handler, Purify2, Immediate, destination, super::buff::supports_exact_buff_dispel;
    [20020] "PurifyX" => super::buff::Handler, PurifyX, Immediate, destination, @route(ConditionRouteOverride::ActiveBuffPresence { key: DefinitionKey::new(19210, "HasBuffId"), phase: SkillPhase::AfterHit }), super::buff::supports_dispel;
    [60064] "PurifyX" => super::buff::Handler, PurifyX, Immediate, destination, super::buff::supports_dispel;
    [60085] "DistributeBuff" => super::buff::Handler, DistributeBuff, Immediate, destination, super::buff::supports_distribute;
    [60117] "SelfRandomCopyBuffs" => super::buff::Handler, SelfRandomCopyBuffs, Immediate, destination, super::buff::supports_status_copy;
    [60241] "BuffSortByHp" => super::buff::Handler, BuffSortByHp, Immediate, destination, arguments::at_least_one;
    [60248] "BuffSpread" => super::buff::Handler, BuffSpread, AfterDamage, destination, arguments::exactly_two;
    [60022] "BuffCountMulti" => super::buff::Handler, BuffCountMulti, AfterDamage, destination, super::buff::supports_count_multiplier;
    [50032] "ReplaceBuff" => super::buff::Handler, ReplaceBuff, Immediate, destination, arguments::exactly_four;
    [60176] "ReplaceBuff2" => super::buff::Handler, ReplaceBuff2, Immediate, destination, super::buff::supports_layer_reward;
    [50035] "AddBuffBasedOnEnemyBurnUseCount" => super::buff::Handler, AddBuffBasedOnEnemyBurnUseCount, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(307, "None"), event: EventKind::RoundEndAfterSideFinalExpiry, phase: None }), arguments::exactly_two;
    [60059] "AddBurnBySkillAddBurnCount" => super::buff::Handler, AddBuffBySkillBuffAdditions, Immediate, destination, super::buff::supports_burn_return;
    [60068] "AddBuffByBuffLayer" => super::buff::Handler, AddBuffByBuffLayer, Immediate, destination, arguments::exactly_three;
    [60124] "AddBuffByBuffLayerRange" => super::buff::Handler, AddBuffByBuffLayerRange, Immediate, destination, super::buff::supports_layer_range;
    [60261] "PerBuffTypeIdAddRateBuffId" => super::buff::Handler, PerBuffTypeIdAddRateBuffId, Immediate, destination, super::buff::supports_team_layer;
    [60203] "AddBuffWhenTeamLostPower" => super::team_moxie::Handler, AddBuffWhenTeamLostPower, Immediate, owner_destination;
    [60205] "AddBuffAndAddSpecialCount" => super::special_count::Handler, AddBuffAndAddSpecialCount, Immediate, transfer, super::special_count::supports_add_buff_and_count;
    [60204 as ADD_BUFF_SPECIAL_COUNT_KEY] "AddBuffSpecialCount" => super::special_count::Handler, AddBuffSpecialCount, Immediate, transfer, super::special_count::supports_add_count;
    [60202] "AddSkillRateBySpecialCount" => super::special_count::Handler, AddSkillRateBySpecialCount, Immediate, modifier, super::special_count::supports_rate;
    [60190] "BloodPoolMaxChange" => super::gauge::Handler, BloodPoolMaxChange, Immediate, parent_destination, super::gauge::supports_shared_pool_mutation;
    [60191] "BloodPoolValueChange" => super::gauge::Handler, BloodPoolValueChange, AfterDamage, parent_destination, super::gauge::supports_shared_pool_mutation;
    [60210] "ConsumeBloodAddBuff" => super::gauge::Handler, ConsumeBloodAddBuff, Immediate, destination, @route(ConditionRouteOverride::Setup { key: DefinitionKey::new(57104, "NoBuffId"), stage: SetupStage::RoundStart, priority: 3 }), super::gauge::supports_consume_blood_add_buff;
    [60211] "ConsumeBloodAddBuff2" => super::gauge::Handler, ConsumeBloodAddBuff2, Immediate, destination, @route(ConditionRouteOverride::Setup { key: DefinitionKey::new(57104, "NoBuffId"), stage: SetupStage::RoundStart, priority: 3 }), super::gauge::supports_consume_blood_add_buff;
    [50019 as ADD_MAGIC_CIRCLE_KEY] "AddMagicCircle" => super::magic_circle::Handler, AddMagicCircle, Immediate, destination;
    [50021] "RemoveMagicCircleById" => super::magic_circle::Handler, RemoveMagicCircleById, Immediate, destination;
    [60076] "MagicCircleAttr" => super::magic_circle::Handler, MagicCircleAttr, Immediate, destination;
    [60270] "UpdateWangQiMagicCircle" => super::magic_circle::Handler, UpdateWangQiMagicCircle, Immediate, destination;
    [60195] "ElectricTransform" => super::electric::Handler, ElectricTransform, Immediate, destination, super::electric::supports;
    [100000] "EzioProps" => super::synchronization::Handler, EzioProps, Immediate, owner_destination, @route(ConditionRouteOverride::Setup { key: DefinitionKey::new(0, "None"), stage: SetupStage::Unconditional, priority: 0 }), super::synchronization::supports_props;
    [100001 as EZIO_BIG_SKILL_TYPE1_KEY] "EzioBigSkillTyp1" => super::synchronization::Handler, EzioBigSkillType1, AfterHit, destination, super::synchronization::supports_big_skill_rate;
    [100002 as EZIO_BIG_SKILL_TYPE2_KEY] "EzioBigSkillTyp2" => super::synchronization::Handler, EzioBigSkillType2, AfterHit, destination, super::synchronization::supports_big_skill_rate;
    [100003 as EZIO_BIG_SKILL_END_KEY] "EzioBigSkillEnd" => super::synchronization::Handler, EzioBigSkillEnd, AfterHit, destination, super::synchronization::supports_big_skill_end;
    [100022] "EzioBigSkillCheckTimes" => super::synchronization::Handler, EzioBigSkillCheckTimes, HitPassives, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(214, "None"), event: EventKind::SkillAction, phase: Some(SkillPhase::HitPassives) }), arguments::none;
    [100012] "EzioBigSkillWeapon2" => super::ultimate_kind::Handler, UltimateExtraAction, Immediate, destination;
    [40009] "AddSummoned" => super::summon::Handler, AddSummoned, Immediate, destination, super::summon::supports_add_summoned;
    [40010] "ChangeSummonedLevel" => super::summon::Handler, ChangeSummonedLevel, Immediate, destination, super::summon::supports_change_summoned_level;
    [40011] "AddSummonedLevel" => super::summon::Handler, AddSummonedLevel, Immediate, destination, super::summon::supports_add_summoned_level;
    [40012] "RemoveSummoned" => super::summon::Handler, RemoveSummoned, Immediate, destination, super::summon::supports_remove_summoned;
    [60008] "Summon" => super::summon::Handler, Summon, Immediate, destination, super::summon::supports_combatant;
    [60056] "SummonSp2" => super::summon::Handler, SummonSp2, AfterDamage, destination, super::summon::supports_special;
    [60061] "MoveFront" => super::position::Handler, MoveFront, AfterDamage, destination;
    [60062] "MoveBack" => super::position::MoveBackHandler, MoveBack, AfterDamage, destination;
    [60015] "Kill" => super::kill::Handler, Kill, Immediate, destination, super::kill::supports;
    [60018] "Kill" => super::kill::Handler, LethalHpLoss, Immediate, destination, super::kill::supports;
    [60178] "ClearMonsterSub" => super::clear_reserves::Handler, ClearMonsterSub, Immediate, destination;
    [60019] "KillTargets" => super::kill::Handler, KillTargets, AfterDamage, destination, super::kill::supports_targets;
    [40006] "MonsterChange" => super::monster_change::Handler, MonsterChange, Immediate, destination, @flags[AllowsTrailingEmptyArgument], super::monster_change::supports;
    [40008] "MonsterChangeClearSelfCard" => super::monster_change::Handler, MonsterChangeClearSelfCard, Immediate, destination, super::monster_change::supports_clear_self_card;
    [40020] "ImmediatelyMonster" => super::general::ImmediatelyMonsterHandler, ImmediatelyMonster, Immediate, once_destination, arguments::none;
    [60074] "CatapultBuff" => super::poison::Handler, CatapultBuff, AfterDamage, destination;
    [60110] "PoisonConvertToTargetBuff" => super::poison::Handler, PoisonConvertToTargetBuff, AfterDamage, destination;
    [60284] "PoisonConvertToPowerfulPoisonBuff" => super::poison::Handler, PoisonConvertToPowerfulPoisonBuff, AfterDamage, destination, super::poison::supports_conversion;
    [60111] "ConsumePoisonSettleDeadlyPoison" => super::poison::Handler, ConsumePoisonSettleDeadlyPoison, AfterDamage, destination;
    [100005] "Assassinate" => super::general::AssassinateHandler, Assassinate, Immediate, destination, arguments::none;
    [60037] "NotifyUpgradeHero" => super::general::Handler, NotifyUpgradeHero, Immediate, destination, super::general::supports_notify_upgrade;
    [60092] "NotifyHeroContract" => super::contract::Handler, NotifyHeroContract, Immediate, destination;
    [60093] "ContractEndClearBuff" => super::contract::EndHandler, ContractEndClearBuff, Immediate, destination;
    [60198] "ClientEffect" => super::client_effect::Handler, ClientEffect, Immediate, destination, arguments::at_least_one;
    [60304] "UnnamedClientEffect" => super::strengthen::Handler, UnnamedClientEffect, Immediate, destination;
    [60249] "AddMaxRound" => super::general::AddMaxRoundHandler, AddMaxRound, Immediate, destination;
    [60016] "AddIndicator" => super::general::AddIndicatorHandler, AddIndicator, Immediate, destination;
    [60017] "DelIndicator" => super::general::DelIndicatorHandler, DelIndicator, Immediate, destination;
    [60106] "ProgressInit" => super::legacy_progress::InitializeHandler, ProgressInit, Immediate, destination;
    [60107] "ProgressChange" => super::legacy_progress::ChangeHandler, ProgressChange, Immediate, transfer, @route(ConditionRouteOverride::SubscriberFrame { key: crate::engine::skill::condition::registry::OWNER_CONDUIT_CURRENT_COST_KEY, target: crate::engine::skill::condition::registry::ReactionFrameTarget::CausingFrame });
    [100015] "ProgressInitNew" => super::fight_progress::InitializeHandler, ProgressInitNew, Immediate, destination;
    [100016] "ProgressChangeNew" => super::fight_progress::ChangeHandler, ProgressChangeNew, Immediate, destination;
    [60268] "ChangeScene" => super::scene::Handler, ChangeScene, Immediate, destination;
    [60058] "CareerRatioFix" => super::career::Handler, CareerRatioFix, Immediate, modifier;
    [50013] "ChangeCareer" => super::career::Handler, ChangeCareer, Immediate, destination;
    [100036] "SkillChangeAttackCareer" => super::career::Handler, ChangeAttackCareer, Immediate, modifier;
    [60299] "SetCareerRestraint" => super::career::Handler, SetCareerRestraint, Immediate, modifier, arguments::none;
    [40003] "AddAct" => super::action_point::Handler, AddAct, Immediate, round_modifier_only;
    [50006] "AddActHero" => super::action_point::Handler, AddActHero, Immediate, round_modifier_only;
    [40007 as ADD_ACT_AND_CARD_LIMIT_KEY] "AddActAndCardLimit" => super::card_limit::Handler, AddActAndCardLimit, AfterDamage, round_modifier_with_output;
    [60221] "IgnoreSkillConfigDamageRate" => super::general::DamageRateMarkerHandler, IgnoreSkillConfigDamageRate, Immediate, destination, arguments::none;
    [100017] "IgnoreSkillConfigDamageRate" => super::general::DamageRateMarkerHandler, IgnoreSkillConfigDamageRate, Immediate, destination, arguments::none;
    [60036] "ConsumeBuffChangeTargets" => super::skill_modifier::Handler, ConsumeBuffChangeTargets, SourceOpening, destination, super::skill_modifier::supports_consume;
    [60034] "ConsumeBuffUpSkillDamageRate" => super::skill_modifier::Handler, ConsumeBuffUpSkillDamageRate, Immediate, destination, super::skill_modifier::supports_consume;
    [60307] "FoundationCounterClear" => super::foundation_counter::Handler, FoundationCounterClear, Immediate, destination;
    [60035] "ConsumeBuffAttrFix" => super::skill_modifier::Handler, ConsumeBuffAttrFix, Immediate, destination;
    [100019] "ConsumeBuffFixMixedRate" => super::skill_modifier::Handler, ConsumeBuffFixMixedRate, Immediate, destination, super::skill_modifier::supports_mixed_rate;
    [60206] "CreateAdditionalDamageAddBuff" => super::additional_damage::Handler, CreateAdditionalDamageAddBuff, Immediate, destination;
    [60209] "NuoDiKaDamage" => super::nuo_di_ka::Handler, NuoDiKaDamage, Immediate, destination, @flags[Heals];
    [60082] "Redirect" => super::damage_target::Handler, ConfiguredDamageTarget, Immediate, destination;
    [10004 as ATTR_FIX_KEY] "AttrFix" => super::rate::Handler, AttrFix, Immediate, modifier, super::rate::supports_attr_fix;
    [10001 as SKILL_RATE_UP_KEY] "SkillRateUp" => super::rate::Handler, SkillRateUp, Immediate, modifier, arguments::at_least_one;
    [10002 as SKILL_RATE_UP1_KEY] "SkillRateUp1" => super::rate::Handler, SkillRateUp1, Immediate, modifier, super::rate::supports_status_skill_rate;
    [10003] "SkillRateUp2" => super::rate::Handler, SkillRateUp2, Immediate, modifier, super::rate::supports_status_skill_rate;
    [60067 as SKILL_RATE_UP_CARD_LEVEL_KEY] "SkillRateUpCardLevel" => super::rate::Handler, SkillRateUpCardLevel, Immediate, modifier, super::rate::supports_card_rank_skill_rate;
    [60234 as ADD_SKILL_RATE_BY_TARGET_COUNT_KEY] "AddSkillRateByTargetCount" => super::rate::Handler, AddSkillRateByTargetCount, Immediate, modifier, super::rate::supports_target_count_rate;
    [60182 as SKILL_RATE_UP_BY_SELF_BUFF_TYPE_KEY] "SkillRateUpBySelfBuffType" => super::rate::Handler, SkillRateUpBySelfBuffType, Immediate, modifier, super::rate::supports_self_buff_type_rate;
    [60174 as CONSUME_EX_POINT_ADD_ATTR_KEY] "ConsumeExPointAddAttr" => super::rate::Handler, ConsumeExPointAddAttr, Immediate, modifier, super::rate::supports_consume_ex_point_add_attr;
    [60255] "HeatScaleAddSkillRate" => super::rate::Handler, HeatScaleAddSkillRate, Immediate, modifier, super::rate::supports_heat_scale_rate;
    [100030] "TwinsUpByCounter" => super::rate::Handler, ConduitRateByConsumedPower, Immediate, modifier, super::rate::supports_conduit_rate;
    [100031] "TwinsPowerUp" => super::rate::Handler, ConduitPowerUp, Immediate, modifier, super::rate::supports_conduit_power_up;
    [60243] "CrystalAddSkillRate" => super::rate::Handler, CrystalAddSkillRate, Immediate, destination, super::rate::supports_crystal_skill_rate;
    [60244] "CrystalAddCardRank" => super::rate::Handler, CrystalAddCardRank, Immediate, destination;
    [60086] "BulletCritRateAlter" => super::rate::Handler, BulletCritRateAlter, Immediate, context_modifier, super::rate::supports_bullet_crit_rate;
    [40001 as CRIT_RATE_ALTER_KEY] "CritRateAlter" => super::rate::Handler, CritRateAlter, Immediate, modifier, super::rate::supports_crit_rate_alter;
    [100023] "CritRateAlter2" => super::rate::Handler, CritRateAlter2, Immediate, modifier, super::rate::supports_crit_rate_alter;
    [60228] "CritRateAlter2" => super::rate::Handler, CritRateAlter2, Immediate, modifier, super::rate::supports_crit_rate_alter;
    [60229] "EnhanceSkill" => super::enhance_skill::Handler, EnhanceSkill, Immediate, destination, super::enhance_skill::supports;
    [60069] "MustCrit" => super::skill_modifier::Handler, MustCrit, Immediate, modifier, arguments::none;
    [60054] "IgnoreBeatBack" => super::skill_modifier::Handler, IgnoreBeatBack, Immediate, modifier, arguments::none;
    [60271] "SetExtraType" => super::general::SetExtraTypeHandler, SetExtraType, Immediate, destination, super::general::supports_extra_type;
    [10006 as DAMAGE_KEY] "Damage" => crate::engine::damage::handler::Handler, Damage, Immediate, destination, crate::engine::damage::handler::supports_attribute_damage;
    [10008 as DAMAGE2_KEY] "Damage2" => crate::engine::damage::handler::Handler, Damage2, Immediate, plain;
    [30014 as ORIGIN_DAMAGE_KEY] "OriginDamage" => crate::engine::damage::handler::Handler, OriginDamage, Immediate, settled_destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(501201, "UseHurtSkill"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) }), crate::engine::damage::handler::supports_origin_damage;
    [30015 as ORIGIN_DAMAGE_CAN_CRIT_KEY] "OriginDamageCanCrit" => crate::engine::damage::handler::Handler, OriginDamageCanCrit, Immediate, destination, crate::engine::damage::handler::supports_origin_damage;
    [60146 as ORIGIN_DAMAGE_BY_TEAM_ATTR_KEY] "OriginDamageByTeamAttr" => crate::engine::damage::handler::Handler, OriginDamageByTeamAttr, AfterDamage, plain, crate::engine::damage::handler::supports_team_attr_damage;
    [60127 as ORIGIN_DAMAGE_BY_ATTR_AND_BUFF_GROUP_SIZE_KEY] "OriginDamageByAttrAndBuffGroupSize" => crate::engine::damage::handler::Handler, OriginDamageByAttrAndBuffGroupSize, AfterDamage, primary_hit_destination, crate::engine::damage::handler::supports_buff_group_damage;
    [60282 as BUTTERFLY_DAMAGE_KEY] "ButterflyDamage" => crate::engine::damage::handler::Handler, ButterflyDamage, AfterDamage, destination, crate::engine::damage::handler::supports_butterfly_damage;
    [20001] "Heal" => crate::engine::damage::handler::Handler, Heal, AfterDamage, destination, @flags[Heals], crate::engine::damage::handler::supports_heal;
    [90001] "Heal" => crate::engine::damage::handler::Handler, Heal, AfterDamage, destination, @flags[Heals], crate::engine::damage::handler::supports_heal;
    [20016 as HEAL_CANT_CRIT_KEY] "HealCantCrit" => crate::engine::damage::handler::Handler, HealCantCrit, AfterDamage, transfer, @flags[Heals], crate::engine::damage::handler::supports_attr_heal;
    [20018] "HealCantCrit" => crate::engine::damage::handler::fatal_heal::Handler, HealCantCrit, Immediate, destination, @flags[Heals];
    [60232 as HEAL_BY_TWO_ATTR_KEY] "HealByTwoAttr" => crate::engine::damage::handler::Handler, HealByTwoAttr, AfterDamage, destination, @flags[Heals], crate::engine::damage::handler::supports_two_attr_heal;
    [60179] "HealOrAddBuffByHp" => super::heal_or_buff::Handler, HealOrAddBuffByHp, AfterDamage, destination, @flags[Heals], super::heal_or_buff::supports;
    [60309] "FakeHpToHeal" => super::fake_hp::Handler, FakeHpToHeal, AfterDamage, once_destination, @flags[Heals];
    [20010 as BLOODLUST_KEY] "Bloodlust" => crate::engine::damage::handler::Handler, Bloodlust, AfterDamage, destination, @flags[ReplacesGenericLeech], crate::engine::damage::handler::supports_bloodlust;
    [30005] "LostLife" => crate::engine::damage::handler::loss::GuardHandler, LostLife, Immediate, destination, crate::engine::damage::handler::loss::supports;
    [30006] "LostLife" => crate::engine::damage::handler::loss::Handler, LostLife, Immediate, immediate_death_destination, crate::engine::damage::handler::loss::supports;
    [30018] "LostLife" => crate::engine::damage::handler::loss::Handler, LostLife, Immediate, destination, crate::engine::damage::handler::loss::supports;
    [60288] "LostLife" => crate::engine::damage::handler::loss::Handler, LostLife, Immediate, destination, crate::engine::damage::handler::loss::supports;
    [60310] "LostLife" => crate::engine::damage::handler::loss::OverflowHandler, ToughnessOverflowDamage, Immediate, destination, crate::engine::damage::handler::loss::supports;
    [60331] "ClearHedoneCounter" => super::hedone::ClearHandler, ClearHedoneCounter, Immediate, destination;
    [60332] "HedoneHurt" => super::hedone::Handler, HedoneHurt, AfterDamage, destination;
    [60333] "HedoneAddCard" => super::hedone_card::Handler, HedoneAddCard, Immediate, destination;
    [60334 as HEDONE_ADD_DEVICE_POWER_KEY] "HedoneAddDevicePower" => super::hedone_device_power::Handler, HedoneAddDevicePower, Immediate, destination;
    [60212 as LOST_ALL_LIFE_BY_ATTR_KEY] "LostAllLifeByAttr" => crate::engine::damage::handler::Handler, LostAllLifeByAttr, Immediate, destination, crate::engine::damage::handler::supports_lost_all_life_by_attr;
    [60216 as DAMAGE_REAL_LOST_LIFE_KEY] "DamageRealLostLife" => crate::engine::damage::handler::Handler, DamageRealLostLife, Immediate, destination, crate::engine::damage::handler::supports_damage_real_lost_life;
    [60038] "OriginDamageFromInjuryBankBuff" => super::injury_bank::Handler, OriginDamageFromInjuryBankBuff, AfterDamage, destination;
    [60052] "OriginDamageFromInjuryBankBuff" => super::injury_bank::ReceivedHealDamage, OriginDamageFromInjuryBankBuff, AfterDamage, destination, super::injury_bank::supports_damage;
    [60039] "RealDamageSelfAndAddBuffToTarget" => super::injury_bank::Handler, RealDamageSelfAndAddBuffToTarget, Immediate, destination, super::injury_bank::supports_self_loss;
    [60040] "ClearInjuryBankBuffOriginDamage" => super::injury_bank::Handler, ClearInjuryBankBuffOriginDamage, AfterDamage, destination;
    [20009] "Detonate2" => super::detonate::Handler, Detonate2, AfterDamage, destination;
    [60073] "SettleDotAndCostDotDuration" => super::periodic::ScheduledHandler, SettleDotAndCostDotDuration, AfterDamage, destination, super::periodic::supports_scheduled;
    [60083] "SettleDotAndCostDotDuration" => super::periodic::Handler, SettleDotAndCostDotDuration, AfterDamage, destination, super::periodic::supports;
    [60118] "SupplyShield" => super::shield::supply::Handler, SupplyShield, Immediate, destination;
    [60183] "SupplyShield2" => super::shield::ChildUidHandler, SupplyShield2, Immediate, destination;
    [60259] "SupplyShield2" => super::shield::ScaledHandler, SupplyShield2, Immediate, destination;
    [60263] "FocusAllEntityBuff" => super::focus_all_entity_buff::Handler, FocusAllEntityBuff, Immediate, destination, super::focus_all_entity_buff::supports_arguments;
    [60290] "SupplyTeamShareShield" => super::shield::Handler, SupplyTeamShareShield, Immediate, setup_parent_destination;
    [60133] "ShellAssign" => super::shell::Handler, ShellAssign, AfterDamage, destination, super::shell::supports_assign;
    [60134] "ShellRecycle" => super::shell::Handler, ShellRecycle, AfterDamage, destination, super::shell::supports_recycle;
    [60135] "ShellUseSkill" => super::shell::Handler, ShellUseSkill, Immediate, destination, super::shell::supports_use_skill;
    [60245] "CrystalAddCard" => super::crystal_card::Handler, CrystalAddCard, Immediate, destination, super::crystal_card::supports_arguments;
    [60065] "AttrFixByBurnLayerAndExtraBurnHurt" => super::attr_fix_by_burn_layer::Handler, AttrFixByBurnLayerAndExtraBurnHurt, Immediate, modifier;
    [60033] "AttrFixByLoseHp" => super::attr_fix_by_lost_hp::Handler, AttrFixByLoseHp, Immediate, modifier;
    [10010] "AttrFixExPoint" => super::attr_fix_by_moxie::Handler, AttrFixExPoint, Immediate, modifier;
    [60246] "HeatScaleUseSkillAddCount" => crate::engine::mechanic::heat_scale::Handler, HeatScaleUseSkillAddCount, Immediate, destination, arguments::at_least_one;
    [60247] "AddCardRankNext" => super::queue_rank_next::Handler, AddCardRankNext, Immediate, queue_preparation, super::queue_rank_next::supports;
    [60281] "AddCardRankByEffectTag" => super::queue_rank_by_tag::Handler, AddCardRankByEffectTag, Immediate, parent_destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(1061, "None"), event: EventKind::ActionQueueSubmitted, phase: None }), super::queue_rank_by_tag::supports_arguments;
    [60283] "BufferflyRecordSkill" => super::card::Handler, BufferflyRecordSkill, Immediate, destination, arguments::none;
    [60287] "ToughnessRecover" => super::toughness::Handler, ToughnessRecover, Immediate, destination;
    [60254] "AddHeatScaleFromBuff" => crate::engine::mechanic::heat_scale::Handler, AddHeatScaleFromBuff, Immediate, destination, arguments::none;
}

/// Exact behavior support and dispatch boundary.
/// Missing definitions remain unsupported; callers must not infer a family or invoke a handler directly.
pub fn find(behavior: &ParsedBehavior) -> Option<&'static BehaviorDefinition> {
    find_key(behavior.spec.key.opcode, &behavior.spec.key.type_name)
        .filter(|definition| definition.kind == behavior.spec.kind)
}

pub fn find_key(opcode: i32, type_name: &str) -> Option<&'static BehaviorDefinition> {
    definitions().find(|definition| definition.key.matches(opcode, type_name))
}

pub fn definitions() -> impl Iterator<Item = &'static BehaviorDefinition> {
    DEFINITIONS.iter()
}

#[cfg(test)]
mod tests;
