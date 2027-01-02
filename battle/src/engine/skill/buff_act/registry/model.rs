use crate::engine::{
    entity::attr::AttrId,
    event::{
        kind::EventKind,
        payload::{BattleEvent, HitEvent},
        subscription::{PublicationPhase, ReactionTiming},
    },
    manager::{BattleManagers, buff::ActiveBuffFeature},
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act,
        effect::SkillEffectCatalog,
        rule::{DefinitionKey, RuleReferences, SetupStage, output::RuleOp},
        subscriber::{BuffActSetupSubscriber, BuffActSubscriber},
        target::TargetPool,
    },
};

use super::{BuffActKind, ParsedBuffAct};

pub struct RuntimeContext<'a> {
    pub managers: &'a BattleManagers,
    pub pool: &'a TargetPool,
    pub catalog: &'a SkillEffectCatalog,
    pub determinism: &'a mut RoundDeterminism,
    pub subscriber: &'a BuffActSubscriber,
    pub event: Option<&'a BattleEvent>,
    pub paid_assist_grants: &'a [i64],
}

pub type RuntimeHandler = for<'a> fn(&mut RuntimeContext<'a>) -> Option<Vec<RuleOp>>;
pub type ScopedRuntimeHandler =
    for<'a> fn(&mut RuntimeContext<'a>) -> Option<Vec<buff_act::BuffActRuleOp>>;
pub type FallibleScopedRuntimeHandler =
    for<'a> fn(
        &mut RuntimeContext<'a>,
    ) -> Result<Vec<buff_act::BuffActRuleOp>, buff_act::BuffActRuleError>;
pub type TransactionHandler = fn(&BattleManagers, &BattleEvent) -> Vec<(ActiveBuffFeature, RuleOp)>;
type ShieldHitHandler = fn(
    &BattleManagers,
    &ActiveBuffFeature,
    &crate::engine::manager::hp::HpChanges,
    DefinitionKey,
) -> Option<buff_act::shield_counter::Credit>;
#[derive(Debug, Clone, Copy)]
pub(crate) struct ShieldHitRoute {
    pub(crate) effect_time: i32,
    pub(crate) handler: ShieldHitHandler,
    pub(crate) admits_cast: fn(&BattleManagers, i64) -> bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ReservePromotionRoute {
    pub(crate) event: buff_act::effect_time::BuffActEvent,
    pub(crate) plan: fn(
        &crate::engine::fight::reserve::Promotion,
    ) -> crate::engine::fight::reserve::CycleCommand,
}

pub struct SetupContext<'a> {
    pub pool: &'a crate::engine::skill::target::TargetPool,
    pub managers: &'a BattleManagers,
    pub catalog: &'a SkillEffectCatalog,
    pub subscriber: &'a BuffActSetupSubscriber,
    pub defender_start_round: Option<i32>,
}

pub type SetupHandler = for<'a> fn(&SetupContext<'a>) -> Option<Vec<RuleOp>>;

pub type SupportsHandler = fn(&[i32]) -> bool;

pub type DefeatingHitCharge = fn(&BattleManagers, &ActiveBuffFeature) -> Option<RuleOp>;
pub type HealingTakenReader = fn(&ActiveBuffFeature, i32) -> Option<i32>;

#[derive(Debug, Clone, Copy)]
pub enum HealingTaken {
    Sum(HealingTakenReader),
    Lowest(HealingTakenReader),
    MultiplierSum(HealingTakenReader),
}

