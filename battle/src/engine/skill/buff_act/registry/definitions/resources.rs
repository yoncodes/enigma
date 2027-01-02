use sonettobuf::effect_type_enum::EffectType;

use super::super::*;
use crate::engine::skill::buff_act;

buff_act_definitions! {
    (749, "OverflowPowerAddBuff") => OverflowPowerAddBuff,
        effect_time_subscription: false, events: [EventKind::EurekaChanged],
        scoped_runtime: buff_act::overflow_power_add_buff::rule_ops,
        supports: buff_act::overflow_power_add_buff::supports, references: references_for_feature, effect_route: (0, 0),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(749, "OverflowPowerAddBuff"), &[EffectType::Overflowpoweraddbuff as i32])
            .with_untagged_grant_marker());
    (750, "PowerCantDecr") => PowerCantDecr,
        effect_time_subscription: false, supports: |args| args.is_empty(), state_consumer: true, effect_route: (0, 0),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(750, "PowerCantDecr"), &[EffectType::Powercantdecr as i32])
            .with_untagged_grant_marker());
    (867, "ChangeAssistBossSkillCd") => ChangeAssistBossSkillCd, source: Owner, actor: Team,
        fallible_scoped_runtime: buff_act::assist_cooldown::rule_ops,
        supports: buff_act::assist_cooldown::supports,
        effect_route: (buff_act::effect_time::AFTER_HIT_DURATION, 0),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(867, "ChangeAssistBossSkillCd"), &[EffectType::None as i32]));
    (885, "PowerUnobtainable") => PowerUnobtainable,
        effect_time_subscription: false, supports: |args| matches!(args, [power_id] if *power_id > 0), state_consumer: true, effect_route: (0, 0),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(885, "PowerUnobtainable"), &[EffectType::None as i32])
            .with_untagged_grant_marker());
    (951, "CardNotCalSize") => CardNotCalSize,
        supports: |args| !args.is_empty() && args.iter().all(|skill_id| *skill_id > 0), references: references_for_feature, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(951, "CardNotCalSize"), &[EffectType::None as i32]));
    (1137, "EntityExSkillNotCalSize") => EntityExSkillNotCalSize,
        supports: |args| args.is_empty(), state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1137, "EntityExSkillNotCalSize"), &[EffectType::None as i32]));
    (953, "BloodPoolTag") => BloodPoolTag,
        events: [EventKind::HpLost, EventKind::GaugeChanged, EventKind::DefenderReservePromoted],
        setup: [BattleStart(0), Unconditional(0), RoundStart(-1)], independent_setup: [BattleStart(0, 1), Unconditional(0, 0), RoundStart(-1, 0)],
        publications: [EventKind::HpLost => AfterEachHit, EventKind::GaugeChanged => BeforePublish],
        frame: CausingFrame,
        scoped_runtime: |context| buff_act::blood_pool::tag::rule_ops(context.managers, context.subscriber, context.event?),
        setup_handler: |context| buff_act::blood_pool::tag::setup_rule_ops(context.pool, context.managers, context.catalog, &context.subscriber.feature, context.subscriber.stage),
        supports: |_| true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(953, "BloodPoolTag"), &[EffectType::None as i32]));
    (955, "AttrByShield") => AttrByShield,
        supports: buff_act::attr_by_shield::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(955, "AttrByShield"), &[EffectType::Attr as i32]));
    (852, "AttrWhenHaveShield") => AttrWhenHaveShield, effect_time_subscription: false,
        supports: buff_act::attr_by_shield::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(852, "AttrWhenHaveShield"), &[EffectType::None as i32]));
    (1005, "AttrOnlyCalDamageReplaceAttrADCreator") => AttrOnlyCalDamageReplaceAttrAdCreator,
        attack_replacement: buff_act::attr_only_cal_damage_replace_attr_ad_creator::additional_damage_attack_replacement, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1005, "AttrOnlyCalDamageReplaceAttrADCreator"), &[EffectType::None as i32]));
    (1007, "AttrOnlyCalDamageReplaceAttr") => AttrOnlyCalDamageReplaceAttr,
        attack_replacement: buff_act::attr_only_cal_damage_replace_attr_ad_creator::skill_attack_replacement, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1007, "AttrOnlyCalDamageReplaceAttr"), &[EffectType::None as i32]));
    (1009, "BloodValueUseSkill") => BloodValueUseSkill,
        event: EventKind::GaugeChanged,
        transactions: [EventKind::AllyAction],
        setup: [RoundStart(-2), BuffSync(0)],
        root_subscriber_setup: [BuffSync(0)],
        timings: [EventKind::AllyAction => AfterAction],
        runtime: |context| buff_act::blood_pool::value_use_skill::rule_ops(context.managers, context.catalog, context.subscriber, context.event?),
        transaction: buff_act::blood_pool::value_use_skill::action_rule_ops,
        setup_handler: |context| buff_act::blood_pool::value_use_skill::setup_rule_ops(context.managers, &context.subscriber.feature, context.subscriber.key),
        supports: buff_act::blood_pool::value_use_skill::supports, references: references_for_feature, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1009, "BloodValueUseSkill"), &[EffectType::None as i32]));
    (847, "CureCorrect") => CureCorrect,
        effect_time_subscription: false,
        supports: buff_act::cure_correct::supports, state_consumer: true,
        healing_taken: buff_act::registry::HealingTaken::CureCorrect, effect_route: (0, 0),
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(847, "CureCorrect"), &[EffectType::None as i32]));
    (1010, "DyingHealDisperse1") => DyingHealDisperse1,
        runtime: |context| buff_act::revive::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::revive::supports_dying_heal, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1010, "DyingHealDisperse1"), &[EffectType::None as i32]));
    (1011, "CureUpByLostHp") => CureUpByLostHp,
        supports: |args| matches!(args, [base, per_step, max_steps, step_size] if *base >= 0 && *per_step >= 0 && *max_steps >= 0 && *step_size > 0),
        state_consumer: true, healing_taken: buff_act::registry::HealingTaken::MultiplierSum(buff_act::cure_up_by_lost_hp::healing_taken),
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1011, "CureUpByLostHp"), &[EffectType::Cureupbylosthp as i32]));
    (1019, "LostHpCountAddBuff") => LostHpCountAddBuff,
        events: [EventKind::HpLost],
        runtime: |context| buff_act::lost_hp_count_add_buff::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::lost_hp_count_add_buff::supports, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1019, "LostHpCountAddBuff"), &[EffectType::None as i32]));
    (1021, "BloodPoolCountAddExPoint") => BloodPoolCountAddExPoint,
        transactions: [EventKind::SkillAction],
        setup: [RoundStart(4)],
        side_subscriber_setup: [RoundStart(4)],
        timing: AfterAction,
        transaction: buff_act::blood_pool::count_add_ex_point::event_rule_ops,
        setup_handler: |context| buff_act::blood_pool::count_add_ex_point::setup_rule_ops(context.managers, &context.subscriber.feature),
        supports: |args| matches!(args, [threshold, amount] if *threshold > 0 && *amount > 0), wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1021, "BloodPoolCountAddExPoint"), &[EffectType::None as i32]));
    (1022, "AttrOnlyCalDamageHpReplaceAttackCalSkillDamage") => AttrOnlyCalDamageHpReplaceAttackCalSkillDamage,
        effect_time_subscription: false,
        supports: buff_act::attr_only_cal_damage_hp_replace_attack::supports,
        attack_replacement: buff_act::attr_only_cal_damage_hp_replace_attack::skill_attack_replacement, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1022, "AttrOnlyCalDamageHpReplaceAttackCalSkillDamage"), &[EffectType::None as i32]));
    (1006, "NuoDiKaCastChannel") => NuoDiKaCastChannel,
        scoped_runtime: |context| buff_act::nuo_di_ka_cast_channel::scoped_rule_ops(context.managers, context.catalog, context.subscriber, context.event?),
        supports: buff_act::nuo_di_ka_cast_channel::supports, references: references_for_feature, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1006, "NuoDiKaCastChannel"), &[EffectType::None as i32]).with_pre_add(buff_act::wire::WireEffect { effect_type: EffectType::Nuodikarandomattacknum as i32, effect_num: 0, effect_num1: 1 }));
    (1023, "LostHpAddExtraBloodPoolValue") => LostHpAddExtraBloodPoolValue,
        timing: AfterSettlement,
        runtime: |context| Some(buff_act::lost_hp_add_extra_blood_pool_value::rule_ops(context.managers, context.subscriber)),
        supports: |_| true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1023, "LostHpAddExtraBloodPoolValue"), &[EffectType::None as i32]));
    (1024, "MonitorContinueChannel") => MonitorContinueChannel,
        events: [EventKind::AllyAction], transactions: [EventKind::BuffRemoved],
        source: Owner, team: Opposing,
        timings: [EventKind::BuffRemoved => AfterAction],
        scoped_runtime: |context| buff_act::monitor_continue_channel::scoped_rule_ops(context.managers, context.pool, context.subscriber, context.event?),
        transaction: buff_act::monitor_continue_channel::depleted_charge_ops,
        supports: |args| matches!(args, [lock_buff_id, skill_id, prerequisite_buff_id, reward_buff_id] if *lock_buff_id > 0 && *skill_id > 0 && *prerequisite_buff_id > 0 && *reward_buff_id > 0), references: references_for_feature, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1024, "MonitorContinueChannel"), &[EffectType::None as i32]));
    (1025, "LifeAttackFixRate") => LifeAttackFixRate,
        effect_time_subscription: false,
        supports: buff_act::life_attack_fix_rate::supports, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1025, "LifeAttackFixRate"), &[EffectType::None as i32]));
    (1026, "CreateMaxHpAdditionalDamageAndRemove") => CreateMaxHpAdditionalDamageAndRemove, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::new(DefinitionKey::new(1026, "CreateMaxHpAdditionalDamageAndRemove"), &[EffectType::None as i32], &[EffectType::None as i32], &[]));
    (1027, "AddBuffByChargingTimes") => AddBuffByChargingTimes,
        runtime: |context| Some(buff_act::add_buff_by_charging_times::rule_ops(context.managers, context.pool, context.subscriber)),
        supports: |_| true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1027, "AddBuffByChargingTimes"), &[EffectType::None as i32]));
    (1028, "RealDamageKill") => RealDamageKill, event: buff_act::real_damage_kill::EVENT,
        timing: AfterHitObservers,
        scoped_runtime: |context| buff_act::real_damage_kill::scoped_rule_ops(context.managers, context.pool, context.subscriber, context.event?),
        supports: buff_act::real_damage_kill::supports, initial_state: SourceAttackThreshold,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1028, "RealDamageKill"), &[]));
    (1148, "HurtToProgress") => HurtToProgress,
        event: EventKind::BeAttacked, publication: BeforePublish, frame: CausingFrame,
        runtime: |context| buff_act::hurt_to_progress::rule_ops(context.subscriber, context.event?),
        supports: buff_act::hurt_to_progress::supports,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1148, "HurtToProgress"), &[EffectType::None as i32]));
    (1146, "FoundationShield") => FoundationShield, effect_time_subscription: false,
        supports: buff_act::foundation::supports_shield, state_consumer: true,
        initial_state: SourceAttack, description_required: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(
            DefinitionKey::new(1146, "FoundationShield"),
            &[EffectType::None as i32],
        ).without_initial_state_marker());
    (1147, "FoundationCounter") => FoundationCounter, effect_time_subscription: false,
        supports: buff_act::foundation_counter::supports, riposte_damage: (203, 0), state_consumer: true,
        initial_state: FoundationCounter, description_required: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(
            DefinitionKey::new(1147, "FoundationCounter"),
            &[EffectType::None as i32],
        ).without_initial_state_marker());
    (1158, "HedoneHurtCounter") => HedoneHurtCounter, effect_time_subscription: false,
        events: [EventKind::TargetAttacked],
        setup: [EnterBattleStatic(0), AfterRoundStart(1)],
        side_subscriber_setup: [EnterBattleStatic(0), AfterRoundStart(1)],
        publication: BeforePublish,
        fallible_scoped_runtime: buff_act::hedone_hurt_counter::scoped_rule_ops,
        setup_handler: |context| buff_act::hedone_hurt_counter::setup_rule_ops(context.managers, &context.subscriber.feature, context.subscriber.stage),
        supports: buff_act::hedone_hurt_counter::supports,
        state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(
            DefinitionKey::new(1158, "HedoneHurtCounter"),
            &[EffectType::None as i32],
        ));
    (1159, "HedoneCard") => HedoneCard,
        fallible_scoped_runtime: buff_act::hedone_card::scoped_rule_ops,
        supports: buff_act::hedone_card::supports,
        references: references_for_feature,
        state_consumer: true,
        initial_state: HedoneEnergy,
        wire: (buff_act::wire::BuffActWireDefinition::add(
            DefinitionKey::new(1159, "HedoneCard"),
            &[EffectType::None as i32],
        ));
    (1160, "HedoneFixAttr") => HedoneFixAttr, effect_time_subscription: false,
        supports: buff_act::hedone_fix_attr::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1160, "HedoneFixAttr"), &[EffectType::None as i32]));
    (1029, "AddAttrByOtherBuffLayer") => AddAttrByOtherBuffLayer,
        effect_time_subscription: false,
        supports: buff_act::add_attr_by_other_buff_layer::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1029, "AddAttrByOtherBuffLayer"), &[EffectType::Attr as i32]));
    (854, "CritRateAlter") => CritRateAlter,
        effect_time_subscription: false,
        supports: buff_act::crit_rate_alter::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(854, "CritRateAlter"), &[EffectType::None as i32]));
    (945, "CritRateAlter2") => CritRateAlter2,
        runtime: |context| buff_act::crit_rate_alter2::supports(&context.subscriber.args).then(Vec::new),
        supports: buff_act::crit_rate_alter2::supports, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(945, "CritRateAlter2"), &[EffectType::None as i32]));
    (1071, "CritRateAlter2") => CritRateAlter2,
        effect_time_subscription: false,
        supports: buff_act::crit_rate_alter2::supports, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1071, "CritRateAlter2"), &[EffectType::None as i32]));
    (1030, "CritRateAlterByOtherBuff") => CritRateAlterByOtherBuff,
        runtime: |context| buff_act::crit_rate_alter_by_other_buff::supports(&context.subscriber.args).then(Vec::new),
        supports: buff_act::crit_rate_alter_by_other_buff::supports, wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1030, "CritRateAlterByOtherBuff"), &[EffectType::None as i32]));
    (1003, "SpecialCountContinueChannelBuff") => SpecialCountContinueChannelBuff,
        recurring_round_start: RecurringRoundStart::AfterReactionDuration,
        runtime: |context| Some(buff_act::special_count_continue_channel::rule_ops(context.managers, context.subscriber)),
        supports: |_| true, initial_common_params: "0", wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1003, "SpecialCountContinueChannelBuff"), &[EffectType::None as i32]));
    (1002, "SpecialCountCastChannel") => SpecialCountCastChannel,
        scoped_runtime: |context| buff_act::special_count_cast_channel::scoped_rule_ops(context.subscriber, context.event?, context.catalog),
        supports: |args| matches!(args, [skill_id, ..] if *skill_id > 0),
        references: references_for_feature,
        initial_common_params: "0",
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1002, "SpecialCountCastChannel"), &[EffectType::None as i32]));
    (1004, "AddAttrBySpecialCount") => AddAttrBySpecialCount, initial_common_params: "0";
    (1031, "ConsumeBuffAddBuffContinueChannel") => ConsumeBuffAddBuffContinueChannel,
        runtime: |context| buff_act::consume_buff_add_buff_continue_channel::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::consume_buff_add_buff_continue_channel::supports,
        references: references_for_feature,
        initial_state: StringCounter,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1031, "ConsumeBuffAddBuffContinueChannel"), &[EffectType::None as i32])
            .without_initial_state_marker());
    (1032, "FixElectricUpgrade") => FixElectricUpgrade,
        effect_time_subscription: false,
        supports: buff_act::fix_electric_upgrade::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1032, "FixElectricUpgrade"), &[EffectType::None as i32]));
    (1033, "TransferEnergyBuff") => TransferEnergyBuff,
        effect_time_subscription: false, events: [EventKind::ExPointOverflow, EventKind::FieldTransferred],
        scoped_runtime: |context| buff_act::transfer_energy_buff::rule_ops(context.managers, context.pool, context.subscriber, context.event?),
        supports: buff_act::transfer_energy_buff::supports, references: references_for_feature, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1033, "TransferEnergyBuff"), &[EffectType::None as i32]));
    (1034, "AddBuffToEnter") => AddBuffToEnter,
        effect_time_subscription: false, supports: buff_act::add_buff_to_enter::supports, references: references_for_feature, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1034, "AddBuffToEnter"), &[EffectType::None as i32]));
    (946, "BigSkillNoUseActPoint") => BigSkillNoUseActPoint,
        effect_time_subscription: false, events: [EventKind::AllyAction],
        runtime: |context| buff_act::big_skill_no_use_action_point::rule_ops(context.managers, context.catalog, context.subscriber, context.event?),
        supports: buff_act::big_skill_no_use_action_point::supports, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(946, "BigSkillNoUseActPoint"), &[EffectType::None as i32]));
    (1036, "AddAttrByOtherBuffLayer") => AddAttrByOtherBuffLayer,
        effect_time_subscription: false,
        supports: buff_act::add_attr_by_other_buff_layer::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1036, "AddAttrByOtherBuffLayer"), &[EffectType::None as i32, EffectType::Attr as i32]));
    (1039, "UseSkillByElectricLvContinueChannel") => UseSkillByElectricLvContinueChannel,
        runtime: |context| buff_act::electric_channel::rule_ops(context.managers, context.catalog, context.subscriber, context.event?),
        supports: buff_act::electric_channel::supports, references: references_for_feature,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1039, "UseSkillByElectricLvContinueChannel"), &[EffectType::None as i32]));
    (1141, "AddAttrByOtherBuffLayer") => AddAttrBySourceBuffLayer,
        effect_time_subscription: false,
        supports: buff_act::add_attr_by_other_buff_layer::supports, state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1141, "AddAttrByOtherBuffLayer"), &[EffectType::Attr as i32]));
    (1041, "RaspberryBigSkill") => RaspberryBigSkill,
        effect_time_subscription: false, supports: |_| true, state_consumer: true, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1041, "RaspberryBigSkill"), &[EffectType::None as i32]));
    (1042, "Raspberry") => Raspberry, events: [EventKind::BuffRemoved],
        opening_round_start: OpeningRoundStart::BeforeSettlementAt(buff_act::effect_time::ROUND_START_DURATION),
        runtime: |context| buff_act::raspberry::rule_ops(context.managers, context.subscriber, context.event?),
        supports: |_| true, parser: buff_act::raspberry::parse_feature,
        wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1042, "Raspberry"), &[EffectType::None as i32]).with_max_hp(1, 1042));
    (1043, "Revive") => Revive,
        runtime: |context| buff_act::revive::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::revive::supports, wire: (buff_act::wire::BuffActWireDefinition::all(DefinitionKey::new(1043, "Revive"), &[EffectType::Cure as i32]));
    (1174, "ChantAddBuffAndReplace") => ChantAddBuffAndReplace,
        events: [EventKind::SmallRoundEnd],
        recurring_round_start: RecurringRoundStart::AfterReactionDuration,
        scoped_runtime: |context| buff_act::chant_add_buff_and_replace::rule_ops(context.managers, context.subscriber, context.event?),
        supports: buff_act::chant_add_buff_and_replace::supports,
        references: buff_act::chant_add_buff_and_replace::references,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1174, "ChantAddBuffAndReplace"), &[EffectType::None as i32]));
    (1175, "ChantClearBuffOnRemove") => ChantClearBuffOnRemove,
        effect_time_subscription: false,
        transactions: [EventKind::BuffRemoved],
        frame: CausingFrame,
        transaction: buff_act::chant_clear_buff_on_remove::transaction_rule_ops,
        supports: buff_act::chant_clear_buff_on_remove::supports,
        parser: buff_act::chant_clear_buff_on_remove::parse_feature,
        references: buff_act::chant_clear_buff_on_remove::references,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1175, "ChantClearBuffOnRemove"), &[EffectType::None as i32]));
    (1170, "QTETag") => QteTag,
        effect_time_subscription: false,
        setup: [BattleStart(0)], independent_setup: [BattleStart(0, 1)],
        setup_handler: |context| buff_act::qte_tag::setup_rule_ops(context.managers, &context.subscriber.feature, context.subscriber.stage),
        supports: |args| args.is_empty(),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1170, "QTETag"), &[EffectType::None as i32]));
    (1176, "QTECostModify") => QteCostModify,
        effect_time_subscription: false,
        supports: |args| matches!(args, [cost] if *cost >= 0),
        state_consumer: true,
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1176, "QTECostModify"), &[EffectType::None as i32]));
    (1177, "QTEOriginDamage") => QteOriginDamage,
        effect_time_subscription: false,
        events: [EventKind::TargetAttacked],
        runtime: |context| buff_act::qte_origin_damage::rule_ops(context.managers, context.pool, context.subscriber, context.event?),
        supports: |args| matches!(args, [rate] if *rate > 0),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1177, "QTEOriginDamage"), &[EffectType::None as i32]));
    (1178, "QTEAllyAddBuff") => QteAllyAddBuff,
        effect_time_subscription: false,
        events: [EventKind::AllyAction],
        team: Same,
        runtime: |context| buff_act::qte_ally_add_buff::rule_ops(context.managers, context.determinism, context.subscriber, context.event?),
        supports: |args| matches!(args, [base, inc, buff_id] if *base >= 0 && *inc >= 0 && *buff_id > 0),
        references: |_, feature| buff_act::qte_ally_add_buff::references(feature),
        wire: (buff_act::wire::BuffActWireDefinition::add(DefinitionKey::new(1178, "QTEAllyAddBuff"), &[EffectType::None as i32]));
}
