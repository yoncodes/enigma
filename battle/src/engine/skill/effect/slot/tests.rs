use super::*;
use crate::engine::{
    event::kind::EventKind,
    skill::condition::{ParsedConditionKind, none::NoneMode},
};

#[test]
fn arg_list_preserves_comma_group_from_raw_args() {
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60142, "ConsumePowerAddBuff"),
        vec![2],
        vec!["2".to_owned(), "2240001,2240002".to_owned()],
    );

    assert_eq!(behavior.arg(0), Some(2));
    assert_eq!(behavior.arg_list(1), Some(vec![2240001, 2240002]));
}

#[test]
fn malformed_arg_list_fails_closed() {
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60142, "ConsumePowerAddBuff"),
        vec![2],
        vec!["2".to_owned(), "2240001,bad".to_owned()],
    );

    assert_eq!(behavior.arg_list(1), None);
}

#[test]
fn compound_condition_line_subscribes_once_per_event() {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![
        ParsedCondition {
            opcode: 201,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::SkillAction),
            raw_args: Vec::new(),
        },
        ParsedCondition {
            opcode: 203,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::SkillAction),
            raw_args: Vec::new(),
        },
    ];

    assert_eq!(
        slot.subscriptions(),
        vec![SubscriptionKey::at_phase(
            EventKind::SkillAction,
            crate::engine::skill::rule::DefinitionKey::new(201, "None"),
            Some(SkillPhase::SourceOpening),
        )]
    );
}

#[test]
fn first_event_condition_drives_compound_condition_line() {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![
        ParsedCondition {
            opcode: 212,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::AllyAction),
            raw_args: Vec::new(),
        },
        ParsedCondition {
            opcode: 203,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::SkillAction),
            raw_args: Vec::new(),
        },
    ];

    assert_eq!(
        slot.subscriptions(),
        vec![SubscriptionKey::new(
            EventKind::AllyAction,
            crate::engine::skill::rule::DefinitionKey::new(212, "None"),
        )]
    );
}

#[test]
fn compiled_subscription_keeps_the_exact_phase() {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 208,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::SkillAction),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());

    assert_eq!(
        slot.compiled_subscriptions().unwrap(),
        vec![SubscriptionKey::at_phase(
            EventKind::SkillAction,
            crate::engine::skill::rule::DefinitionKey::new(208, "None"),
            Some(crate::engine::skill::action::SkillPhase::AfterDamage),
        )]
    );
    assert_eq!(slot.active_phases().unwrap(), vec![SkillPhase::AfterDamage]);
}

#[test]
fn active_buff_presence_routes_only_the_declared_grant() {
    crate::test_support::init_config();
    let slot = |raw, behavior: ParsedBehavior| {
        let mut slot = SkillEffectSlot::new(behavior, TargetRequest::self_only());
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), raw);
        slot.compiled_route =
            ConditionRoute::compile_for_behavior(&slot.conditions, &slot.behavior.spec);
        slot
    };
    let grant = |raw| slot(raw, ParsedBehavior::new(1, "AddBuff", vec![302]));

    let standalone = grant("19210#4150001");
    assert_eq!(standalone.active_phases().unwrap(), [SkillPhase::AfterHit]);
    assert_eq!(
        standalone.compiled_subscriptions().unwrap()[0].phase,
        Some(SkillPhase::AfterHit)
    );
    assert_eq!(
        grant("19210#4150001&208").active_phases().unwrap(),
        [SkillPhase::AfterDamage]
    );
    assert_eq!(
        grant("19210#4150001!").active_phases().unwrap(),
        [SkillPhase::AfterHit]
    );
    let consume = slot(
        "19210#4150001",
        ParsedBehavior::new(50014, "ConsumeBuffByTypeId", vec![4150001, 1]),
    );
    assert_eq!(consume.active_phases().unwrap(), [SkillPhase::AfterHit]);
}

#[test]
fn compound_hp_threshold_keeps_its_policy_on_the_attacked_driver() {
    crate::test_support::init_config();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "1209#300&22209");
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());

    let subscription = slot.compiled_subscriptions().unwrap().remove(0);
    assert_eq!(
        subscription.definition,
        crate::engine::skill::rule::DefinitionKey::new(22209, "BeAttacked")
    );
    assert_eq!(
        subscription.timing_policy,
        crate::engine::skill::rule::DefinitionKey::new(1209, "LifeLess")
    );
    assert_eq!(subscription.multiplicity_policy, subscription.timing_policy);
    assert_eq!(
        subscription.timing,
        crate::engine::event::subscription::ReactionTiming::HpThresholds
    );
}

