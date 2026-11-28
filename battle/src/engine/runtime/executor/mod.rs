mod moxie_payment;

use crate::engine::{
    event::{bus::EventBus, payload::BattleEvent},
    manager::{
        BattleManagers, HpExecution,
        buff::{BuffChanges, BuffCommandError},
        card::{CardChanges, CardCommandError},
        conduit::{ConduitChange, ConduitError},
        contract::{ContractChange, ContractError},
        emitter::EmitterChange,
        entity::position::{MoveFrontChanges, MoveFrontError},
        entity::{EntityChanges, EntityCommandError},
        eureka::{EurekaChanges, EurekaCommandError},
        ex_point::{ExPointChanges, ExPointCommand, ExPointCommandError},
        field::{FieldChange, FieldCommandError},
        fight_progress::{FightProgressChange, FightProgressError, FightProgressValueChange},
        gauge::{GaugeBatchChanges, GaugeChange, GaugeCommandError},
        hp::HpChanges,
        shield::{ShieldChanges, ShieldCommandError},
        summon::{SummonChanges, SummonCommandError},
        upgrade::{UpgradeChange, UpgradeCommandError},
    },
    mechanic::{
        buff_precast::{BuffPrecastChanges, BuffPrecastError},
        field_transfer::{FieldTransferChanges, FieldTransferError},
        focus_all_entity_buff::{FocusAllEntityBuffChanges, FocusAllEntityBuffError},
        hedone_device_power::HedoneDevicePowerError,
        hedone_starting_charge::{HedoneStartingChargeChanges, HedoneStartingChargeError},
        magic_circle_level::{MagicCircleLevelChanges, MagicCircleLevelError},
        monster_change::{MonsterChangeChanges, MonsterChangeError},
        shell::{ShellChanges, ShellError},
    },
    runtime::change::BattleChange,
    skill::{
        behavior::registry::OutputOwner,
        buff_act::{
            blood_pool::count_add_ex_point::{self, Settlement as BloodPoolMoxieSettlement},
            ex_point_add_by_hit::{self, Settlement as HitMoxieSettlement},
            raspberry::{CapacityError, CapacityResult},
        },
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(crate) struct ActionHandSettlement {
    composition: CardChanges,
    rewards: Vec<ExPointChanges>,
}

pub(crate) enum RuleOutcome {
    PublishedEvent,
    SkillLifecycle(crate::engine::skill::action::SkillLifecycle),
    DeathSettlement(crate::engine::manager::hp::PendingDeath),
    SkillActionStarted {
        lifecycle: crate::engine::skill::action::SkillLifecycle,
        cost: ExPointChanges,
    },
    ActionCostPaid(ExPointChanges),
    PaidSkillStarted(crate::engine::skill::action::SkillLifecycle),
    ActionHandSettlement(Box<ActionHandSettlement>),
    Buff(Box<BuffChanges>),
    BuffBatch(Vec<BuffChanges>),
    BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult),
    EffectMarker(crate::engine::skill::rule::output::EffectMarker),
    CopyPreview {
        target_uid: i64,
    },
    SceneChange {
        scene_id: i32,
    },
    BuffActTrigger(crate::engine::manager::buff::BuffActTriggerResult),
    BuffActInfoMarker(crate::engine::manager::buff::BuffActInfoMarkerResult),
    StateChanged,
    NuoDiKaHit(crate::engine::mechanic::nuo_di_ka::NuoDiKaHit),
    Hp(Box<HpExecution>),
    HpBatch(Vec<HpExecution>),
    Injury(crate::engine::manager::injury::InjuryChange),
    Revive(Box<crate::engine::manager::revive::ReviveChanges>),
    Shield(Box<ShieldChanges>),
    ExPoint(ExPointChanges),
    BloodPoolMoxie(BloodPoolMoxieSettlement),
    HitMoxieAward(HitMoxieSettlement),
    Eureka(EurekaChanges),
    Gauge(GaugeChange),
    RawGaugeContribution,
    RawGaugeBatch(GaugeBatchChanges),
    BloodtitheSpend(Box<crate::engine::mechanic::bloodtithe::spend::SpendChanges>),
    NuoDiKa(crate::engine::mechanic::nuo_di_ka::NuoDiKaChange),
    Emitter(EmitterChange),
    ReserveCycleCommitted,
    ReservesCleared(crate::engine::fight::reserve::ReservesCleared),
    Entity(Box<EntityChanges>),
    MoveFront(MoveFrontChanges),
    MonsterChange(Box<MonsterChangeChanges>),
    Card(Box<CardChanges>),
    BuffPrecast(Box<BuffPrecastChanges>),
    HedoneStartingCharge(Box<HedoneStartingChargeChanges>),
    Conduit(ConduitChange),
    Contract(ContractChange),
    Field(FieldChange),
    FightProgress(FightProgressChange),
    FightProgressValue(FightProgressValueChange),
    LegacyProgressDelta(crate::engine::manager::fight_progress::LegacyProgressDelta),
    FieldTransfer(Box<FieldTransferChanges>),
    MagicCircleLevel(Box<MagicCircleLevelChanges>),
    FocusAllEntityBuff(Box<FocusAllEntityBuffChanges>),
    Shell(Box<ShellChanges>),
    RaspberryCapacity(Box<CapacityResult>),
    Summon(SummonChanges),
    Upgrade(UpgradeChange),
    ToughnessRecovered(crate::engine::manager::toughness::ToughnessRecovery),
    ThresholdSkills(Vec<crate::engine::skill::action::SkillInvocation>),
    ActiveSkillTargetsModified(i32),
}

impl RuleOutcome {
    pub(crate) fn followups(&self) -> Vec<(RuleOp, OutputOwner)> {
        match self {
            Self::Shell(changes) => changes
                .skills
                .iter()
                .cloned()
                .map(|skill| (RuleOp::Skill(skill), OutputOwner::Skill))
                .collect(),
            Self::ThresholdSkills(skills) => skills
                .iter()
                .cloned()
                .map(|skill| (RuleOp::Skill(skill), OutputOwner::Skill))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn owned_changes(&self) -> Vec<(OutputOwner, BattleChange)> {
        match self {
            Self::Card(changes)
                if changes.kind
                    == crate::engine::manager::card::CardChangeKind::InitialSovereignBoost =>
            {
                vec![(
                    OutputOwner::InitialSovereignBoost,
                    BattleChange::Card(changes.clone()),
                )]
            }
            Self::BloodtitheSpend(changes) => vec![
                (OutputOwner::Parent, BattleChange::Gauge(changes.gauge)),
                (
                    OutputOwner::Skill,
                    BattleChange::Buff(Box::new(changes.buff.clone())),
                ),
            ],
            Self::MonsterChange(changes) => {
                let mut owned = Vec::new();
                if let Some(toughness) = changes.toughness {
                    owned.push((
                        OutputOwner::NestedLifecycleMechanic,
                        BattleChange::ToughnessReset(toughness),
                    ));
                }
                if let Some(cards) = &changes.cards {
                    owned.push((
                        OutputOwner::Skill,
                        BattleChange::Card(Box::new(cards.clone())),
                    ));
                }
                owned
            }
            _ => Vec::new(),
        }
    }

    pub(crate) fn applied_damage(&self) -> i32 {
        match self {
            Self::Hp(execution) => execution.changes.applied_damage(),
            Self::HpBatch(changes) => changes
                .iter()
                .map(|execution| execution.changes.applied_damage())
                .sum(),
            _ => 0,
        }
    }

    pub(crate) fn death_count(&self) -> i32 {
        let deaths = |changes: &HpChanges| {
            changes
                .with_shares()
                .filter(|change| change.caused_death())
                .count() as i32
        };
        match self {
            Self::Hp(execution) => deaths(&execution.changes),
            Self::HpBatch(changes) => changes
                .iter()
                .map(|execution| deaths(&execution.changes))
                .sum(),
            _ => 0,
        }
    }

    pub(crate) fn guard_break_count(&self) -> i32 {
        let broke =
            |change: &HpChanges| i32::from(change.toughness.is_some_and(|change| change.broke));
        match self {
            Self::Hp(execution) => broke(&execution.changes),
            Self::HpBatch(changes) => changes
                .iter()
                .map(|execution| broke(&execution.changes))
                .sum(),
            _ => 0,
        }
    }

    pub(crate) fn take_deaths(&mut self) -> Vec<crate::engine::manager::hp::PendingDeath> {
        match self {
            Self::Hp(execution) => execution.changes.take_deaths_with_shares(),
            Self::HpBatch(changes) => changes
                .iter_mut()
                .flat_map(|execution| execution.changes.take_deaths_with_shares())
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn settles_death_immediately(&self) -> bool {
        let immediate = |changes: &HpChanges| {
            crate::engine::skill::behavior::registry::find_key(
                changes.origin.key.opcode,
                changes.origin.key.type_name,
            )
            .is_some_and(|definition| {
                definition.death_settlement
                    == crate::engine::skill::behavior::registry::DeathSettlement::Immediate
            })
        };
        match self {
            Self::Hp(execution) => immediate(&execution.changes),
            Self::HpBatch(changes) => changes
                .iter()
                .any(|execution| immediate(&execution.changes)),
            _ => false,
        }
    }

    pub(crate) fn injured_targets(&self) -> Vec<i64> {
        let injured =
            |change: &HpChanges| change.hp.filter(|hp| hp.is_loss()).map(|hp| hp.target_uid);
        match self {
            Self::Hp(execution) => execution
                .changes
                .with_shares()
                .filter_map(injured)
                .collect(),
            Self::HpBatch(changes) => changes
                .iter()
                .flat_map(|execution| execution.changes.with_shares().filter_map(injured))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn changes(&self) -> Vec<BattleChange> {
        match self {
            Self::PublishedEvent => Vec::new(),
            Self::SkillLifecycle(change) => vec![BattleChange::SkillLifecycle(change.clone())],
            Self::PaidSkillStarted(change) => vec![BattleChange::SkillLifecycle(change.clone())],
            Self::ActionCostPaid(change) => vec![BattleChange::ExPoint(*change)],
            Self::DeathSettlement(_) => Vec::new(),
            Self::SkillActionStarted { lifecycle, cost } => vec![
                BattleChange::SkillLifecycle(lifecycle.clone()),
                BattleChange::ExPoint(*cost),
            ],
            Self::ActionHandSettlement(settlement) => settlement
                .rewards
                .iter()
                .copied()
                .map(BattleChange::ExPoint)
                .chain(std::iter::once(BattleChange::Card(Box::new(
                    settlement.composition.clone(),
                ))))
                .collect(),
            Self::Buff(change) => std::iter::once(BattleChange::Buff(change.clone()))
                .chain(
                    change
                        .act_info_markers
                        .iter()
                        .cloned()
                        .map(BattleChange::BuffActInfoMarker),
                )
                .collect(),
            Self::BuffBatch(changes) => changes
                .iter()
                .flat_map(|change| {
                    std::iter::once(BattleChange::Buff(Box::new(change.clone()))).chain(
                        change
                            .act_info_markers
                            .iter()
                            .cloned()
                            .map(BattleChange::BuffActInfoMarker),
                    )
                })
                .collect(),
            Self::BuffFeatureMarker(change) => vec![BattleChange::BuffFeatureMarker(*change)],
            Self::EffectMarker(change) => vec![BattleChange::EffectMarker(change.clone())],
            Self::CopyPreview { target_uid } => vec![BattleChange::CopyPreview {
                target_uid: *target_uid,
            }],
            Self::SceneChange { scene_id } => vec![BattleChange::SceneChange {
                scene_id: *scene_id,
            }],
            Self::BuffActTrigger(change) => vec![BattleChange::BuffActTrigger(*change)],
            Self::BuffActInfoMarker(change) => {
                vec![BattleChange::BuffActInfoMarker(change.clone())]
            }
            Self::StateChanged | Self::ReserveCycleCommitted => Vec::new(),
            Self::NuoDiKaHit(hit) => vec![BattleChange::NuoDiKaHit(*hit)],
            Self::Hp(execution) => execution
                .before_hp_markers
                .iter()
                .cloned()
                .map(BattleChange::BuffActInfoMarker)
                .chain(std::iter::once(BattleChange::Hp(Box::new(
                    execution.changes.clone(),
                ))))
                .chain(
                    execution
                        .after_hp_markers
                        .iter()
                        .cloned()
                        .map(BattleChange::BuffActInfoMarker),
                )
                .chain(execution.indicator.clone().map(BattleChange::EffectMarker))
                .collect(),
            Self::HpBatch(changes) => changes
                .iter()
                .flat_map(|execution| {
                    execution
                        .before_hp_markers
                        .iter()
                        .cloned()
                        .map(BattleChange::BuffActInfoMarker)
                        .chain(std::iter::once(BattleChange::Hp(Box::new(
                            execution.changes.clone(),
                        ))))
                        .chain(
                            execution
                                .after_hp_markers
                                .iter()
                                .cloned()
                                .map(BattleChange::BuffActInfoMarker),
                        )
                        .chain(execution.indicator.clone().map(BattleChange::EffectMarker))
                })
                .collect(),
            Self::Injury(change) => vec![BattleChange::Injury(change.clone())],
            Self::Revive(changes) => changes
                .hp
                .iter()
                .map(|change| BattleChange::Hp(change.clone()))
                .chain(
                    changes
                        .buffs
                        .iter()
                        .cloned()
                        .map(|change| BattleChange::Buff(Box::new(change))),
                )
                .collect(),
            Self::Shield(changes) => vec![BattleChange::Shield(changes.clone())],
            Self::ExPoint(change) => vec![BattleChange::ExPoint(*change)],
            Self::HitMoxieAward(settlement) => settlement
                .marker
                .into_iter()
                .map(BattleChange::BuffFeatureMarker)
                .chain(std::iter::once(BattleChange::ExPoint(settlement.change)))
                .collect(),
            Self::BloodPoolMoxie(settlement) => settlement
                .marker
                .into_iter()
                .map(BattleChange::BuffFeatureMarker)
                .chain(std::iter::once(BattleChange::ExPoint(settlement.change)))
                .collect(),
            Self::Eureka(change) => vec![BattleChange::Eureka(change.clone())],
            Self::Gauge(change) => vec![BattleChange::Gauge(*change)],
            Self::RawGaugeContribution => Vec::new(),
            Self::RawGaugeBatch(changes) => vec![BattleChange::Gauge(changes.combined)],
            Self::BloodtitheSpend(_) => Vec::new(),
            Self::NuoDiKa(change) => vec![BattleChange::NuoDiKa(*change)],
            Self::Emitter(change) => vec![BattleChange::Emitter(*change)],
            Self::ReservesCleared(change) => vec![BattleChange::ReservesCleared(change.clone())],
            Self::Entity(change) => vec![BattleChange::Entity(change.clone())],
            Self::MoveFront(change) => vec![BattleChange::MoveFront(change.clone())],
            Self::MonsterChange(changes) => {
                vec![BattleChange::Entity(Box::new(changes.entity.clone()))]
            }
            Self::Card(change)
                if change.kind
                    == crate::engine::manager::card::CardChangeKind::InitialSovereignBoost =>
            {
                Vec::new()
            }
            Self::Card(change) => vec![BattleChange::Card(change.clone())],
            Self::BuffPrecast(changes) => vec![
                BattleChange::Buff(Box::new(changes.buff.clone())),
                BattleChange::Card(Box::new(changes.card.clone())),
            ],
            Self::HedoneStartingCharge(changes) => vec![
                BattleChange::Card(Box::new(changes.card.clone())),
                BattleChange::Buff(Box::new(changes.buff.clone())),
                BattleChange::BuffActInfoMarker(changes.marker.clone()),
            ],
            Self::Conduit(change) => vec![BattleChange::Conduit(change.clone())],
            Self::Contract(change) => vec![BattleChange::Contract(change.clone())],
            Self::Field(change) => vec![BattleChange::Field(*change)],
            Self::FightProgress(change) => vec![BattleChange::FightProgress(*change)],
            Self::FightProgressValue(change) => vec![BattleChange::FightProgressValue(*change)],
            Self::LegacyProgressDelta(change) => vec![BattleChange::LegacyProgressDelta(*change)],
            Self::FieldTransfer(changes) => changes
                .buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .chain(std::iter::once(BattleChange::Field(changes.field)))
                .collect(),
            Self::MagicCircleLevel(changes) => changes
                .removed_buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .chain(std::iter::once(BattleChange::Field(changes.removed_field)))
                .chain(
                    changes
                        .added_buffs
                        .iter()
                        .cloned()
                        .map(|change| BattleChange::Buff(Box::new(change))),
                )
                .chain(std::iter::once(BattleChange::Field(changes.added_field)))
                .collect(),
            Self::FocusAllEntityBuff(changes) => changes
                .buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .chain(std::iter::once(BattleChange::EffectMarker(
                    changes.marker.clone(),
                )))
                .collect(),
            Self::Shell(changes) => changes
                .buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .collect(),
            Self::RaspberryCapacity(result) => {
                let ex_point = match result.as_ref() {
                    CapacityResult::Applied(changes) => changes.ex_point,
                    CapacityResult::AtCap(_) => None,
                };
                ex_point
                    .map(BattleChange::ExPoint)
                    .into_iter()
                    .chain(std::iter::once(BattleChange::RaspberryCapacity(
                        result.clone(),
                    )))
                    .collect()
            }
            Self::Summon(change) => vec![BattleChange::Summon(*change)],
            Self::Upgrade(change) => vec![BattleChange::Upgrade(change.clone())],
            Self::ToughnessRecovered(change) => vec![BattleChange::ToughnessRecovered(*change)],
            Self::ThresholdSkills(_) => Vec::new(),
            Self::ActiveSkillTargetsModified(_) => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RuleExecutionError {
    Buff(BuffCommandError),
    Hp(crate::engine::manager::hp::HpCommandError),
    Shield(ShieldCommandError),
    ExPoint(ExPointCommandError),
    Eureka(EurekaCommandError),
    Entity(EntityCommandError),
    MoveFront(MoveFrontError),
    MonsterChange(MonsterChangeError),
    Gauge(GaugeCommandError),
    BloodtitheSpend(crate::engine::mechanic::bloodtithe::spend::SpendError),
    NuoDiKa(crate::engine::mechanic::nuo_di_ka::NuoDiKaError),
    Card(CardCommandError),
    BuffPrecast(BuffPrecastError),
    HedoneDevicePower(HedoneDevicePowerError),
    HedoneStartingCharge(HedoneStartingChargeError),
    Conduit(ConduitError),
    Contract(ContractError),
    Field(FieldCommandError),
    FightProgress(FightProgressError),
    HedoneCounter(crate::engine::manager::hedone_counter::HedoneCounterError),
    HedoneCounterClear(crate::engine::manager::hedone_counter::HedoneCounterClearError),
    HedoneDamage(crate::engine::manager::hedone_counter::HedoneDamageError),
    FieldTransfer(FieldTransferError),
    MagicCircleLevel(MagicCircleLevelError),
    FocusAllEntityBuff(FocusAllEntityBuffError),
    Shell(ShellError),
    RaspberryCapacity(CapacityError),
    Summon(SummonCommandError),
    Upgrade(UpgradeCommandError),
    Revive(crate::engine::manager::revive::ReviveError),
    UnexpectedSkill,
}

impl From<BuffCommandError> for RuleExecutionError {
    fn from(value: BuffCommandError) -> Self {
        Self::Buff(value)
    }
}

impl From<crate::engine::manager::hp::HpCommandError> for RuleExecutionError {
    fn from(value: crate::engine::manager::hp::HpCommandError) -> Self {
        Self::Hp(value)
    }
}

impl From<ShieldCommandError> for RuleExecutionError {
    fn from(value: ShieldCommandError) -> Self {
        Self::Shield(value)
    }
}

impl From<ExPointCommandError> for RuleExecutionError {
    fn from(value: ExPointCommandError) -> Self {
        Self::ExPoint(value)
    }
}

impl From<EurekaCommandError> for RuleExecutionError {
    fn from(value: EurekaCommandError) -> Self {
        Self::Eureka(value)
    }
}

impl From<EntityCommandError> for RuleExecutionError {
    fn from(value: EntityCommandError) -> Self {
        Self::Entity(value)
    }
}

impl From<MoveFrontError> for RuleExecutionError {
    fn from(value: MoveFrontError) -> Self {
        Self::MoveFront(value)
    }
}

impl From<MonsterChangeError> for RuleExecutionError {
    fn from(value: MonsterChangeError) -> Self {
        Self::MonsterChange(value)
    }
}

impl From<GaugeCommandError> for RuleExecutionError {
    fn from(value: GaugeCommandError) -> Self {
        Self::Gauge(value)
    }
}

impl From<crate::engine::mechanic::bloodtithe::spend::SpendError> for RuleExecutionError {
    fn from(value: crate::engine::mechanic::bloodtithe::spend::SpendError) -> Self {
        Self::BloodtitheSpend(value)
    }
}

impl From<CardCommandError> for RuleExecutionError {
    fn from(value: CardCommandError) -> Self {
        Self::Card(value)
    }
}

impl From<BuffPrecastError> for RuleExecutionError {
    fn from(value: BuffPrecastError) -> Self {
        Self::BuffPrecast(value)
    }
}

impl From<HedoneDevicePowerError> for RuleExecutionError {
    fn from(value: HedoneDevicePowerError) -> Self {
        Self::HedoneDevicePower(value)
    }
}

impl From<HedoneStartingChargeError> for RuleExecutionError {
    fn from(value: HedoneStartingChargeError) -> Self {
        Self::HedoneStartingCharge(value)
    }
}

impl From<ConduitError> for RuleExecutionError {
    fn from(value: ConduitError) -> Self {
        Self::Conduit(value)
    }
}

impl From<ContractError> for RuleExecutionError {
    fn from(value: ContractError) -> Self {
        Self::Contract(value)
    }
}

impl From<FieldCommandError> for RuleExecutionError {
    fn from(value: FieldCommandError) -> Self {
        Self::Field(value)
    }
}

impl From<FightProgressError> for RuleExecutionError {
    fn from(value: FightProgressError) -> Self {
        Self::FightProgress(value)
    }
}

impl From<crate::engine::manager::hedone_counter::HedoneCounterError> for RuleExecutionError {
    fn from(value: crate::engine::manager::hedone_counter::HedoneCounterError) -> Self {
        Self::HedoneCounter(value)
    }
}

impl From<crate::engine::manager::hedone_counter::HedoneCounterClearError> for RuleExecutionError {
    fn from(value: crate::engine::manager::hedone_counter::HedoneCounterClearError) -> Self {
        Self::HedoneCounterClear(value)
    }
}

impl From<crate::engine::manager::hedone_counter::HedoneDamageError> for RuleExecutionError {
    fn from(value: crate::engine::manager::hedone_counter::HedoneDamageError) -> Self {
        Self::HedoneDamage(value)
    }
}

impl From<FieldTransferError> for RuleExecutionError {
    fn from(value: FieldTransferError) -> Self {
        Self::FieldTransfer(value)
    }
}

impl From<MagicCircleLevelError> for RuleExecutionError {
    fn from(value: MagicCircleLevelError) -> Self {
        Self::MagicCircleLevel(value)
    }
}

impl From<FocusAllEntityBuffError> for RuleExecutionError {
    fn from(value: FocusAllEntityBuffError) -> Self {
        Self::FocusAllEntityBuff(value)
    }
}

impl From<ShellError> for RuleExecutionError {
    fn from(value: ShellError) -> Self {
        Self::Shell(value)
    }
}

impl From<CapacityError> for RuleExecutionError {
    fn from(value: CapacityError) -> Self {
        Self::RaspberryCapacity(value)
    }
}

impl From<SummonCommandError> for RuleExecutionError {
    fn from(value: SummonCommandError) -> Self {
        Self::Summon(value)
    }
}

impl From<UpgradeCommandError> for RuleExecutionError {
    fn from(value: UpgradeCommandError) -> Self {
        Self::Upgrade(value)
    }
}

impl From<crate::engine::manager::revive::ReviveError> for RuleExecutionError {
    fn from(value: crate::engine::manager::revive::ReviveError) -> Self {
        Self::Revive(value)
    }
}

#[cfg(test)]
pub(crate) fn execute_rule_op(
    managers: &mut BattleManagers,
    events: &mut EventBus,
    output: RuleOp,
) -> Result<RuleOutcome, RuleExecutionError> {
    execute_rule_op_with(
        managers,
        events,
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        output,
    )
}

#[inline(never)]
fn move_to_holder_commands(
    managers: &BattleManagers,
    grant: crate::engine::manager::buff::BuffGrant,
) -> Vec<crate::engine::manager::buff::BuffCommand> {
    use crate::engine::manager::buff::{BuffCommand, BuffRemove, BuffRemoveSelector};

    let mut commands = managers
        .entity
        .ordered_uids()
        .filter(|owner_uid| *owner_uid != grant.target_uid)
        .flat_map(|owner_uid| {
            managers
                .buff
                .active_for(owner_uid)
                .filter(|buff| {
                    buff.buff_id == Some(grant.buff_id) && buff.from_uid == Some(grant.source_uid)
                })
                .filter_map(|buff| buff.uid)
                .map(move |buff_uid| (owner_uid, buff_uid))
                .collect::<Vec<_>>()
        })
        .map(|(target_uid, buff_uid)| {
            BuffCommand::RemoveAfterTrigger(BuffRemove {
                origin: grant.origin,
                target_uid,
                selector: BuffRemoveSelector::Uid(buff_uid),
            })
        })
        .collect::<Vec<_>>();
    commands.push(BuffCommand::Grant(grant));
    commands
}

pub(crate) fn execute_rule_op_with(
    managers: &mut BattleManagers,
    events: &mut EventBus,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    output: RuleOp,
) -> Result<RuleOutcome, RuleExecutionError> {
    match output {
        RuleOp::Publish(event) => {
            events.push(event);
            Ok(RuleOutcome::PublishedEvent)
        }
        RuleOp::DeathSettlement(death) => Ok(RuleOutcome::DeathSettlement(death)),
        RuleOp::DeathEventGroupComplete(_) => {
            unreachable!("death event group completion is owned by the runtime drain")
        }
        RuleOp::SubscriberGroupComplete => {
            unreachable!("subscriber group completion is owned by the runtime drain")
        }
        RuleOp::TerminalSettlement => {
            unreachable!("terminal settlement is owned by the runtime drain")
        }
        RuleOp::Command(BattleCommand::Buff(command)) => {
            let changes = managers.execute_buff_rolled(command, determinism)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Buff(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::BuffMoveToHolder(grant)) => execute_rule_op_with(
            managers,
            events,
            determinism,
            RuleOp::Command(BattleCommand::BuffBatch(move_to_holder_commands(
                managers, grant,
            ))),
        ),
        RuleOp::Command(BattleCommand::BuffBatch(commands)) => {
            managers.buff.begin_transaction();
            let batch_result = (|| {
                let mut batch = Vec::with_capacity(commands.len());
                for command in commands {
                    batch.push(managers.execute_buff_rolled(command, determinism)?);
                }
                Ok::<_, RuleExecutionError>(batch)
            })();
            managers.buff.end_transaction();
            let batch = batch_result?;
            for changes in &batch {
                for event in changes.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::BuffBatch(batch))
        }
        RuleOp::Command(BattleCommand::MoxieFieldCredit(command)) => {
            managers.buff.credit_moxie_field(command);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::MoxieFieldSample(command)) => Ok(managers
            .buff
            .sample_moxie_field(command)
            .map_or(RuleOutcome::StateChanged, RuleOutcome::BuffActInfoMarker)),
        RuleOp::Command(BattleCommand::RippleAccrual(command)) => {
            let changes = command.commit(managers)?;
            for change in &changes {
                for event in change.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::BuffBatch(changes))
        }
        RuleOp::Command(BattleCommand::Hp(command)) => {
            let command = crate::engine::skill::buff_act::fixed_hurt::resolve_command(
                &managers.buff,
                &managers.hp,
                command,
            );
            let execution = managers.execute_rule_hp(command)?;
            for event in execution.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Hp(Box::new(execution)))
        }
        RuleOp::Command(BattleCommand::ReboundDamage(damage)) => {
            let Some(execution) = damage.settle(managers)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in execution.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Hp(Box::new(execution)))
        }
        RuleOp::Command(BattleCommand::HpBatch(commands)) => {
            let commands = commands
                .into_iter()
                .map(|command| {
                    crate::engine::skill::buff_act::fixed_hurt::resolve_command(
                        &managers.buff,
                        &managers.hp,
                        command,
                    )
                })
                .collect();
            let batch = managers.execute_rule_hp_batch(commands)?;
            for execution in &batch {
                for event in execution.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::HpBatch(batch))
        }
        RuleOp::Command(BattleCommand::LinkedDamage(mut hits)) => {
            for hit in &mut hits {
                for command in &mut hit.commands {
                    *command = crate::engine::skill::buff_act::fixed_hurt::resolve_command(
                        &managers.buff,
                        &managers.hp,
                        *command,
                    );
                }
            }
            let batch = managers.execute_linked_damage(hits)?;
            for execution in &batch {
                for event in execution.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::HpBatch(batch))
        }
        RuleOp::Command(BattleCommand::ImmediateReservePromotion(command)) => {
            managers
                .battle_rule
                .enable_immediate_reserve_promotion(command);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::MaxRound(command)) => managers
            .battle_rule
            .add_max_round(command)
            .map(RuleOutcome::EffectMarker)
            .map_or(Ok(RuleOutcome::StateChanged), Ok),
        RuleOp::Command(BattleCommand::Indicator(command)) => managers
            .execute_indicator(command)
            .map(RuleOutcome::EffectMarker)
            .map_or(Ok(RuleOutcome::StateChanged), Ok),
        RuleOp::Command(BattleCommand::IndicatorClear(command)) => managers
            .execute_indicator_clear(command)
            .map(RuleOutcome::EffectMarker)
            .map_or(Ok(RuleOutcome::StateChanged), Ok),
        RuleOp::NuoDiKaHit(hit) => Ok(RuleOutcome::NuoDiKaHit(hit)),
        RuleOp::Command(BattleCommand::Injury(command)) => {
            Ok(RuleOutcome::Injury(managers.injury.execute(command)))
        }
        RuleOp::Command(BattleCommand::HedoneCounter(command)) => {
            managers.hedone_counter.execute(command)?;
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::HedoneCounterClear(command)) => {
            crate::engine::manager::hedone_counter::clear(managers, command)?;
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::HedoneDamage(command)) => {
            let Some(execution) =
                crate::engine::manager::hedone_counter::damage(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in execution.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Hp(Box::new(execution)))
        }
        RuleOp::Command(BattleCommand::Revive(command)) => {
            let changes = crate::engine::manager::revive::execute(managers, command)?;
            if let Some(hp) = &changes.hp {
                for event in hp.events() {
                    events.push(event);
                }
            }
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::Revive(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Shield(command)) => {
            let changes = crate::engine::manager::shield::execute(managers, command)?;
            if let Some(buff) = &changes.buff {
                for event in buff.events() {
                    events.push(event);
                }
            }
            if let Some(hp) = &changes.hp {
                for event in hp.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::Shield(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::ExPoint(command)) => {
            let changes = managers.execute_ex_point_rolled(command, determinism)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::Command(BattleCommand::LowestExPoint(command)) => {
            let Some(changes) = managers.execute_lowest_ex_point(command)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::Command(BattleCommand::HitMoxieAward(award)) => {
            let settlement = ex_point_add_by_hit::execute(managers, award)?;
            for event in settlement.change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::HitMoxieAward(settlement))
        }
        RuleOp::Command(BattleCommand::BloodPoolCountAddExPoint(command)) => {
            let Some(settlement) = count_add_ex_point::execute(managers, command)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in settlement.change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::BloodPoolMoxie(settlement))
        }
        RuleOp::Command(BattleCommand::Eureka(command)) => {
            let changes = managers.execute_eureka(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Eureka(changes))
        }
        RuleOp::Command(BattleCommand::Gauge(command)) => {
            let change = managers.execute_gauge(command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Gauge(change))
        }
        RuleOp::Command(BattleCommand::StartRawGaugeBatch(id, commands)) => {
            let change = managers.start_raw_gauge_batch(id, commands)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::RawGaugeContribution)
        }
        RuleOp::Command(BattleCommand::ContinueRawGaugeBatch(id)) => {
            let change = managers.continue_raw_gauge_batch(id)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::RawGaugeContribution)
        }
        RuleOp::Command(BattleCommand::CommitRawGaugeBatch(id)) => Ok(RuleOutcome::RawGaugeBatch(
            managers.commit_raw_gauge_batch(id)?,
        )),
        RuleOp::Command(BattleCommand::BloodtitheSpend(command)) => {
            let Some(changes) =
                crate::engine::mechanic::bloodtithe::spend::execute(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in changes
                .gauge
                .events()
                .into_iter()
                .chain(changes.buff.events())
            {
                events.push(event);
            }
            Ok(RuleOutcome::BloodtitheSpend(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::ThresholdSkill(command)) => {
            let repeats = managers.advance_rule_progress(
                command.owner_uid,
                command.buff_uid,
                command.key,
                command.threshold,
                command.delta,
            );
            Ok(RuleOutcome::ThresholdSkills(
                (0..repeats).map(|_| command.invocation.clone()).collect(),
            ))
        }
        RuleOp::Command(BattleCommand::NuoDiKa(command)) => Ok(RuleOutcome::NuoDiKa(
            managers
                .nuo_di_ka
                .execute(command)
                .map_err(RuleExecutionError::NuoDiKa)?,
        )),
        RuleOp::Command(BattleCommand::Emitter(command)) => {
            Ok(RuleOutcome::Emitter(managers.execute_emitter(command)))
        }
        RuleOp::Command(BattleCommand::ClearReserves(command)) => Ok(managers
            .entity
            .clear_reserves(command)?
            .map_or(RuleOutcome::StateChanged, RuleOutcome::ReservesCleared)),
        RuleOp::Command(BattleCommand::Entity(command)) => {
            let changes = managers.execute_entity(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Entity(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::MoveFront(command)) => Ok(RuleOutcome::MoveFront(
            managers.execute_move_front(command)?,
        )),
        RuleOp::Command(BattleCommand::MonsterChange(command)) => {
            let changes = crate::engine::mechanic::monster_change::execute(managers, command)?;
            for event in changes.entity.events() {
                events.push(event);
            }
            Ok(RuleOutcome::MonsterChange(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::EntitySkill(command)) => {
            managers.execute_entity_skill(command)?;
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::ActionHandSettlement { origin } => {
            let composition = managers.execute_card(
                crate::engine::manager::card::CardCommand::ComposeAdjacent { origin },
            )?;
            for event in composition.events() {
                events.push(event);
            }
            let reward_owners = composition
                .composed_owners
                .iter()
                .copied()
                .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(*owner_uid))
                .fold(Vec::<(i64, i32)>::new(), |mut rewards, owner_uid| {
                    if let Some((_, delta)) = rewards.iter_mut().find(|(uid, _)| *uid == owner_uid)
                    {
                        *delta = delta.saturating_add(1);
                    } else {
                        rewards.push((owner_uid, 1));
                    }
                    rewards
                });
            let mut rewards = Vec::with_capacity(reward_owners.len());
            for (owner_uid, delta) in reward_owners {
                let changes = managers.execute_ex_point_rolled(
                    crate::engine::manager::ex_point::ExPointCommand::Change(
                        crate::engine::manager::ex_point::ExPointChange {
                            origin,
                            source_uid: owner_uid,
                            target_uid: owner_uid,
                            delta,
                            config_effect: 0,
                            effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange
                                as i32,
                        },
                    ),
                    determinism,
                )?;
                for event in changes.events() {
                    events.push(event);
                }
                rewards.push(changes);
            }
            Ok(RuleOutcome::ActionHandSettlement(Box::new(
                ActionHandSettlement {
                    composition,
                    rewards,
                },
            )))
        }
        RuleOp::Command(BattleCommand::Card(command)) => {
            let changes = managers.execute_card(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Card(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::BuffPrecast(command)) => {
            let Some(changes) = crate::engine::mechanic::buff_precast::execute(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in changes
                .buff
                .events()
                .into_iter()
                .chain(changes.card.events())
            {
                events.push(event);
            }
            Ok(RuleOutcome::BuffPrecast(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::HedoneDevicePower(command)) => {
            let change = crate::engine::mechanic::hedone_device_power::execute(managers, command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Conduit(change))
        }
        RuleOp::Command(BattleCommand::HedoneStartingCharge(command)) => {
            let changes =
                crate::engine::mechanic::hedone_starting_charge::execute(managers, command)?;
            for event in changes
                .card
                .events()
                .into_iter()
                .chain(changes.buff.events())
            {
                events.push(event);
            }
            Ok(RuleOutcome::HedoneStartingCharge(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Conduit(command)) => {
            let change = managers.conduit.execute(command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Conduit(change))
        }
        RuleOp::Command(BattleCommand::Contract(command)) => {
            Ok(RuleOutcome::Contract(managers.contract.execute(command)?))
        }
        RuleOp::Command(BattleCommand::Field(command)) => {
            let change = managers.execute_field(command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Field(change))
        }
        RuleOp::Command(BattleCommand::FightProgress(command)) => Ok(RuleOutcome::FightProgress(
            managers.fight_progress.initialize(command)?,
        )),
        RuleOp::Command(BattleCommand::LegacyProgressInit(command)) => Ok(
            RuleOutcome::FightProgress(managers.fight_progress.initialize_legacy(command)?),
        ),
        RuleOp::Command(BattleCommand::FightProgressValue(command)) => Ok(managers
            .fight_progress
            .change_value(command)?
            .map(RuleOutcome::FightProgressValue)
            .unwrap_or(RuleOutcome::StateChanged)),
        RuleOp::Command(BattleCommand::LegacyProgressBloodtithe(command)) => Ok(
            crate::engine::mechanic::bloodtithe::progress::settle(managers, command)?
                .map_or(RuleOutcome::StateChanged, RuleOutcome::LegacyProgressDelta),
        ),
        RuleOp::Command(BattleCommand::LegacyProgressAdd(command)) => Ok(managers
            .fight_progress
            .add_legacy(command)?
            .map_or(RuleOutcome::StateChanged, RuleOutcome::LegacyProgressDelta)),
        RuleOp::Command(BattleCommand::LegacyProgressClear(_)) => Ok(managers
            .fight_progress
            .clear_legacy()?
            .map_or(RuleOutcome::StateChanged, RuleOutcome::LegacyProgressDelta)),
        RuleOp::Command(BattleCommand::FieldTransfer(command)) => {
            let changes = crate::engine::mechanic::field_transfer::execute(managers, command)?;
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in changes.field.events() {
                events.push(event);
            }
            events.push(BattleEvent::FieldTransferred {
                team: changes.field.team,
                amount: changes.field.applied_delta,
            });
            Ok(RuleOutcome::FieldTransfer(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::MagicCircleLevel(command)) => {
            let changes = crate::engine::mechanic::magic_circle_level::execute(managers, command)?;
            for buff in &changes.removed_buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in changes.removed_field.events() {
                events.push(event);
            }
            for buff in &changes.added_buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in changes.added_field.events() {
                events.push(event);
            }
            Ok(RuleOutcome::MagicCircleLevel(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::FocusAllEntityBuff(command)) => {
            let Some(changes) =
                crate::engine::mechanic::focus_all_entity_buff::execute(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::FocusAllEntityBuff(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Shell(command)) => {
            let changes = crate::engine::mechanic::shell::execute(managers, command)?;
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in crate::engine::mechanic::shell::events(&changes) {
                events.push(event);
            }
            Ok(RuleOutcome::Shell(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::RaspberryCapacity(command)) => {
            let Some(result) =
                crate::engine::skill::buff_act::raspberry::settle_capacity(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            if let CapacityResult::Applied(changes) = &result {
                for event in changes.buff.events() {
                    events.push(event);
                }
                for event in changes.hp.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::RaspberryCapacity(Box::new(result)))
        }
        RuleOp::Command(BattleCommand::RaspberryAddCount(command)) => {
            let Some(changes) =
                crate::engine::skill::buff_act::raspberry::execute_add_count(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            if let CapacityResult::Applied(applied) = &changes {
                if let Some(change) = applied.ex_point {
                    for event in change.events() {
                        events.push(event);
                    }
                }
                for event in applied.buff.events() {
                    events.push(event);
                }
                for event in applied.hp.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::RaspberryCapacity(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Summon(command)) => {
            let changes = managers.execute_summon(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Summon(changes))
        }
        RuleOp::Command(BattleCommand::Upgrade(command)) => {
            let change = managers.execute_upgrade(command)?;
            Ok(RuleOutcome::Upgrade(change))
        }
        RuleOp::Command(BattleCommand::ToughnessRecover(command)) => Ok(managers
            .toughness
            .recover(command)
            .map(RuleOutcome::ToughnessRecovered)
            .unwrap_or(RuleOutcome::StateChanged)),
        RuleOp::Command(BattleCommand::ToughnessRecord(command)) => {
            managers.toughness.record_broken_damage(command);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Skill(_) => Err(RuleExecutionError::UnexpectedSkill),
        RuleOp::DebitUltimate { action, cost } => {
            let changes =
                moxie_payment::pay(managers, events, action.source_uid, action.skill_id, cost)?;
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::PayDelegatedUltimate { action, cost, .. } => {
            let changes = moxie_payment::pay(
                managers,
                events,
                action.source_uid,
                action.skill_id,
                ExPointCommand::Change(cost),
            )?;
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::PaySkillAction { action, cost } => {
            let changes =
                moxie_payment::pay(managers, events, action.source_uid, action.skill_id, cost)?;
            managers
                .hp
                .capture_action_start(action.source_uid, action.skill_id);
            Ok(RuleOutcome::ActionCostPaid(changes))
        }
        RuleOp::PaidSkillStarted(lifecycle) => {
            let crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action) = &lifecycle
            else {
                return Err(RuleExecutionError::UnexpectedSkill);
            };
            events.push(crate::engine::event::payload::BattleEvent::SkillAction(
                action.clone(),
            ));
            Ok(RuleOutcome::PaidSkillStarted(lifecycle))
        }
        RuleOp::BeginSkillAction { lifecycle, cost } => {
            let crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action) = &lifecycle
            else {
                return Err(RuleExecutionError::UnexpectedSkill);
            };
            let changes =
                moxie_payment::pay(managers, events, action.source_uid, action.skill_id, cost)?;
            managers
                .hp
                .capture_action_start(action.source_uid, action.skill_id);
            events.push(crate::engine::event::payload::BattleEvent::SkillAction(
                action.clone(),
            ));
            Ok(RuleOutcome::SkillActionStarted {
                lifecycle,
                cost: changes,
            })
        }
        RuleOp::SkillLifecycle(lifecycle) => {
            match &lifecycle {
                crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action) => {
                    if action.phase == crate::engine::skill::action::SkillPhase::Immediate {
                        managers
                            .hp
                            .capture_action_start(action.source_uid, action.skill_id);
                    }
                    events.push(crate::engine::event::payload::BattleEvent::SkillAction(
                        action.clone(),
                    ));
                }
                crate::engine::skill::action::SkillLifecycle::ActionCompleted(action) => {
                    events.push(crate::engine::event::payload::BattleEvent::AllyAction(
                        action.clone(),
                    ));
                }
                crate::engine::skill::action::SkillLifecycle::EmitterAttackStarted(_)
                | crate::engine::skill::action::SkillLifecycle::EmitterSkillEnded { .. } => {}
            }
            Ok(RuleOutcome::SkillLifecycle(lifecycle))
        }
        RuleOp::BuffFeatureMarker {
            target_uid,
            effect_type,
            effect_num,
            buff_act_id,
        } => Ok(RuleOutcome::BuffFeatureMarker(
            crate::engine::manager::buff::BuffMarkerResult {
                target_uid,
                effect_type,
                effect_num,
                buff_act_id,
            },
        )),
        RuleOp::EffectMarker {
            target_uid,
            effect_type,
            effect_num,
            effect_num1,
            config_effect,
            reserve_id,
            reserve_str,
        } => Ok(RuleOutcome::EffectMarker(
            crate::engine::skill::rule::output::EffectMarker {
                target_uid,
                effect_type,
                effect_num,
                effect_num1,
                config_effect,
                reserve_id,
                reserve_str,
            },
        )),
        RuleOp::CopyPreview { target_uid } => Ok(RuleOutcome::CopyPreview { target_uid }),
        RuleOp::SceneChange { scene_id } => Ok(RuleOutcome::SceneChange { scene_id }),
        RuleOp::BuffActTrigger(trigger) => Ok(RuleOutcome::BuffActTrigger(trigger)),
        RuleOp::BuffActInfoMarker(marker) => Ok(RuleOutcome::BuffActInfoMarker(marker)),
        RuleOp::MarkBuffActFired {
            owner_uid,
            buff_uid,
            key,
        } => {
            managers.mark_buff_act_fired(owner_uid, buff_uid, key);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::ModifyActiveSkillTargets { additional_count } => {
            Ok(RuleOutcome::ActiveSkillTargetsModified(additional_count))
        }
        RuleOp::ImmediateReservePromotion => {
            unreachable!("reserve promotion is owned by the action drain")
        }
        RuleOp::ExpandActiveSkillTargets { .. } => {
            unreachable!("conditional target expansion is owned by the skill drain")
        }
        RuleOp::FreezeActiveSkillRates => unreachable!("rate freezing is owned by the skill drain"),
        RuleOp::ApplyOpeningMight { .. } => Err(RuleExecutionError::UnexpectedSkill),
    }
}

#[cfg(test)]
mod tests;
