use crate::engine::event::kind::EventKind;
use crate::engine::skill::{
    action::SkillPhase,
    behavior::registry::{ConditionRouteOverride, arguments},
    rule::{DefinitionKey, route::ConditionTrigger},
};

behavior_definitions! {
    BUFFS;
    [60222] "ConsumeCardAddBuff" => crate::engine::skill::behavior::buff::Handler, ConsumeCardAddBuff, Immediate, destination, crate::engine::skill::behavior::buff::supports_consume_card_add_buff;
    [60112] "AddTargetBuffByPoison" => crate::engine::skill::behavior::buff::Handler, AddTargetBuffByPoison, AfterDamage, destination, crate::engine::skill::behavior::buff::supports_add_target_buff_by_poison;
    [60142] "ConsumePowerAddBuff" => crate::engine::skill::behavior::buff::Handler, ConsumePowerAddBuff, Immediate, destination, crate::engine::skill::behavior::buff::supports_consume_power_add_buff;
    [60150] "ConsumePowerAddMultiBuff1" => crate::engine::skill::behavior::buff::Handler, ConsumePowerAddMultiBuff1, Immediate, destination, crate::engine::skill::behavior::buff::supports_consume_power_add_multi_buff;
    [1 as ADD_BUFF_KEY] "AddBuff" => crate::engine::skill::behavior::buff::Handler, AddBuff, Immediate, aggregated_modifier, @route(ConditionRouteOverride::ActiveCompletionAndTriggers {
        completion: DefinitionKey::new(212, "None"),
        triggers: &[
            ConditionTrigger { key: DefinitionKey::new(57201, "NoBuffId"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) },
            ConditionTrigger { key: DefinitionKey::new(19201, "HasBuffId"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) },
        ],
        passive_triggers: &[
            ConditionTrigger { key: DefinitionKey::new(16201, "TargetCareer"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) },
            ConditionTrigger { key: DefinitionKey::new(16210, "TargetCareer"), event: EventKind::SkillAction, phase: Some(SkillPhase::AfterHit) },
        ],
    }), arguments::at_least_one;
    [2] "AddBuffPowerUse" => crate::engine::skill::behavior::buff::Handler, AddBuffPowerUse, AfterDamage, aggregated_destination, arguments::at_least_one;
    [1210001] "AddBuff" => crate::engine::skill::behavior::buff::Handler, AddBuff, AfterDamage, aggregated_destination;
    [1210002] "AddBuff" => crate::engine::skill::behavior::buff::Handler, AddBuff, AfterDamage, aggregated_destination;
    [20005] "AddBuffRound" => crate::engine::skill::behavior::buff::Handler, AddBuffRound, AfterDamage, aggregated_destination, crate::engine::skill::behavior::buff::supports_duration_change;
    [20017] "AddBuffRound2" => crate::engine::skill::behavior::buff::status_duration::Handler, AddBuffRound2, AfterDamage, aggregated_destination;
    [20021] "AddBuffRanId" => crate::engine::skill::behavior::buff::Handler, AddBuffRanId, AfterDamage, destination, crate::engine::skill::behavior::buff::supports_random_pool;
    [20022] "AddBuffRanTypeId" => crate::engine::skill::behavior::buff::Handler, AddBuffRanTypeId, AfterDamage, destination, crate::engine::skill::behavior::buff::supports_random_pool;
    [20023] "AddBuffRanTypeGroup" => crate::engine::skill::behavior::buff::Handler, AddBuffRanTypeGroup, AfterDamage, destination, crate::engine::skill::behavior::buff::supports_random_pool;
    [100006] "AddBuffByHeroId" => crate::engine::skill::behavior::buff::Handler, AddBuffByHeroId, AfterDamage, destination, crate::engine::skill::behavior::buff::supports_add_buff_by_hero_id;
    [60028] "ConsumePowerSkillRateUp" => crate::engine::skill::behavior::power_skill_rate::Handler, ConsumePowerSkillRateUp, Immediate, destination, crate::engine::skill::behavior::power_skill_rate::supports;
    [60029] "RemoveBuffToAddBuff" => crate::engine::skill::behavior::buff::Handler, RemoveBuffToAddBuff, AfterDamage, destination, arguments::exactly_two;
    [60145] "AddBuffDuration" => crate::engine::skill::behavior::buff::Handler, AddBuffDuration, Immediate, destination, arguments::exactly_two;
    [60094] "ReduceCastChannelCount" => crate::engine::skill::behavior::buff::Handler, ReduceCastChannelCount, AfterDamage, destination, crate::engine::skill::behavior::buff::supports_channel_count_reduction;
    [50014] "ConsumeBuffByTypeId" => crate::engine::skill::behavior::buff::Handler, ConsumeBuffByTypeId, AfterDamage, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(203, "None"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) }), arguments::exactly_two;
    [50016] "ConsumeBuffByTypeId2" => crate::engine::skill::behavior::buff::Handler, ConsumeBuffByTypeId2, AfterDamage, destination, arguments::exactly_two;
    [60260] "ConsumeBuffLayerAndOtherAddBuff" => crate::engine::skill::behavior::buff::Handler, ConsumeBuffLayerAndOtherAddBuff, AfterDamage, destination, arguments::exactly_four;
    [60335] "AddBuffByBuffLayerChance" => crate::engine::skill::behavior::buff::Handler, AddBuffByBuffLayerChance, Immediate, destination, crate::engine::skill::behavior::buff::supports_add_buff_by_buff_layer_chance;
    [60336] "ConsumeBuffAddBuffLimit" => crate::engine::skill::behavior::buff::Handler, ConsumeBuffAddBuffLimit, Immediate, destination, crate::engine::skill::behavior::buff::supports_consume_buff_add_buff_limit;
    [60155] "TriggerBuffEffect" => crate::engine::skill::behavior::trigger_buff_effect::Handler, TriggerBuffEffect, AfterDamage, destination, crate::engine::skill::behavior::trigger_buff_effect::supports;
    [30003] "Disperse1" => crate::engine::skill::behavior::buff::Handler, Disperse1, Immediate, destination, crate::engine::skill::behavior::buff::supports_status_dispel;
    [30008] "Disperse1" => crate::engine::skill::behavior::buff::Handler, Disperse1, Immediate, destination;
    [30016] "Disperse3" => crate::engine::skill::behavior::buff::Handler, OrderedStatusDispel, Immediate, destination, crate::engine::skill::behavior::buff::supports_ordered_status_dispel;
    [30004] "Disperse2" => crate::engine::skill::behavior::buff::Handler, Disperse2, Immediate, destination, crate::engine::skill::behavior::buff::supports_exact_buff_dispel;
    [30009 as DIRECT_DISPEL_KEY] "Disperse2" => crate::engine::skill::behavior::buff::Handler, Disperse2, Immediate, destination, crate::engine::skill::behavior::buff::supports_exact_buff_dispel;
    [90002] "Disperse2" => crate::engine::skill::behavior::buff::Handler, DisperseTypeId, Immediate, destination, crate::engine::skill::behavior::buff::supports_type_family_dispel;
    [60060] "DisperseExclude" => crate::engine::skill::behavior::buff::Handler, DisperseExclude, Immediate, destination, crate::engine::skill::behavior::buff::supports_excluded_dispel;
    [60011] "DisperseForce1" => crate::engine::skill::behavior::buff::Handler, DisperseForce1, Immediate, destination, crate::engine::skill::behavior::buff::supports_status_dispel;
    [60010 as FORCE_DISPEL_KEY] "DisperseForce2" => crate::engine::skill::behavior::buff::Handler, DisperseForce2, Immediate, destination, @route(ConditionRouteOverride::ActiveCompletion(DefinitionKey::new(212, "None"))), @flags[AfterHitCastCleanup], crate::engine::skill::behavior::buff::supports_disperse_force;
    [60252] "DisperseForce3" => crate::engine::skill::behavior::buff::Handler, DisperseForce3, Immediate, destination, crate::engine::skill::behavior::buff::supports_disperse_force3;
    [20003] "Purify1" => crate::engine::skill::behavior::buff::Handler, Purify1, Immediate, destination, crate::engine::skill::behavior::buff::supports_dispel;
    [20004] "Purify2" => crate::engine::skill::behavior::buff::Handler, Purify2, Immediate, destination, crate::engine::skill::behavior::buff::supports_exact_buff_dispel;
    [20020] "PurifyX" => crate::engine::skill::behavior::buff::Handler, PurifyX, Immediate, destination, crate::engine::skill::behavior::buff::supports_dispel;
    [60064] "PurifyX" => crate::engine::skill::behavior::buff::Handler, PurifyX, Immediate, destination, crate::engine::skill::behavior::buff::supports_dispel;
    [60085] "DistributeBuff" => crate::engine::skill::behavior::buff::Handler, DistributeBuff, Immediate, destination, crate::engine::skill::behavior::buff::supports_distribute;
    [60117] "SelfRandomCopyBuffs" => crate::engine::skill::behavior::buff::Handler, SelfRandomCopyBuffs, Immediate, destination, crate::engine::skill::behavior::buff::supports_status_copy;
    [60241] "BuffSortByHp" => crate::engine::skill::behavior::buff::Handler, BuffSortByHp, Immediate, destination, arguments::at_least_one;
    [60248] "BuffSpread" => crate::engine::skill::behavior::buff::Handler, BuffSpread, AfterDamage, destination, arguments::exactly_two;
    [60157] "BuffFocus" => crate::engine::skill::behavior::buff_focus::Handler, BuffFocus, Immediate, destination, crate::engine::skill::behavior::buff_focus::supports;
    [60022] "BuffCountMulti" => crate::engine::skill::behavior::buff::Handler, BuffCountMulti, AfterDamage, destination, crate::engine::skill::behavior::buff::supports_count_multiplier;
    [50032] "ReplaceBuff" => crate::engine::skill::behavior::buff::Handler, ReplaceBuff, Immediate, destination, arguments::exactly_four;
    [60176] "ReplaceBuff2" => crate::engine::skill::behavior::buff::Handler, ReplaceBuff2, Immediate, destination, crate::engine::skill::behavior::buff::supports_layer_reward;
    [50035] "AddBuffBasedOnEnemyBurnUseCount" => crate::engine::skill::behavior::buff::Handler, AddBuffBasedOnEnemyBurnUseCount, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(307, "None"), event: EventKind::RoundEndAfterSideFinalExpiry, phase: None }), arguments::exactly_two;
    [60059] "AddBurnBySkillAddBurnCount" => crate::engine::skill::behavior::buff::Handler, AddBuffBySkillBuffAdditions, Immediate, destination, crate::engine::skill::behavior::buff::supports_burn_return;
    [60068] "AddBuffByBuffLayer" => crate::engine::skill::behavior::buff::Handler, AddBuffByBuffLayer, Immediate, destination, arguments::exactly_three;
    [60124] "AddBuffByBuffLayerRange" => crate::engine::skill::behavior::buff::Handler, AddBuffByBuffLayerRange, Immediate, destination, crate::engine::skill::behavior::buff::supports_layer_range;
    [60261] "PerBuffTypeIdAddRateBuffId" => crate::engine::skill::behavior::buff::Handler, PerBuffTypeIdAddRateBuffId, Immediate, destination, crate::engine::skill::behavior::buff::supports_team_layer;
    [60074] "CatapultBuff" => crate::engine::skill::behavior::poison::Handler, CatapultBuff, AfterDamage, destination, crate::engine::skill::behavior::poison::supports_catapult;
    [60110] "PoisonConvertToTargetBuff" => crate::engine::skill::behavior::poison::Handler, PoisonConvertToTargetBuff, AfterDamage, destination, crate::engine::skill::behavior::poison::supports_conversion;
    [60284] "PoisonConvertToPowerfulPoisonBuff" => crate::engine::skill::behavior::poison::Handler, PoisonConvertToPowerfulPoisonBuff, AfterDamage, destination, crate::engine::skill::behavior::poison::supports_conversion;
    [60111] "ConsumePoisonSettleDeadlyPoison" => crate::engine::skill::behavior::poison::Handler, ConsumePoisonSettleDeadlyPoison, AfterDamage, destination, crate::engine::skill::behavior::poison::supports_consume_poison;
    [20009] "Detonate2" => crate::engine::skill::behavior::detonate::Handler, Detonate2, AfterDamage, destination, crate::engine::skill::behavior::detonate::supports;
    [60073] "SettleDotAndCostDotDuration" => crate::engine::skill::behavior::periodic::ScheduledHandler, SettleDotAndCostDotDuration, AfterDamage, immediate_death_destination, crate::engine::skill::behavior::periodic::supports_scheduled;
    [60083] "SettleDotAndCostDotDuration" => crate::engine::skill::behavior::periodic::Handler, SettleDotAndCostDotDuration, AfterDamage, destination, crate::engine::skill::behavior::periodic::supports;
    [60263] "FocusAllEntityBuff" => crate::engine::skill::behavior::focus_all_entity_buff::Handler, FocusAllEntityBuff, Immediate, destination, crate::engine::skill::behavior::focus_all_entity_buff::supports_arguments;
    [60194] "ColdSaturdayFIxBuff" => crate::engine::skill::behavior::cold_saturday::Handler, ColdSaturdayFixBuff, Immediate, setup_parent_destination, crate::engine::skill::behavior::cold_saturday::supports;
}