#[test]
fn attacked_compound_route_keeps_driver_timing_and_multiplicity() {
    crate::test_support::init_config();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = crate::engine::skill::condition::parse_conditions(
        config::configs::get(),
        "19209#109380007&501209",
    );
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());

    let subscription = slot.compiled_subscriptions().unwrap().remove(0);
    assert_eq!(
        subscription.timing_policy,
        crate::engine::skill::rule::DefinitionKey::new(501209, "UseHurtSkill")
    );
    assert_eq!(
        subscription.multiplicity_policy,
        crate::engine::skill::rule::DefinitionKey::new(501209, "UseHurtSkill")
    );
    assert_eq!(
        subscription.timing,
        crate::engine::event::subscription::ReactionTiming::AttackedSkills
    );
}

#[test]
fn received_attack_type_keeps_the_explicit_attacked_driver() {
    use crate::engine::{event::subscription::ReactionTiming, skill::rule::DefinitionKey};

    crate::test_support::init_config();
    let attack_type = DefinitionKey::new(53211, "HurtNumType");
    let attacked = DefinitionKey::new(22211, "BeAttacked");
    for (raw, key, timing) in [
        ("53211#2", attack_type, ReactionTiming::AfterHitObservers),
        ("53211#1&22211", attacked, ReactionTiming::ReleasedTargetHit),
    ] {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![4091]),
            TargetRequest::self_only(),
        );
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), raw);
        slot.compiled_route =
            ConditionRoute::compile_for_behavior(&slot.conditions, &slot.behavior.spec);

        assert_eq!(
            slot.compiled_subscriptions().unwrap(),
            [SubscriptionKey::new(EventKind::TargetAttacked, key).with_timing(timing)]
        );
    }
}

#[test]
fn exact_none_condition_keeps_event_and_enter_battle_static_routes() {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 55,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::EnterBattle),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());

    assert_eq!(
        slot.compiled_subscriptions().unwrap(),
        vec![
            SubscriptionKey::new(
                EventKind::EntityEntered,
                crate::engine::skill::rule::DefinitionKey::new(55, "None"),
            ),
            SubscriptionKey::new(
                EventKind::EntityTransformed,
                crate::engine::skill::rule::DefinitionKey::new(55, "None"),
            ),
        ]
    );
    assert_eq!(
        slot.compiled_setup_keys(SetupStage::OpeningSync, 0)
            .unwrap(),
        vec![crate::engine::skill::rule::DefinitionKey::new(55, "None")]
    );
}

#[test]
fn defender_entry_condition_routes_each_behavior_to_the_same_activation() {
    use crate::engine::fight::rules::Side;

    for behavior in [
        ParsedBehavior::new(1, "AddBuff", vec![722501]),
        ParsedBehavior::new(50010, "DirectUseGroupAndStarSkill", vec![2, 1]),
    ] {
        let mut slot = SkillEffectSlot::new(behavior, TargetRequest::self_only());
        slot.condition_target = slot.target.clone();
        slot.conditions = vec![ParsedCondition {
            opcode: 55,
            type_name: "None".to_owned(),
            kind: ParsedConditionKind::None(NoneMode::EnterBattle),
            raw_args: Vec::new(),
        }];
        slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
        for (version, side, stage) in [
            (
                FightVersion::V7,
                Side::Defender,
                SetupStage::DefenderEntryActivation,
            ),
            (FightVersion::V6, Side::Defender, SetupStage::OpeningSync),
            (FightVersion::V7, Side::Attacker, SetupStage::OpeningSync),
        ] {
            for candidate in [SetupStage::OpeningSync, SetupStage::DefenderEntryActivation] {
                let keys = slot
                    .compiled_setup_keys_for_owner(
                        candidate,
                        0,
                        version,
                        Some(side.team_type()),
                        crate::engine::entity::passive::PassiveSourceKind::Unknown,
                    )
                    .unwrap();
                if candidate == stage {
                    assert_eq!(
                        keys,
                        [crate::engine::skill::rule::DefinitionKey::new(55, "None")]
                    );
                } else {
                    assert!(keys.is_empty());
                }
            }
        }
        assert!(
            slot.compiled_setup_keys(SetupStage::DefenderEntryActivation, 0)
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn predicate_companion_setup_only_drives_slots_without_an_explicit_driver() {
    crate::test_support::init_config();
    let mut predicate_only = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    predicate_only.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "19002#437211");
    predicate_only.compiled_route =
        ConditionRoute::compile(&predicate_only.conditions, Default::default());

    let mut driven = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    driven.conditions =
        crate::engine::skill::condition::parse_conditions(config::configs::get(), "5&19002#437211");
    driven.compiled_route = ConditionRoute::compile(&driven.conditions, Default::default());

    assert_eq!(
        predicate_only
            .compiled_setup_keys(SetupStage::EnterFight, 0)
            .unwrap(),
        vec![crate::engine::skill::rule::DefinitionKey::new(
            19002,
            "HasBuffId"
        )]
    );
    assert_eq!(
        driven
            .compiled_setup_keys(SetupStage::EnterFight, 0)
            .unwrap(),
        vec![crate::engine::skill::rule::DefinitionKey::new(
            5,
            "EnterFight"
        )]
    );
}

#[test]
fn unsupported_condition_disables_only_its_slot() {
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(1, "AddBuff", Vec::new()),
        TargetRequest::self_only(),
    );
    slot.compiled_route = Err(RouteError::UnregisteredExactKey {
        opcode: 999,
        type_name: "FutureCondition".to_owned(),
    });

    assert!(slot.compiled_subscriptions().unwrap().is_empty());
    assert!(
        slot.compiled_setup_keys(SetupStage::BattleStart, 0)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn active_buff_presence_routes_purify_x_after_hit() {
    crate::test_support::init_config();
    let purify = |raw| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::new(20020, "PurifyX", vec![1, 2, 6]),
            TargetRequest::self_only(),
        );
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), raw);
        slot.compiled_route =
            ConditionRoute::compile_for_behavior(&slot.conditions, &slot.behavior.spec);
        slot
    };

    let standalone = purify("19210#31570007");
    assert_eq!(standalone.active_phases().unwrap(), [SkillPhase::AfterHit]);
    assert_eq!(
        purify("19210#31570007&208").active_phases().unwrap(),
        [SkillPhase::AfterDamage]
    );
    assert_eq!(
        purify("19210#31570007!").active_phases().unwrap(),
        [SkillPhase::AfterHit]
    );

    let mut catalog = crate::engine::skill::effect::SkillEffectCatalog::default();
    catalog.extend_roots_and_warn(config::configs::get(), [31570124], []);
    let effect = catalog.get(31570124).unwrap();
    let slot_phases = effect
        .slots
        .iter()
        .map(|slot| (slot.behavior.spec.key.opcode, slot.active_phases().unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        slot_phases,
        vec![
            (20001, vec![SkillPhase::AfterDamage]),
            (20020, vec![SkillPhase::AfterHit]),
            (50014, vec![SkillPhase::AfterHit]),
        ]
    );
}

