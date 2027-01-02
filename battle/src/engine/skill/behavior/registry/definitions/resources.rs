use crate::engine::event::kind::EventKind;
use crate::engine::skill::{
    action::SkillPhase,
    behavior::registry::{ConditionRouteOverride, arguments},
    condition::registry::SKILL_KILL_COUNT,
    rule::{DefinitionKey, SetupStage, route::ConditionTrigger},
};

behavior_definitions! {
    RESOURCES;
    [20002] "AddExPoint" => crate::engine::skill::behavior::resource::Handler, AddExPoint, AfterDamage, aggregated_destination, @flags[DefersSelfOverflowStorage], arguments::at_least_one;
    [100004] "AddAdrenalineExPoint" => crate::engine::skill::behavior::resource::Handler, AddAdrenalineExPoint, AfterDamage, destination, crate::engine::skill::behavior::resource::supports_ex_point_gain;
    [100014] "EzioAddSynchronization" => crate::engine::skill::behavior::resource::Handler, AddSynchronization, AfterDamage, destination, @route(ConditionRouteOverride::CausingFrame(&[SKILL_KILL_COUNT, DefinitionKey::new(301, "None")])), crate::engine::skill::behavior::resource::supports_ex_point_gain;
    [30001] "DelExPoint" => crate::engine::skill::behavior::resource::Handler, DelExPoint, AfterDamage, destination, crate::engine::skill::behavior::resource::supports_ex_point_loss;
    [30007] "DelExPoint" => crate::engine::skill::behavior::resource::Handler, DelExPoint, AfterDamage, destination;
    [30013] "DelExPointNotImmunity" => crate::engine::skill::behavior::resource::Handler, DelExPointNotImmunity, AfterDamage, destination;
    [30002] "AbsorbExPoint" => crate::engine::skill::behavior::resource::Handler, AbsorbExPoint, Immediate, destination, crate::engine::skill::behavior::resource::supports_ex_point_absorption;
    [30011] "AbsorbExPoint" => crate::engine::skill::behavior::resource::Handler, AbsorbExPoint, Immediate, destination, crate::engine::skill::behavior::resource::supports_ex_point_absorption;
    [20011] "AverageLife" => crate::engine::skill::behavior::resource::Handler, AverageLife, Immediate, destination, crate::engine::skill::behavior::resource::supports_average_life;
    [50017 as CHANGE_POWER_KEY] "ChangePower" => crate::engine::skill::behavior::resource::Handler, ChangePower, Immediate, destination, @route(ConditionRouteOverride::Triggers(&[
        ConditionTrigger { key: DefinitionKey::new(19201, "HasBuffId"), event: EventKind::SkillEffectStarted, phase: Some(SkillPhase::Immediate) },
    ])), crate::engine::skill::behavior::resource::supports_power_change;
    [50037] "ChangePower" => crate::engine::skill::behavior::resource::Handler, ChangePower, Immediate, destination;
    [60144] "RecoverPower" => crate::engine::skill::behavior::resource::Handler, RecoverPower, Immediate, destination, crate::engine::skill::behavior::resource::supports_recover_power;
    [60125] "RecoverPowerAndDelCardsUseSkill" => crate::engine::skill::behavior::resource::Handler, RecoverPowerAndDelCardsUseSkill, Immediate, destination, crate::engine::skill::behavior::resource::supports_recover_power_and_cast_cards;
    [60187] "AddPowerByCritCount" => crate::engine::skill::behavior::resource::Handler, AddPowerByCritCount, Immediate, destination, crate::engine::skill::behavior::resource::supports_power_by_critical_count;
    [60115] "TotalSkillRankToPower" => crate::engine::skill::behavior::resource::Handler, TotalSkillRankToPower, Immediate, destination, crate::engine::skill::behavior::resource::supports_total_skill_rank_power;
    [60152] "AddEmitterEnergy" => crate::engine::skill::behavior::resource::Handler, AddEmitterEnergy, Immediate, destination, crate::engine::skill::behavior::resource::supports_emitter_energy;
    [60217] "CardRoundHighestEnergyToEmitter" => crate::engine::skill::behavior::highest_energy::Handler, CardRoundHighestEnergyToEmitter, AfterDamage, destination, arguments::none;
    [60153] "AddTeamEnergy" => crate::engine::skill::behavior::resource::Handler, AddTeamEnergy, Immediate, setup_parent_destination, crate::engine::skill::behavior::resource::supports_team_energy;
    [60264] "PerTypeBuffAddEnergyToTeam" => crate::engine::skill::behavior::resource::Handler, PerTypeBuffAddEnergyToTeam, Immediate, setup_parent_destination, crate::engine::skill::behavior::resource::supports_per_type_buff_energy;
    [60266] "PerTypeBuffAddEnergyToEmitter" => crate::engine::skill::behavior::resource::Handler, PerTypeBuffAddEnergyToEmitter, Immediate, destination, crate::engine::skill::behavior::resource::supports_per_type_buff_emitter_energy;
    [60154] "AddRedOrBlueCount" => crate::engine::skill::behavior::resource::Handler, AddRedOrBlueCount, Immediate, destination, crate::engine::skill::behavior::resource::supports_red_or_blue_count;
    [60298] "AddMeiLeiErCharge" => crate::engine::skill::behavior::resource::Handler, AddBuffOwnedCharge, Immediate, destination, crate::engine::skill::behavior::resource::supports_buff_owned_charge;
    [60305] "ConsumeBuffMeiLeiEr" => crate::engine::skill::behavior::resource::Handler, ConsumeBuffIntoChargeAndRewards, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(19201, "HasBuffId"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) }), crate::engine::skill::behavior::resource::supports_consume_buff_into_charge_and_rewards;
    [60291 as ADD_DEVICE_POWER_KEY] "AddDevicePower" => crate::engine::skill::behavior::resource::Handler, AddConduitPower, Immediate, destination, crate::engine::skill::behavior::resource::supports_conduit_power;
    [60292] "AddDeviceExPoint" => crate::engine::skill::behavior::resource::harmonization::Handler, AddConduitExPoint, Immediate, trigger_owned_destination, crate::engine::skill::behavior::resource::supports_ex_point_gain;
    [60293 as SET_DEVICE_SKILL_INDEX_KEY] "SetDeviceSkillIndex" => crate::engine::skill::behavior::resource::Handler, SetConduitSkillGroup, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(19210, "HasBuffId"), event: EventKind::SkillAction, phase: Some(SkillPhase::AfterHit) }), crate::engine::skill::behavior::resource::supports_conduit_skill_group;
    [60294] "StopDeviceSkill" => crate::engine::skill::behavior::resource::Handler, StopConduitSkill, Immediate, destination, arguments::none;
    [60308] "ConsumeBuffResetDevice" => crate::engine::skill::behavior::resource::Handler, ConsumeBuffResetDevice, Immediate, ally_action_owner_destination, crate::engine::skill::behavior::resource::supports_consume_buff_reset_device;
    [60297] "AddDeviceCounter" => crate::engine::skill::behavior::resource::Handler, AddConduitCounter, Immediate, causing_event_destination, crate::engine::skill::behavior::resource::supports_conduit_counter;
    [100034] "StopDeviceSkill" => crate::engine::skill::behavior::resource::Handler, StopConduitSkill, Immediate, destination, arguments::none;
    [60231] "RaspberryAddCount" => crate::engine::skill::behavior::resource::Handler, RaspberryAddCount, Immediate, destination, crate::engine::skill::behavior::resource::supports_raspberry_add_count;
    [60233] "RaspberryBigSkill" => crate::engine::skill::behavior::resource::Handler, RaspberryBigSkill, Immediate, destination, crate::engine::skill::behavior::resource::supports_raspberry_big_skill;
    [60203] "AddBuffWhenTeamLostPower" => crate::engine::skill::behavior::team_moxie::Handler, AddBuffWhenTeamLostPower, Immediate, owner_destination;
    [60205] "AddBuffAndAddSpecialCount" => crate::engine::skill::behavior::special_count::Handler, AddBuffAndAddSpecialCount, Immediate, transfer, crate::engine::skill::behavior::special_count::supports_add_buff_and_count;
    [60204 as ADD_BUFF_SPECIAL_COUNT_KEY] "AddBuffSpecialCount" => crate::engine::skill::behavior::special_count::Handler, AddBuffSpecialCount, Immediate, transfer, crate::engine::skill::behavior::special_count::supports_add_count;
    [60190] "BloodPoolMaxChange" => crate::engine::skill::behavior::gauge::Handler, BloodPoolMaxChange, Immediate, parent_destination, crate::engine::skill::behavior::gauge::supports_shared_pool_mutation;
    [60191] "BloodPoolValueChange" => crate::engine::skill::behavior::gauge::Handler, BloodPoolValueChange, AfterDamage, parent_destination, crate::engine::skill::behavior::gauge::supports_shared_pool_mutation;
    [60210] "ConsumeBloodAddBuff" => crate::engine::skill::behavior::gauge::Handler, ConsumeBloodAddBuff, Immediate, destination, @route(ConditionRouteOverride::Setup { key: DefinitionKey::new(57104, "NoBuffId"), stage: SetupStage::RoundStart, priority: 3 }), crate::engine::skill::behavior::gauge::supports_consume_blood_add_buff;
    [60211] "ConsumeBloodAddBuff2" => crate::engine::skill::behavior::gauge::Handler, ConsumeBloodAddBuff2, Immediate, destination, @route(ConditionRouteOverride::Setup { key: DefinitionKey::new(57104, "NoBuffId"), stage: SetupStage::RoundStart, priority: 3 }), crate::engine::skill::behavior::gauge::supports_consume_blood_add_buff;
    [60106] "ProgressInit" => crate::engine::skill::behavior::legacy_progress::InitializeHandler, ProgressInit, Immediate, destination;
    [60107] "ProgressChange" => crate::engine::skill::behavior::legacy_progress::ChangeHandler, ProgressChange, Immediate, transfer, @route(ConditionRouteOverride::SubscriberFrame { key: crate::engine::skill::condition::registry::OWNER_CONDUIT_CURRENT_COST_KEY, target: crate::engine::skill::condition::registry::ReactionFrameTarget::CausingFrame });
    [100015] "ProgressInitNew" => crate::engine::skill::behavior::fight_progress::InitializeHandler, ProgressInitNew, Immediate, destination;
    [100016] "ProgressChangeNew" => crate::engine::skill::behavior::fight_progress::ChangeHandler, ProgressChangeNew, Immediate, destination;
    [60246] "HeatScaleUseSkillAddCount" => crate::engine::mechanic::heat_scale::Handler, HeatScaleUseSkillAddCount, Immediate, destination, arguments::at_least_one;
    [60287] "ToughnessRecover" => crate::engine::skill::behavior::toughness::Handler, ToughnessRecover, Immediate, destination;
    [60254] "AddHeatScaleFromBuff" => crate::engine::mechanic::heat_scale::Handler, AddHeatScaleFromBuff, Immediate, destination, arguments::none;
    [60340] "CreateQTEEnergy" => crate::engine::skill::behavior::qte::CreateEnergyHandler, CreateQteEnergy, Immediate, destination, crate::engine::skill::behavior::qte::supports_create_qte_energy;
    [60343] "ReplaceQTESkill" => crate::engine::skill::behavior::qte::ReplaceSkillHandler, ReplaceQteSkill, Immediate, destination, crate::engine::skill::behavior::qte::supports_replace_qte_skill;
}
