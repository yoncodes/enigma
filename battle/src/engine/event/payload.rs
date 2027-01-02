use crate::engine::manager::card::CardChangeKind;
use crate::engine::manager::ex_point::ExPointKind;
use crate::engine::manager::field::FieldChangeKind;
use crate::engine::manager::gauge::{GaugeChangeKind, GaugeKey};
use crate::engine::{event::kind::EventKind, skill::rule::CommandOrigin};
use sonettobuf::CardInfo;

#[derive(Debug, Clone, PartialEq)]
pub struct SovereignCardCreatedEvent {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub index: usize,
    pub team_type: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillEffectStartedEvent {
    pub action: Box<crate::engine::skill::action::SkillActionEvent>,
    pub hand_settlement: Option<CommandOrigin>,
}

impl From<crate::engine::skill::action::SkillActionEvent> for SkillEffectStartedEvent {
    fn from(action: crate::engine::skill::action::SkillActionEvent) -> Self {
        Self {
            action: Box::new(action),
            hand_settlement: None,
        }
    }
}

impl std::ops::Deref for SkillEffectStartedEvent {
    type Target = crate::engine::skill::action::SkillActionEvent;

    fn deref(&self) -> &Self::Target {
        self.action.as_ref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffAddedTotals {
    pub added_amount: i32,
    pub owner_total: i32,
    pub team_total: Option<i32>,
    pub owner_type_total: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffChangeEvent {
    pub source_uid: i64,
    pub target_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub before_amount: i32,
    pub after_amount: i32,
    pub added_totals: Option<BuffAddedTotals>,
    pub act_id: i32,
    pub act_value: i32,
    pub replaced_fixed_max_hp: Option<i32>,
    pub replaced_buff_id: Option<i32>,
    pub depleted_by: Option<BuffDepletion>,
    pub expiry: BuffExpiry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectBuffAddition {
    pub target_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuffDepletion {
    Count(CommandOrigin),
    AttackCharge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamBuffLayersSettled {
    pub team: i32,
    pub type_id: i32,
    pub before: i32,
    pub after: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BuffExpiry {
    #[default]
    None,
    Forced,
    Duration(i32),
}

impl BuffExpiry {
    pub fn expired(self) -> bool {
        self != Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffStateChangeEvent {
    pub source_uid: i64,
    pub target_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub before_ex_info: i32,
    pub after_ex_info: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffRejectedEvent {
    pub source_uid: i64,
    pub target_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub type_id: i32,
    pub blocker_buff_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuffFeatureTriggeredEvent {
    pub action_skill_id: i32,
    pub owner_uid: i64,
    pub source_uid: i64,
    pub target_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub act_id: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HitEvent {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub skill_id: i32,
    pub amount: i32,
    pub resolved_damage: i32,
    pub shield_absorbed: i32,
    pub is_crit: bool,
    pub career_restraint: bool,
    pub damage_from: crate::engine::manager::hp::HurtDamageFromType,
    pub typed_attack: Option<crate::engine::damage::DamageKind>,
    pub share_count: i32,
    pub received_share_count: i32,
    pub action_receipts: Vec<ShareRecipient>,
    pub defeat: Option<crate::engine::manager::hp::PendingDeath>,
    pub assassinate: bool,
    pub ignore_riposte: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareRecipient {
    pub uid: i64,
    pub action_count: i32,
}

impl ShareRecipient {
    pub fn new(uid: i64) -> Self {
        Self {
            uid,
            action_count: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityDiedEvent {
    pub source_uid: i64,
    pub target_uid: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealResolvedEvent {
    pub source_uid: i64,
    pub target_uid: i64,
    pub amount: i32,
    pub cast: Option<HealCast>,
    pub from_buff: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealCast {
    Direct(i32),
    Reaction(i32),
    Passive,
}

impl HealCast {
    pub fn skill_id(self) -> Option<i32> {
        match self {
            Self::Direct(skill_id) | Self::Reaction(skill_id) => Some(skill_id),
            Self::Passive => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UltimateMoxiePaidEvent {
    pub source_uid: i64,
    pub team: i32,
    pub amount: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExPointChangeEvent {
    pub origin: CommandOrigin,
    pub spent: bool,
    pub source_uid: i64,
    pub target_uid: i64,
    pub kind: ExPointKind,
    pub before: i32,
    pub requested_delta: i32,
    pub applied_delta: i32,
    pub after: i32,
    pub overflow: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EurekaChangeEvent {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub power_id: i32,
    pub before: i32,
    pub requested_delta: i32,
    pub applied_delta: i32,
    pub after: i32,
    pub overflow: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConduitActivatedEvent {
    pub source_uid: i64,
    pub team: i32,
    pub skill_id: i32,
    pub power_id: i32,
    pub activation_cost: i32,
    pub spent: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GaugeChangeEvent {
    pub origin: CommandOrigin,
    pub key: GaugeKey,
    pub source_uid: i64,
    pub source_skill_id: i32,
    pub config_effect: i32,
    pub progress_raw_delta: i32,
    pub kind: GaugeChangeKind,
    pub before: i32,
    pub requested_delta: i32,
    pub applied_delta: i32,
    pub after: i32,
    pub overflow: i32,
    pub before_max: Option<i32>,
    pub after_max: Option<i32>,
    pub enabled_before: bool,
    pub enabled_after: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardChangeEvent {
    pub origin: CommandOrigin,
    pub kind: CardChangeKind,
    pub before_count: i32,
    pub after_count: i32,
    pub before_energy: i32,
    pub after_energy: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldChangeEvent {
    pub origin: CommandOrigin,
    pub team: i32,
    pub kind: FieldChangeKind,
    pub field_id: i32,
    pub before_level: i32,
    pub after_level: i32,
    pub before_progress: i32,
    pub after_progress: i32,
    pub overflow: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SummonChangeEvent {
    pub origin: CommandOrigin,
    pub owner_uid: i64,
    pub summoned_id: i32,
    pub before_count: i32,
    pub after_count: i32,
    pub before_level: i32,
    pub after_level: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShellChangeEvent {
    pub kind: crate::engine::mechanic::shell::ShellChangeKind,
    pub source_uid: i64,
    pub target_uid: i64,
    pub stock_buff_id: i32,
    pub deployed_buff_id: i32,
    pub amount: i32,
    pub transaction_amount: i32,
    pub settles_transaction: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformEntry {
    Sibling,
    WithinTransform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityEntry {
    Summoned,
    Reserve,
    Wave,
}

impl EntityEntry {
    fn activation(self) -> Option<EventKind> {
        match self {
            Self::Summoned => None,
            Self::Reserve => Some(EventKind::ReserveEntry),
            Self::Wave => Some(EventKind::WaveEntry),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionChangeEvent {
    pub entity_uid: i64,
    pub before: i32,
    pub after: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BattleEvent {
    EnterFight,
    EntityEntered {
        target_uid: i64,
        entry: EntityEntry,
    },
    EntityTransformed {
        target_uid: i64,
        entry: TransformEntry,
    },
    RoundStart,
    ActionQueueSubmitted {
        team: i32,
        emitter_uid: i64,
        cards: Vec<CardInfo>,
        action_count: usize,
    },
    ActionQueueCommitted {
        team: i32,
        emitter_uid: i64,
        cards: Vec<CardInfo>,
        action_count: usize,
    },
    EmptyActionAreaResolving {
        emitter_uid: i64,
    },
    PlayerActionsResolved {
        team: i32,
        emitter_uid: i64,
    },
    ImpromptuResolved {
        team: i32,
        emitter_uid: i64,
        critical_action_count: i32,
    },
    SkillEffectStarted(SkillEffectStartedEvent),
    SkillEffectsPrepared(Box<crate::engine::skill::action::SkillActionEvent>),
    SkillAction(crate::engine::skill::action::SkillActionEvent),
    AllyAction(crate::engine::skill::action::ActionEvent),
    BuffAdded(BuffChangeEvent),
    BuffChanged(BuffChangeEvent),
    TeamBuffLayersSettled(TeamBuffLayersSettled),
    BuffStateChanged(BuffStateChangeEvent),
    BuffRemoved(BuffChangeEvent),
    BuffRejected(BuffRejectedEvent),
    BuffsSettled(Vec<BuffChangeEvent>),
    PostSettlement(Vec<BuffChangeEvent>),
    AfterSideFinalExpiry(Vec<BuffChangeEvent>),
    BuffFeatureTriggered(BuffFeatureTriggeredEvent),
    HpLost {
        origin: CommandOrigin,
        source_uid: i64,
        skill_id: i32,
        target_uid: i64,
        amount: i32,
        requested_loss: Option<i32>,
        damage_from: crate::engine::manager::hp::HurtDamageFromType,
        buff_uid: Option<i64>,
    },
    // A ShareHurt split: the attacker hit the target, which shared damage with the recipients.
    DamageShared {
        origin: CommandOrigin,
        source_uid: i64,
        target_uid: i64,
        recipients: Vec<ShareRecipient>,
        action_receipts: Vec<ShareRecipient>,
        amount: i32,
        share_count: i32,
        damage_from: crate::engine::manager::hp::HurtDamageFromType,
    },
    HpHealed {
        origin: CommandOrigin,
        source_uid: i64,
        target_uid: i64,
        amount: i32,
    },
    HealResolved(HealResolvedEvent),
    ToughnessBroken {
        source_uid: i64,
        target_uid: i64,
        skill_id: i32,
        target_defeated: bool,
    },
    Hit(HitEvent),
    AttackAvoided {
        source_uid: i64,
        target_uid: i64,
    },
    EntityDied(EntityDiedEvent),
    BattleTerminalCommitted {
        outcome: crate::engine::round::outcome::BattleOutcome,
        winning_team: i32,
    },
    ExPointChanged(ExPointChangeEvent),
    IndicatorAdded {
        indicator_id: i32,
    },
    UltimateMoxiePaid(UltimateMoxiePaidEvent),
    ExPointOverflow(ExPointChangeEvent),
    EurekaChanged(EurekaChangeEvent),
    ConduitActivated(ConduitActivatedEvent),
    GaugeChanged(GaugeChangeEvent),
    CardChanged(CardChangeEvent),
    SovereignCardCreated(SovereignCardCreatedEvent),
    FieldChanged(FieldChangeEvent),
    FieldTransferred {
        team: i32,
        amount: i32,
        at_max_level: bool,
    },
    SummonChanged(SummonChangeEvent),
    ShellChanged(ShellChangeEvent),
    BloodtitheChanged {
        team: i32,
        before: i32,
        delta: i32,
        after: i32,
    },
    QteRoundEnter {
        team_type: i32,
    },
    QteRoundExit {
        team_type: i32,
    },
    PositionChanged(PositionChangeEvent),
    Kind(EventKind),
}

impl BattleEvent {
    pub(crate) fn moxie_spender(&self) -> Option<i64> {
        self.moxie_payment().map(|payment| payment.target_uid)
    }

    pub(crate) fn moxie_payment(&self) -> Option<&ExPointChangeEvent> {
        match self {
            Self::ExPointChanged(change)
                if change.kind == ExPointKind::Common
                    && change.spent
                    && change.applied_delta < 0 =>
            {
                Some(change)
            }
            _ => None,
        }
    }

    pub fn skill_action_event(&self) -> Option<&crate::engine::skill::action::SkillActionEvent> {
        match self {
            Self::SkillEffectStarted(started) => Some(started.action.as_ref()),
            Self::SkillEffectsPrepared(action) => Some(action.as_ref()),
            Self::SkillAction(action) => Some(action),
            _ => None,
        }
    }

    pub fn source_uid(&self) -> Option<i64> {
        match self {
            Self::ActionQueueSubmitted { emitter_uid, .. }
            | Self::ActionQueueCommitted { emitter_uid, .. }
            | Self::EmptyActionAreaResolving { emitter_uid }
            | Self::PlayerActionsResolved { emitter_uid, .. }
            | Self::ImpromptuResolved { emitter_uid, .. } => Some(*emitter_uid),
            Self::SkillEffectStarted(started) => Some(started.source_uid),
            Self::SkillEffectsPrepared(action) => Some(action.source_uid),
            Self::SkillAction(action) => Some(action.source_uid),
            Self::AllyAction(action) => Some(action.source_uid),
            Self::BuffAdded(change) | Self::BuffChanged(change) | Self::BuffRemoved(change) => {
                Some(change.source_uid)
            }
            Self::BuffRejected(change) => Some(change.source_uid),
            Self::BuffStateChanged(change) => Some(change.source_uid),
            Self::BuffFeatureTriggered(trigger) => Some(trigger.source_uid),
            Self::HpLost { source_uid, .. }
            | Self::DamageShared { source_uid, .. }
            | Self::HpHealed { source_uid, .. }
            | Self::AttackAvoided { source_uid, .. }
            | Self::ToughnessBroken { source_uid, .. } => Some(*source_uid),
            Self::HealResolved(heal) => Some(heal.source_uid),
            Self::Hit(hit) => Some(hit.source_uid),
            Self::EntityDied(death) => Some(death.source_uid),
            Self::ExPointChanged(change) | Self::ExPointOverflow(change) => Some(change.source_uid),
            Self::UltimateMoxiePaid(payment) => Some(payment.source_uid),
            Self::EurekaChanged(change) => Some(change.source_uid),
            Self::ConduitActivated(change) => Some(change.source_uid),
            Self::GaugeChanged(change) => Some(change.source_uid),
            Self::SovereignCardCreated(change) => Some(change.owner_uid),
            Self::SummonChanged(change) => Some(change.owner_uid),
            Self::ShellChanged(change) => Some(change.source_uid),
            Self::PositionChanged(change) => Some(change.entity_uid),
            Self::EnterFight
            | Self::EntityEntered { .. }
            | Self::EntityTransformed { .. }
            | Self::RoundStart
            | Self::BattleTerminalCommitted { .. }
            | Self::CardChanged(_)
            | Self::FieldChanged(_)
            | Self::FieldTransferred { .. }
            | Self::TeamBuffLayersSettled(_)
            | Self::IndicatorAdded { .. }
            | Self::BuffsSettled(_)
            | Self::PostSettlement(_)
            | Self::AfterSideFinalExpiry(_)
            | Self::BloodtitheChanged { .. }
            | Self::QteRoundEnter { .. }
            | Self::QteRoundExit { .. }
            | Self::Kind(_) => None,
        }
    }

    pub fn target_uid(&self) -> Option<i64> {
        match self {
            Self::EntityEntered { target_uid, .. }
            | Self::EntityTransformed { target_uid, .. }
            | Self::HpLost { target_uid, .. }
            | Self::DamageShared { target_uid, .. }
            | Self::HpHealed { target_uid, .. }
            | Self::AttackAvoided { target_uid, .. }
            | Self::ToughnessBroken { target_uid, .. } => Some(*target_uid),
            Self::SkillEffectStarted(started) => Some(started.target_uid),
            Self::SkillEffectsPrepared(action) => Some(action.target_uid),
            Self::SkillAction(action) => Some(action.target_uid),
            Self::AllyAction(action) => Some(action.target_uid),
            Self::BuffAdded(change) | Self::BuffChanged(change) | Self::BuffRemoved(change) => {
                Some(change.target_uid)
            }
            Self::BuffRejected(change) => Some(change.target_uid),
            Self::BuffStateChanged(change) => Some(change.target_uid),
            Self::BuffFeatureTriggered(trigger) => Some(trigger.target_uid),
            Self::HealResolved(heal) => Some(heal.target_uid),
            Self::Hit(hit) => Some(hit.target_uid),
            Self::EntityDied(death) => Some(death.target_uid),
            Self::ExPointChanged(change) | Self::ExPointOverflow(change) => Some(change.target_uid),
            Self::UltimateMoxiePaid(payment) => Some(payment.source_uid),
            Self::EurekaChanged(change) => Some(change.target_uid),
            Self::ConduitActivated(change) => Some(change.source_uid),
            Self::SummonChanged(change) => Some(change.owner_uid),
            Self::ShellChanged(change) => Some(change.target_uid),
            Self::SovereignCardCreated(change) => Some(change.owner_uid),
            Self::PositionChanged(change) => Some(change.entity_uid),
            Self::EnterFight
            | Self::BattleTerminalCommitted { .. }
            | Self::RoundStart
            | Self::ActionQueueSubmitted { .. }
            | Self::ActionQueueCommitted { .. }
            | Self::EmptyActionAreaResolving { .. }
            | Self::PlayerActionsResolved { .. }
            | Self::ImpromptuResolved { .. }
            | Self::GaugeChanged(_)
            | Self::CardChanged(_)
            | Self::FieldChanged(_)
            | Self::FieldTransferred { .. }
            | Self::TeamBuffLayersSettled(_)
            | Self::IndicatorAdded { .. }
            | Self::BuffsSettled(_)
            | Self::PostSettlement(_)
            | Self::AfterSideFinalExpiry(_)
            | Self::BloodtitheChanged { .. }
            | Self::QteRoundEnter { .. }
            | Self::QteRoundExit { .. }
            | Self::Kind(_) => None,
        }
    }

    pub fn share_action_receipts(&self) -> &[ShareRecipient] {
        match self {
            Self::DamageShared {
                action_receipts, ..
            } => action_receipts,
            Self::Hit(hit) => &hit.action_receipts,
            _ => &[],
        }
    }

    pub fn kind(&self) -> EventKind {
        match self {
            Self::EnterFight => EventKind::EnterFight,
            Self::EntityEntered { .. } => EventKind::EntityEntered,
            Self::EntityTransformed { .. } => EventKind::EntityTransformed,
            Self::RoundStart => EventKind::RoundStart,
            Self::ActionQueueSubmitted { .. } => EventKind::ActionQueueSubmitted,
            Self::ActionQueueCommitted { .. } => EventKind::ActionQueueCommitted,
            Self::EmptyActionAreaResolving { .. } => EventKind::EmptyActionAreaResolving,
            Self::PlayerActionsResolved { .. } => EventKind::PlayerActionsResolved,
            Self::ImpromptuResolved { .. } => EventKind::ImpromptuResolved,
            Self::SkillEffectStarted(_) => EventKind::SkillEffectStarted,
            Self::SkillEffectsPrepared(_) => EventKind::SkillEffectsPrepared,
            Self::SkillAction(_) => EventKind::SkillAction,
            Self::AllyAction(_) => EventKind::AllyAction,
            Self::BuffAdded(_) => EventKind::BuffAdded,
            Self::BuffChanged(_) => EventKind::BuffChanged,
            Self::TeamBuffLayersSettled(_) => EventKind::TeamBuffLayersSettled,
            Self::BuffStateChanged(_) => EventKind::BuffStateChanged,
            Self::BuffRemoved(_) => EventKind::BuffRemoved,
            Self::BuffRejected(_) => EventKind::BuffRejected,
            Self::BuffsSettled(_) => EventKind::RoundEndFinalSettlement,
            Self::PostSettlement(_) => EventKind::RoundEndPostSettlement,
            Self::AfterSideFinalExpiry(_) => EventKind::RoundEndAfterSideFinalExpiry,
            Self::BuffFeatureTriggered(_) => EventKind::BuffFeatureTriggered,
            Self::HpLost { .. } => EventKind::HpLost,
            Self::DamageShared { .. } => EventKind::DamageShared,
            Self::HpHealed { .. } => EventKind::HpHealed,
            Self::HealResolved(_) => EventKind::HealResolved,
            Self::Hit(_) => EventKind::TargetAttacked,
            Self::AttackAvoided { .. } => EventKind::AttackAvoided,
            Self::ToughnessBroken { .. } => EventKind::ToughnessBroken,
            Self::EntityDied(_) => EventKind::EntityDied,
            Self::BattleTerminalCommitted { .. } => EventKind::BattleTerminalCommitted,
            Self::ExPointChanged(_) => EventKind::ExPointChanged,
            Self::IndicatorAdded { .. } => EventKind::IndicatorAdded,
            Self::UltimateMoxiePaid(_) => EventKind::UltimateMoxiePaid,
            Self::ExPointOverflow(_) => EventKind::ExPointOverflow,
            Self::EurekaChanged(_) => EventKind::EurekaChanged,
            Self::ConduitActivated(_) => EventKind::ConduitActivated,
            Self::GaugeChanged(_) => EventKind::GaugeChanged,
            Self::CardChanged(_) => EventKind::CardChanged,
            Self::SovereignCardCreated(_) => EventKind::SovereignCardCreated,
            Self::FieldChanged(_) => EventKind::FieldChanged,
            Self::FieldTransferred { .. } => EventKind::FieldTransferred,
            Self::SummonChanged(_) => EventKind::SummonChanged,
            Self::ShellChanged(change) => match change.kind {
                crate::engine::mechanic::shell::ShellChangeKind::Deployed => {
                    EventKind::ShellDeployed
                }
                crate::engine::mechanic::shell::ShellChangeKind::Retrieved => {
                    EventKind::ShellRetrieved
                }
            },
            Self::BloodtitheChanged { .. } => EventKind::BloodtitheChanged,
            Self::QteRoundEnter { .. } => EventKind::QteRoundEnter,
            Self::QteRoundExit { .. } => EventKind::QteRoundExit,
            Self::PositionChanged(_) => EventKind::PositionChanged,
            Self::Kind(kind) => *kind,
        }
    }

    pub fn subscription_kinds(&self) -> impl Iterator<Item = EventKind> {
        let publishes_target_attacked = !matches!(self, Self::Hit(_))
            || matches!(
                self,
                Self::Hit(HitEvent {
                    damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
                    ..
                })
            );
        [
            publishes_target_attacked.then_some(self.kind()),
            match self {
                Self::EntityEntered { entry, .. } => entry.activation(),
                _ => None,
            },
            matches!(self, Self::Hit(_)).then_some(EventKind::BeAttacked),
            matches!(self, Self::Hit(_)).then_some(EventKind::Riposte),
            matches!(
                self,
                Self::SkillAction(crate::engine::skill::action::SkillActionEvent {
                    phase: crate::engine::skill::action::SkillPhase::HitPassives,
                    ..
                })
            )
            .then_some(EventKind::SkillCast),
        ]
        .into_iter()
        .flatten()
    }
}

#[cfg(test)]
mod subscription_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buff_changes_keep_committed_identity_and_amounts() {
        let change = BuffChangeEvent {
            source_uid: 10,
            target_uid: -1,
            buff_uid: -20,
            buff_id: 30,
            before_amount: 1,
            after_amount: 2,
            added_totals: None,
            act_id: 0,
            act_value: 0,
            replaced_fixed_max_hp: None,
            replaced_buff_id: None,
            depleted_by: None,
            expiry: BuffExpiry::None,
        };

        assert_eq!(BattleEvent::BuffAdded(change).kind(), EventKind::BuffAdded);
        assert_eq!(
            BattleEvent::BuffChanged(change).kind(),
            EventKind::BuffChanged
        );
        assert_eq!(
            BattleEvent::BuffRemoved(change).kind(),
            EventKind::BuffRemoved
        );
        assert_eq!(change.after_amount, 2);
    }
}
