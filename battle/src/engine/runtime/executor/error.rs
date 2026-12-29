use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RuleExecutionError {
    Buff(BuffCommandError),
    Hp(crate::engine::manager::hp::HpCommandError),
    Shield(ShieldCommandError),
    ExPoint(ExPointCommandError),
    Eureka(EurekaCommandError),
    Entity(EntityCommandError),
    MoveFront(MoveFrontError),
    MoveBack(MoveBackError),
    MonsterChange(MonsterChangeError),
    AssistBossChange(crate::engine::mechanic::assist_boss_change::AssistBossChangeError),
    Gauge(GaugeCommandError),
    BloodtitheSpend(crate::engine::mechanic::bloodtithe::spend::SpendError),
    NuoDiKa(crate::engine::mechanic::nuo_di_ka::NuoDiKaError),
    Card(CardCommandError),
    MissingClothPower,
    BuffPrecast(BuffPrecastError),
    HedoneDevicePower(HedoneDevicePowerError),
    HedoneStartingCharge(HedoneStartingChargeError),
    Conduit(ConduitError),
    Contract(ContractError),
    Qte(QteError),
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

impl From<MoveBackError> for RuleExecutionError {
    fn from(value: MoveBackError) -> Self {
        Self::MoveBack(value)
    }
}

impl From<MonsterChangeError> for RuleExecutionError {
    fn from(value: MonsterChangeError) -> Self {
        Self::MonsterChange(value)
    }
}

impl From<crate::engine::mechanic::assist_boss_change::AssistBossChangeError>
    for RuleExecutionError
{
    fn from(value: crate::engine::mechanic::assist_boss_change::AssistBossChangeError) -> Self {
        Self::AssistBossChange(value)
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

impl From<QteError> for RuleExecutionError {
    fn from(value: QteError) -> Self {
        Self::Qte(value)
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