#[test]
fn add_buff_with_bare_condition_212_routes_to_active_completion() {
    crate::test_support::init_config();
    let compiled_slot = |raw| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::new(1, "AddBuff", vec![306602071]),
            TargetRequest::self_only(),
        );
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), raw);
        slot.compiled_route =
            ConditionRoute::compile_for_behavior(&slot.conditions, &slot.behavior.spec);
        slot
    };

    let bare_212 = compiled_slot("212");
    assert_eq!(
        bare_212.completion().unwrap(),
        Some(SubscriptionKey::new(
            EventKind::AllyAction,
            crate::engine::skill::rule::DefinitionKey::new(212, "None"),
        ))
    );
    assert!(bare_212.active_phases().unwrap().is_empty());

    let compound = compiled_slot("212&203");
    assert_eq!(compound.completion().unwrap(), None);
}

#[test]
fn round_end_event_slot_distinguishes_round_end_triggers_from_active_slots() {
    crate::test_support::init_config();
    let compiled_slot = |raw| {
        let mut slot = SkillEffectSlot::new(
            ParsedBehavior::new(
                60183,
                "SupplyShield2",
                vec![116385677, 101, 200, 0, 101, 1000],
            ),
            TargetRequest::self_only(),
        );
        slot.conditions =
            crate::engine::skill::condition::parse_conditions(config::configs::get(), raw);
        slot.compiled_route =
            ConditionRoute::compile_for_behavior(&slot.conditions, &slot.behavior.spec);
        slot
    };

    assert!(
        compiled_slot("535304#116385672#5")
            .is_round_end_event_slot()
            .unwrap()
    );
    assert!(
        compiled_slot("535304#116385672#1&535304#116385672#2！")
            .is_round_end_event_slot()
            .unwrap()
    );
    assert!(!compiled_slot("").is_round_end_event_slot().unwrap());
    assert!(
        !compiled_slot("535203#116385672#5")
            .is_round_end_event_slot()
            .unwrap()
    );
    assert!(!compiled_slot("2081").is_round_end_event_slot().unwrap());
}

#[test]
fn disjoined_buff_id_add_conditions_subscribe_to_buff_added_reactivation() {
    crate::test_support::init_config();
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::new(50012, "DirectUseSkillNoAct", vec![3180251, 1]),
        TargetRequest::self_only(),
    );
    slot.conditions = crate::engine::skill::condition::parse_conditions(
        config::configs::get(),
        "10#91130031|10#91130032|10#91130038|10#91130039",
    );
    slot.compiled_route =
        ConditionRoute::compile_for_behavior(&slot.conditions, &slot.behavior.spec);

    let events = slot
        .compiled_subscriptions()
        .unwrap()
        .into_iter()
        .map(|key| key.event)
        .collect::<Vec<_>>();
    assert!(events.contains(&EventKind::BuffChanged));
    assert!(events.contains(&EventKind::BuffAdded));
}
