use crate::engine::{
    entity::attr::AttrId,
    manager::{
        buff::{BuffCommand, BuffConsume},
        card::CardCommand,
        clue::ClueCommand,
        conduit::ConduitCommand,
        contract::ContractCommand,
        emitter::EmitterCommand,
        entity::EntityCommand,
        entity::EntitySkillCommand,
        entity::position::{MoveBackCommand, MoveFrontCommand},
        eureka::EurekaCommand,
        ex_point::{ExPointCommand, LowestExPointChange},
        field::FieldCommand,
        fight_progress::{
            FightProgressCommand, FightProgressValueCommand, LegacyProgressAdd,
            LegacyProgressClear, LegacyProgressInit,
        },
        gauge::{GaugeBatchId, GaugeCommand},
        hedone_counter::{HedoneCounterClearCommand, HedoneCounterCommand, HedoneDamageCommand},
        hp::{HpCommand, LinkedHit, PendingDeath},
        indicator::{IndicatorClearCommand, IndicatorCommand},
        injury::InjuryCommand,
        qte::QteCommand,
        revive::ReviveCommand,
        shield::ShieldCommand,
        summon::SummonCommand,
        toughness::{ToughnessRecord, ToughnessRecover},
        upgrade::UpgradeCommand,
    },
    mechanic::{
        assist_boss_change::AssistBossChangeCommand, buff_precast::BuffPrecastCommand,
        field_transfer::FieldTransferCommand, focus_all_entity_buff::FocusAllEntityBuffCommand,
        hedone_device_power::HedoneDevicePowerCommand,
        hedone_starting_charge::HedoneStartingChargeCommand,
        magic_circle_level::MagicCircleLevelCommand, monster_change::MonsterChangeCommand,
        nuo_di_ka::NuoDiKaCommand, shell::ShellCommand,
    },
    skill::action::{SkillInvocation, SkillLifecycle, SkillRequest},
    skill::buff_act::{
        blood_pool::count_add_ex_point::BloodPoolCountAddExPointCommand,
        ex_point_add_by_hit::HitMoxieAward,
        raspberry::{AddCountCommand, CapacityCommand, FeastGrantCommand},
    },
};

#[derive(Debug, Clone, PartialEq)]
pub struct ThresholdSkillCommand {
    pub owner_uid: i64,
    pub buff_uid: i64,
    pub key: crate::engine::skill::rule::DefinitionKey,
    pub threshold: i32,
    pub delta: i32,
    pub invocation: SkillInvocation,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EffectMarker {
    pub target_uid: i64,
    pub effect_type: i32,
    pub effect_num: i32,
    pub effect_num1: Option<i32>,
    pub config_effect: i32,
    pub buff_act_id: Option<i32>,
    pub reserve_id: Option<i64>,
    pub reserve_str: Option<String>,
}

impl EffectMarker {
    pub const fn new(
        target_uid: i64,
        effect_type: i32,
        effect_num: i32,
        config_effect: i32,
    ) -> Self {
        Self {
            target_uid,
            effect_type,
            effect_num,
            effect_num1: None,
            config_effect,
            buff_act_id: None,
            reserve_id: None,
            reserve_str: None,
        }
    }

    pub const fn with_effect_num1(mut self, effect_num1: i32) -> Self {
        self.effect_num1 = Some(effect_num1);
        self
    }

    pub const fn with_buff_act_id(mut self, buff_act_id: i32) -> Self {
        self.buff_act_id = Some(buff_act_id);
        self
    }

    pub const fn with_reserve_id(mut self, reserve_id: i64) -> Self {
        self.reserve_id = Some(reserve_id);
        self
    }