pub type CarrierSupport = fn(&config::GameDB, &config::skill_buff::SkillBuff) -> bool;
pub type RawSupportsHandler = fn(Option<&config::GameDB>, &str) -> bool;
pub type FeatureParser = fn(&[String]) -> Option<Vec<i32>>;
pub type FeatureReferences = fn(Option<&config::GameDB>, &ParsedBuffAct) -> RuleReferences;
pub type AttackReplacementHandler = fn(
    &ActiveBuffFeature,
    &crate::engine::manager::hp::HpManager,
) -> Option<buff_act::AttackReplacement>;
pub type HpLossStateHandler =
    fn(&BattleManagers, &ActiveBuffFeature, i32) -> Option<Vec<buff_act::HpLossStateUpdate>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatReadTiming {
    None,
    OnGrant,
    OnTrigger,
    ByArguments,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeMarkerPosition {
    BeforeChanges,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeMarkerTarget {
    Owner,
    Source,
    EventSource,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RuntimeFrameScope {
    CausingFrame,
    #[default]
    SubscriberFrame,
    SubscriberFramePublishAfter,
    IndependentEvent,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RuntimeFrameSource {
    #[default]
    Counterparty,
    Owner,
    Applier,
    EventTarget,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SetupFrameScope {
    #[default]
    SubscriberFrame,
    SideSubscriberFrame,
    RootSubscriberFrame,
    MechanicFrame,
    RootMechanicFrame,
    IndependentStep,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RuntimeTeamScope {
    #[default]
    Same,
    Opposing,
    Any,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RuntimeActorScope {
    #[default]
    Owner,
    Team,
    OpposingTeam,
    // Actions taken by the owner and actions that target the owner.
    OwnerOrTarget,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RuntimeEventMultiplicity {
    #[default]
    EveryEvent,
    OncePerActionTarget,
    OncePerBatchTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeMarker {
    pub position: RuntimeMarkerPosition,
    pub target: RuntimeMarkerTarget,
    pub effect_type: Option<i32>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OpeningRoundStart {
    #[default]
    Standard,
    BeforeSettlementAt(i32),
    BeforeSkills,
    LaterRoundsOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningRoundStartLane {
    BeforeSkills,
    HealthSettlement,
    BeforeSettlement,
}

impl OpeningRoundStart {
    pub(crate) fn lane_for(self, effect_time: Option<i32>) -> Option<OpeningRoundStartLane> {
        match self {
            Self::Standard => Some(OpeningRoundStartLane::BeforeSettlement),
            Self::BeforeSettlementAt(authored) if effect_time == Some(authored) => {
                Some(OpeningRoundStartLane::HealthSettlement)
            }
            Self::BeforeSettlementAt(_) => Some(OpeningRoundStartLane::BeforeSettlement),
            Self::BeforeSkills => Some(OpeningRoundStartLane::BeforeSkills),
            Self::LaterRoundsOnly => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RecurringRoundStart {
    #[default]
    BeforeSettlement,
    OutsideRoundStartFrame,
    AfterReactionDuration,
    ChannelResolution,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RoundStartSchedule {
    pub opening: OpeningRoundStart,
    pub recurring: RecurringRoundStart,
}

type RuntimeTiming = fn(crate::catalog::BattleCatalog, i32, &[i32]) -> Option<ReactionTiming>;

#[derive(Debug, Clone, Copy)]
pub(super) struct DefeatingHitReceipt {
    pub(super) subscription: EventKind,
    pub(super) accepts: fn(&HitEvent) -> bool,
}

#[derive(Debug, Clone, Copy)]
pub enum RuntimeHandlerSpec {
    None,
    Simple(RuntimeHandler),
    Scoped(ScopedRuntimeHandler),
    FallibleScoped(FallibleScopedRuntimeHandler),
}

impl RuntimeHandlerSpec {
    pub const fn is_some(self) -> bool {
        !matches!(self, Self::None)
    }

    pub const fn is_none(self) -> bool {
        matches!(self, Self::None)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RuntimeSubscriptionSpec {
    pub effect_time_subscription: bool,
    pub event_override: Option<EventKind>,
    pub phase_override: Option<crate::engine::skill::action::SkillPhase>,
    pub events: &'static [EventKind],
    pub team_scope: RuntimeTeamScope,
    pub actor_scope: RuntimeActorScope,
    pub event_multiplicity: RuntimeEventMultiplicity,
}

#[derive(Debug, Clone, Copy)]
pub struct RuntimeScheduleSpec {
    pub publication: PublicationPhase,
    pub publications: &'static [(EventKind, PublicationPhase)],
    pub reaction_timing: ReactionTiming,
    pub round_start: RoundStartSchedule,
    pub(super) timings: &'static [(EventKind, ReactionTiming)],
    pub(super) timing_override: Option<RuntimeTiming>,
}

impl RuntimeScheduleSpec {
    pub(crate) fn timing_for(
        self,
        catalog: crate::catalog::BattleCatalog,
        buff_id: i32,
        args: &[i32],
        event: EventKind,
    ) -> ReactionTiming {
        self.timings
            .iter()
            .find_map(|(kind, timing)| (*kind == event).then_some(*timing))
            .or_else(|| {
                self.timing_override
                    .and_then(|timing| timing(catalog, buff_id, args))
            })
            .unwrap_or(self.reaction_timing)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RuntimeFrameSpec {
    pub frame_scope: RuntimeFrameScope,
    pub frame_source: RuntimeFrameSource,
    pub marker: Option<RuntimeMarker>,
    pub reserves_trigger_child_uid: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct RuntimeExecutionSpec {
    pub handler: RuntimeHandlerSpec,
    pub after_settlement_handler: Option<ScopedRuntimeHandler>,
    pub(super) defeating_hit_receipt: Option<DefeatingHitReceipt>,
    pub owns_duration: Option<fn(i32) -> bool>,
    pub(crate) non_attack_duration: Option<(i32, crate::engine::skill::action::SkillPhase)>,
}

#[derive(Debug, Clone, Copy)]
pub struct BuffActRuntimeDefinition {
    pub subscription: RuntimeSubscriptionSpec,
    pub schedule: RuntimeScheduleSpec,
    pub frame: RuntimeFrameSpec,
    pub execution: RuntimeExecutionSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetupFrameRoute {
    pub stage: SetupStage,
    pub priority: i32,
    pub scope: SetupFrameScope,
    pub order: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct BuffActSetupDefinition {
    pub routes: &'static [(SetupStage, i32)],
    pub frame_routes: &'static [SetupFrameRoute],
    pub handler: Option<SetupHandler>,
}

#[derive(Debug, Clone, Copy)]
pub struct BuffActTransactionDefinition {
    pub events: &'static [EventKind],
    pub wire_marker_events: &'static [EventKind],
    pub handler: Option<TransactionHandler>,
    pub replacement_publication: Option<PublicationPhase>,
    pub expiry_publications: &'static [(i32, AttrId, PublicationPhase)],
}

#[derive(Debug, Clone, Copy)]
pub struct StateLifecycleSpec {
    pub initial: Option<BuffActInitialStateRule>,
    pub initial_common_params: Option<&'static str>,
    pub grant_params: Option<GrantParams>,
    pub reapply_uid_reservations: i32,
    pub timed_apply_uid_reservations: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct StateRestrictionSpec {
    pub card_block: Option<CardBlock>,
    pub blocks_passive_rules: bool,
    pub blocks_ex_skill_gain: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct StateHookSpec {
    pub attack_replacement: Option<AttackReplacementHandler>,
    pub hp_loss: Option<HpLossStateHandler>,
    pub(crate) shield_hit: Option<ShieldHitRoute>,
    pub(crate) riposte_damage: Option<(i32, i32)>,
    pub(crate) reserve_promotion: Option<ReservePromotionRoute>,
    pub(crate) defeating_hit_charge: Option<DefeatingHitCharge>,
    pub(crate) healing_taken: Option<HealingTaken>,
}

#[derive(Debug, Clone, Copy)]
pub struct BuffActStateDefinition {
    pub read_timing: StatReadTiming,
    pub consumer: bool,
    pub lifecycle: StateLifecycleSpec,
    pub restrictions: StateRestrictionSpec,
    pub hooks: StateHookSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantParams {
    InjuryBankCapacity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardBlock {
    SpecifiedEffects,
    Every,
    Ultimate,
    Forbid,
    Disarm,
}

impl CardBlock {
    pub fn blocks(self, effect_tag: i32, is_big_skill: bool) -> bool {
        match self {
            Self::SpecifiedEffects => {
                crate::engine::skill::buff_act::forbid_spec_effect::blocks(effect_tag, is_big_skill)
            }
            Self::Every => true,
            Self::Ultimate => is_big_skill,
            Self::Forbid => {
                crate::engine::skill::buff_act::forbid::blocks(effect_tag, is_big_skill)
            }
            Self::Disarm => {
                crate::engine::skill::buff_act::disarm::blocks(effect_tag, is_big_skill)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffActInitialStateRule {
    RippleCapacity,
    CrystalSelection,
    ConduitCardSelection,
    BattleSelection,
    ButterflyAllowedSkillKinds,
    ZeroInteger,
    HeatScale,
    CurrentHpPermille,
    SourceAttackThreshold,
    SourceAttackAttribute,
    SourceAttack,
    FoundationCounter,
    FirstArgument,
    SecondArgument,
    StringCounter,
    GrantValue,
    LostHpToFakeHp,
    HedoneEnergy,
}

#[derive(Debug, Clone, Copy)]
pub struct BuffActDefinition {
    pub key: DefinitionKey,
    pub kind: BuffActKind,
    pub runtime: BuffActRuntimeDefinition,
    pub setup: BuffActSetupDefinition,
    pub transaction: BuffActTransactionDefinition,
    pub state: BuffActStateDefinition,
    pub supports: Option<SupportsHandler>,
    pub carrier_support: Option<CarrierSupport>,
    pub raw_supports: Option<RawSupportsHandler>,
    pub parser: Option<FeatureParser>,
    pub references: FeatureReferences,
    pub(crate) effect_route: Option<(i32, i32)>,
    pub description_required: bool,
    pub completion_gap: Option<&'static str>,
    pub wire: Option<buff_act::wire::BuffActWireDefinition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffActDestination {
    Runtime,
    Transaction,
    Setup,
    AttackReplacement,
    HpLossState,
    StateConsumer,
    LinkedSkill,
}

impl BuffActDefinition {
    pub fn supports_carrier(
        &self,
        game: &config::GameDB,
        buff: &config::skill_buff::SkillBuff,
    ) -> bool {
        self.carrier_support
            .is_none_or(|supports| supports(game, buff))
    }

    pub(crate) fn accepts_route(&self, effect_time: i32, effect_condition: i32) -> bool {
        self.effect_route
            .is_none_or(|route| route == (effect_time, effect_condition))
            && self
                .state
                .hooks
                .shield_hit
                .is_none_or(|route| route.effect_time == effect_time)
            && self
                .state
                .hooks
                .riposte_damage
                .is_none_or(|route| route == (effect_time, effect_condition))
            && self
                .state
                .hooks
                .reserve_promotion
                .is_none_or(|route| buff_act::effect_time::classify(effect_time) == route.event)
    }

    pub fn validate_arguments(
        &self,
        game: Option<&config::GameDB>,
        args: &[i32],
        raw: Option<&str>,
    ) -> bool {
        if let Some(supports) = self.raw_supports {
            return raw.is_some_and(|raw| supports(game, raw));
        }
        self.supports.is_none_or(|supports| supports(args))
    }

    pub fn setup_frame(&self, stage: SetupStage, priority: i32) -> (SetupFrameScope, i32) {
        self.setup
            .frame_routes
            .iter()
            .find(|route| route.stage == stage && route.priority == priority)
            .map(|route| (route.scope, route.order))
            .unwrap_or_default()
    }

    pub(super) fn destination(&self) -> Option<BuffActDestination> {
        if self.runtime.execution.handler.is_some() {
            Some(BuffActDestination::Runtime)
        } else if self.transaction.handler.is_some() {
            Some(BuffActDestination::Transaction)
        } else if self.setup.handler.is_some() {
            Some(BuffActDestination::Setup)
        } else if self.state.hooks.attack_replacement.is_some() {
            Some(BuffActDestination::AttackReplacement)
        } else if self.state.hooks.hp_loss.is_some() {
            Some(BuffActDestination::HpLossState)
        } else if self.state.consumer
            || self.state.hooks.reserve_promotion.is_some()
            || self.state.hooks.shield_hit.is_some()
        {
            Some(BuffActDestination::StateConsumer)
        } else {
            None
        }
    }
}
