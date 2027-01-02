#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventKind {
    EnterFight,
    EntityEntered,
    ReserveEntry,
    WaveEntry,
    DefenderReservePromoted,
    EntityTransformed,
    EntityDied,
    BattleTerminalCommitted,
    RoundStart,
    RoundStartCard,
    AfterRoundStart,
    BuffAdded,
    BuffChanged,
    TeamBuffLayersSettled,
    BuffStateChanged,
    BuffRemoved,
    BuffRejected,
    BuffFeatureTriggered,
    HpLost,
    DamageShared,
    HpHealed,
    HealResolved,
    ToughnessBroken,
    TargetAttacked,
    AttackAvoided,
    ExPointChanged,
    UltimateMoxiePaid,
    EurekaChanged,
    ConduitActivated,
    BloodtitheChanged,
    HeatScaleChanged,
    GaugeChanged,
    IndicatorAdded,
    CardChanged,
    SovereignCardCreated,
    SovereignUnlock,
    FieldChanged,
    FieldTransferred,
    SummonChanged,
    ShellDeployed,
    ShellRetrieved,
    DamageCalculation,
    SkillEffectStarted,
    SkillEffectsPrepared,
    SkillAction,
    NoActionRound,
    SkillCast,
    ActionQueueSubmitted,
    ActionQueueCommitted,
    EmptyActionAreaResolving,
    PlayerActionsResolved,
    PostActionRefill,
    PostActionCardsDealt,
    // After the attacker's round-end deal and deck count, before the defender round start.
    RoundEndAfterDeal,
    BeAttacked,
    BeAttackedDefense,
    AllyAction,
    ImpromptuResolved,
    DefenderActionPhaseStart,
    SmallRoundEnd,
    RoundEnd,
    ExPointOverflow,
    RoundEndEntitySettlement,
    RoundEndFinalSettlement,
    // After side-owned final-settlement buffs expire, before entity-owned buffs advance.
    RoundEndAfterSideFinalExpiry,
    // After the final settlement's buff durations advance.
    RoundEndAfterFinalSettlement,
    RoundEndAfterSettlement,
    RoundEndPostSettlement,
    RoundEndAfterOwnerSettlement,
    Riposte,
    QteRoundEnter,
    QteRoundExit,
    PositionChanged,
}

impl EventKind {
    pub fn is_entry(self) -> bool {
        matches!(
            self,
            Self::EntityEntered | Self::ReserveEntry | Self::WaveEntry
        )
    }

    pub fn is_round_end(self) -> bool {
        matches!(
            self,
            Self::SmallRoundEnd
                | Self::RoundEnd
                | Self::RoundEndAfterDeal
                | Self::RoundEndEntitySettlement
                | Self::RoundEndFinalSettlement
                | Self::RoundEndAfterSideFinalExpiry
                | Self::RoundEndAfterFinalSettlement
                | Self::RoundEndAfterSettlement
                | Self::RoundEndPostSettlement
                | Self::RoundEndAfterOwnerSettlement
        )
    }
}