    pub fn with_reserve_str(mut self, reserve_str: impl Into<String>) -> Self {
        self.reserve_str = Some(reserve_str.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CastLocalDamageDeactivation {
    pub remove: crate::engine::manager::buff::BuffRemove,
    pub owner_uid: i64,
    pub source_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LinkedDamageWithDeactivation {
    pub hits: Vec<LinkedHit>,
    pub deactivate: CastLocalDamageDeactivation,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BattleCommand {
    Buff(BuffCommand),
    BuffBatch(Vec<BuffCommand>),
    RippleAccrual(crate::engine::skill::buff_act::ripple_accrual::Accrue),
    MoxieFieldCredit(crate::engine::manager::buff::moxie_field::Credit),
    MoxieFieldSample(crate::engine::manager::buff::moxie_field::Sample),
    BuffMoveToHolder(crate::engine::manager::buff::BuffGrant),
    Hp(HpCommand),
    MissingHpHeal(crate::engine::damage::handler::MissingHpHeal),
    HpBatch(Vec<HpCommand>),
    ReboundDamage(crate::engine::skill::buff_act::rebound::ReflectedDamage),
    LinkedDamage(Vec<LinkedHit>),
    LinkedDamageWithDeactivation(LinkedDamageWithDeactivation),
    ImmediateReservePromotion(
        crate::engine::manager::battle_rule::ImmediateReservePromotionCommand,
    ),
    MaxRound(crate::engine::manager::battle_rule::MaxRoundCommand),
    Indicator(IndicatorCommand),
    IndicatorClear(IndicatorClearCommand),
    Injury(InjuryCommand),
    ActionInjuryAccrual(crate::engine::skill::buff_act::fix_attr_by_teammate_injury_count::Accrue),
    Revive(ReviveCommand),
    Shield(ShieldCommand),
    ExPoint(ExPointCommand),
    LowestExPoint(LowestExPointChange),
    Eureka(EurekaCommand),
    AssistCooldown(crate::engine::manager::assist_cooldown::AssistCooldownCommand),
    Gauge(GaugeCommand),
    HedoneCounter(HedoneCounterCommand),
    HedoneCounterClear(HedoneCounterClearCommand),
    HedoneDamage(HedoneDamageCommand),
    StartRawGaugeBatch(GaugeBatchId, Vec<GaugeCommand>),
    ContinueRawGaugeBatch(GaugeBatchId),
    CommitRawGaugeBatch(GaugeBatchId),
    Emitter(EmitterCommand),
    ClearReserves(crate::engine::fight::reserve::ClearReserves),
    Entity(EntityCommand),
    MoveFront(MoveFrontCommand),
    MoveBack(MoveBackCommand),
    MonsterChange(MonsterChangeCommand),
    MonsterChangeCleanup(crate::engine::mechanic::monster_change::MonsterChangeCleanup),
    EntitySkill(EntitySkillCommand),
    Card(CardCommand),
    GrantClothPower {
        origin: super::CommandOrigin,
        amount: i32,
    },
    IncreaseClothPowerCap {
        origin: super::CommandOrigin,
        amount: i32,
    },
    BuffPrecast(BuffPrecastCommand),
    HedoneDevicePower(HedoneDevicePowerCommand),
    HedoneStartingCharge(HedoneStartingChargeCommand),
    Conduit(ConduitCommand),
    Contract(ContractCommand),
    Qte(QteCommand),
    Clue(ClueCommand),
    Field(FieldCommand),
    ArrayEntry {
        target_uid: i64,
    },
    FightProgress(FightProgressCommand),
    LegacyProgressInit(LegacyProgressInit),
    LegacyProgressAdd(LegacyProgressAdd),
    LegacyProgressClear(LegacyProgressClear),
    LegacyProgressBloodtithe(crate::engine::mechanic::bloodtithe::progress::Gain),
    FightProgressValue(FightProgressValueCommand),
    FieldTransfer(FieldTransferCommand),
    MagicCircleLevel(MagicCircleLevelCommand),
    FocusAllEntityBuff(FocusAllEntityBuffCommand),
    Shell(ShellCommand),
    AssistBossChange(AssistBossChangeCommand),
    NuoDiKa(NuoDiKaCommand),
    RaspberryCapacity(CapacityCommand),
    RaspberryAddCount(AddCountCommand),
    RaspberryFeastGrant(FeastGrantCommand),
    BloodPoolCountAddExPoint(BloodPoolCountAddExPointCommand),
    HitMoxieAward(HitMoxieAward),
    Summon(SummonCommand),
    Upgrade(UpgradeCommand),
    ToughnessRecover(ToughnessRecover),
    ToughnessRecord(ToughnessRecord),
    ThresholdSkill(Box<ThresholdSkillCommand>),
    BloodtitheSpend(crate::engine::mechanic::bloodtithe::spend::SpendCommand),
    FireBattleTrigger(crate::engine::manager::battle_trigger::FireBattleTriggerCommand),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeathEventGroup {
    BatchCards(PendingDeath),
    SharedHitCards(PendingDeath),
}

impl DeathEventGroup {
    pub(crate) fn death(self) -> PendingDeath {
        match self {
            Self::BatchCards(death) | Self::SharedHitCards(death) => death,
        }
    }
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum RuleOp {
    Command(BattleCommand),
    Publish(crate::engine::event::payload::BattleEvent),
    Skill(SkillInvocation),
    ConvertAndUse {
        owner_uid: i64,
    },
    ScheduledDot(Box<crate::engine::skill::behavior::periodic::ScheduledDotOp>),
    RepeatPoison(Box<crate::engine::skill::buff_act::repeat_poison::RepeatPoisonOp>),
    HeatScaleUseSkill(Box<crate::engine::skill::subscriber::BuffActSubscriber>),
    SkillLifecycle(SkillLifecycle),
    ActionHandSettlement {
        origin: crate::engine::skill::rule::CommandOrigin,
    },
    ImmediateReservePromotion,
    CompleteCombatantSummons(Vec<i64>),
    DeathSettlement(crate::engine::manager::hp::PendingDeath),
    DeathEventGroupComplete(DeathEventGroup),
    SubscriberGroupComplete,
    TerminalSettlement,
    BeginSkillAction {
        lifecycle: SkillLifecycle,
        cost: ExPointCommand,
    },
    PaySkillAction {
        action: SkillRequest,
        cost: ExPointCommand,
    },
    DebitUltimate {
        action: SkillRequest,
        cost: ExPointCommand,
    },
    PayDelegatedUltimate {
        action: SkillRequest,
        cost: crate::engine::manager::ex_point::ExPointChange,
        refund_cap: i32,
    },
    PaidSkillStarted(SkillLifecycle),
    BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult),
    EffectMarker(EffectMarker),
    CopyPreview {
        target_uid: i64,
    },
    SceneChange {
        scene_id: i32,
    },
    BuffActTrigger(crate::engine::manager::buff::BuffActTriggerResult),
    BuffActInfoMarker(crate::engine::manager::buff::BuffActInfoMarkerResult),
    MarkBuffActFired {
        owner_uid: i64,
        buff_uid: i64,
        key: crate::engine::skill::rule::DefinitionKey,
    },
    ModifyActiveSkillTargets {
        additional_count: i32,
    },
    ExpandActiveSkillTargets {
        additional_count: i32,
        consume: Option<BuffConsume>,
    },
    FreezeActiveSkillRates,
    ApplyOpeningMight {
        action: SkillRequest,
        attribute: AttrId,
        delta: i32,
    },
    ApplyActionStartAttackAttribute {
        owner_skill_id: i32,
        args: [i32; 4],
        action: SkillRequest,
        attribute: AttrId,
        delta: i32,
    },
    NuoDiKaHit(crate::engine::mechanic::nuo_di_ka::NuoDiKaHit),
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        manager::buff::{BuffGrant, CommandOrigin},
        skill::action::SkillRequest,
        skill::rule::{DefinitionKey, RuleDomain},
    };

    #[test]
    fn buff_command_keeps_exact_rule_origin() {
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(20001, "AddBuff"),
        };
        let op = RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: -1,
            buff_id: 20,
            amount: Some(2),
            occurrences: 1,
            child_uid_reservations: 0,
        })));

        assert!(matches!(
            op,
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))
                if grant.origin == origin
        ));
    }

    #[test]
    fn skill_output_is_not_a_state_command() {
        assert!(matches!(
            RuleOp::Skill(
                SkillRequest {
                    source_uid: 10,
                    skill_id: 20,
                }
                .into(),
            ),
            RuleOp::Skill(_)
        ));
    }

    #[test]
    fn effect_marker_defaults_optional_fields_and_applies_builders() {
        let marker = EffectMarker::new(10, 42, 7, 100);
        assert_eq!(marker.target_uid, 10);
        assert_eq!(marker.effect_type, 42);
        assert_eq!(marker.effect_num, 7);
        assert_eq!(marker.config_effect, 100);
        assert_eq!(marker.effect_num1, None);
        assert_eq!(marker.reserve_id, None);
        assert_eq!(marker.reserve_str, None);

        let populated = marker
            .with_effect_num1(2)
            .with_reserve_id(-1)
            .with_reserve_str("extra");
        assert_eq!(populated.effect_num1, Some(2));
        assert_eq!(populated.reserve_id, Some(-1));
        assert_eq!(populated.reserve_str.as_deref(), Some("extra"));
        assert_eq!(EffectMarker::default().target_uid, 0);
    }
}
