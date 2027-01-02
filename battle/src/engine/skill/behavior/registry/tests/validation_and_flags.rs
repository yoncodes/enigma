use super::*;
use crate::engine::{
    event::kind::EventKind,
    skill::{
        action::SkillPhase,
        behavior::classify::{BehaviorKind, BehaviorSpec},
    },
};

#[test]
fn conduit_rate_runs_after_the_attack_start_reactions() {
    let definition = find_key(100030, "TwinsUpByCounter").unwrap();

    assert_eq!(definition.condition_route_override, None);
    assert_eq!(definition.phase, SkillPhase::Immediate);
}

#[test]
fn summon_routes_opening_buff_gates_to_source_opening() {
    use crate::engine::skill::effect::SkillEffectCatalog;

    crate::test_support::init_config();
    let definition = find_key(60008, "Summon").unwrap();
    let Some(ConditionRouteOverride::Triggers(triggers)) = definition.condition_route_override
    else {
        panic!(
            "expected ConditionRouteOverride::Triggers on Summon, got {:?}",
            definition.condition_route_override
        );
    };
    assert_eq!(
        triggers,
        &[
            crate::engine::skill::rule::route::ConditionTrigger {
                key: DefinitionKey::new(57201, "NoBuffId"),
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::SourceOpening),
            },
            crate::engine::skill::rule::route::ConditionTrigger {
                key: DefinitionKey::new(19201, "HasBuffId"),
                event: EventKind::SkillAction,
                phase: Some(SkillPhase::SourceOpening),
            },
        ]
    );

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [109400108], []);
    assert!(
        catalog.issues(109400108).is_empty(),
        "unexpected catalog issues for 109400108: {:?}",
        catalog.issues(109400108)
    );
    let effect = catalog.get(109400108).unwrap();
    for slot in &effect.slots[..5] {
        assert_eq!(
            slot.active_phases().unwrap(),
            vec![SkillPhase::SourceOpening]
        );
    }
}

#[test]
fn attack_start_damage_precedes_the_casts_energy_consumption() {
    use crate::engine::skill::{condition::parse_conditions, rule::route::ConditionRoute};

    crate::test_support::init_config();
    let db = config::configs::get();
    let phase = |condition, behavior| {
        let conditions = parse_conditions(db, condition);
        let route = ConditionRoute::compile_for_behavior(&conditions, &behavior).unwrap();
        route.branches[0].subscriptions()[0].phase
    };

    assert_eq!(
        phase("501201", BehaviorSpec::new(30014, "OriginDamage")),
        Some(SkillPhase::SourceOpening)
    );
    assert_eq!(
        phase("203", BehaviorSpec::new(100031, "TwinsPowerUp")),
        Some(SkillPhase::Immediate)
    );
    assert_eq!(
        phase(
            "501201",
            BehaviorSpec::new(60065, "AttrFixByBurnLayerAndExtraBurnHurt")
        ),
        Some(SkillPhase::Immediate)
    );
}

#[test]
fn channel_duration_reduction_keeps_its_exact_identity_and_phase() {
    let definition = find_key(60094, "ReduceCastChannelCount").unwrap();
    let supports = definition.supports.unwrap();

    assert_eq!(definition.kind, BehaviorKind::ReduceCastChannelCount);
    assert_eq!(definition.phase, BehaviorPhase::AfterDamage);
    assert!(supports(&ParsedBehavior::new(
        60094,
        "ReduceCastChannelCount",
        vec![31000131, 1],
    )));
    assert!(!supports(&ParsedBehavior::new(
        60094,
        "ReduceCastChannelCount",
        vec![31000131, -1],
    )));
    assert!(find_key(60094, "ReduceCastChannelCount2").is_none());
}

#[test]
fn attribute_damage_is_an_exact_targeted_genesis_route() {
    let definition = find_key(10006, "Damage").unwrap();
    let supported = ParsedBehavior::from_spec(
        BehaviorSpec::new(10006, "Damage"),
        vec![1, crate::engine::entity::attr::AttrId::Hp.id(), 100],
        Vec::new(),
    );

    assert!(definition.destination);
    assert!(definition.supports.unwrap()(&supported));
    for args in [
        vec![0, crate::engine::entity::attr::AttrId::Hp.id(), 0],
        vec![1, crate::engine::entity::attr::AttrId::Attack.id(), 100],
        vec![2, crate::engine::entity::attr::AttrId::Hp.id(), 200],
        vec![3, crate::engine::entity::attr::AttrId::Attack.id(), 200],
        vec![1, 101, -1],
        vec![0, 101],
        vec![0, 101, 80, 1],
    ] {
        assert!(!definition.supports.unwrap()(&ParsedBehavior::from_spec(
            BehaviorSpec::new(10006, "Damage"),
            args,
            Vec::new(),
        )));
    }
    assert!(find_key(10006, "Damage2").is_none());
}

#[test]
fn bloodlust_requires_one_positive_damage_rate() {
    let definition = find_key(20010, "Bloodlust").unwrap();
    let supports = definition.supports.unwrap();
    let behavior = |args| ParsedBehavior::new(20010, "Bloodlust", args);

    assert!(supports(&behavior(vec![300])));
    assert!(!supports(&behavior(Vec::new())));
    assert!(!supports(&behavior(vec![300, 1])));
    assert!(!supports(&behavior(vec![0])));
    assert!(!supports(&behavior(vec![-1])));
}

#[test]
fn resource_driven_behaviors_validate_their_configured_operands() {
    let supports = |opcode, type_name, args, raw_args| {
        let behavior =
            ParsedBehavior::from_spec(BehaviorSpec::new(opcode, type_name), args, raw_args);
        find(&behavior).unwrap().supports.unwrap()(&behavior)
    };

    assert!(supports(
        60142,
        "ConsumePowerAddBuff",
        vec![2],
        vec!["2".into(), "31170011".into()]
    ));
    assert!(!supports(
        60142,
        "ConsumePowerAddBuff",
        vec![2],
        vec!["2".into(), "".into()]
    ));
    assert!(supports(60152, "AddEmitterEnergy", vec![6], Vec::new()));
    assert!(!supports(60152, "AddEmitterEnergy", vec![-1], Vec::new()));
    assert!(supports(
        60187,
        "AddPowerByCritCount",
        vec![2, 1],
        Vec::new()
    ));
    assert!(supports(
        60188,
        "ConsumePowerUseSkill",
        vec![2, 311701210],
        Vec::new()
    ));
    assert!(supports(
        60189,
        "AddEnergyToCard",
        vec![1, -1, 1],
        Vec::new()
    ));
    assert!(!supports(
        60189,
        "AddEnergyToCard",
        vec![1, 1, 1],
        Vec::new()
    ));
    assert!(supports(
        100004,
        "AddAdrenalineExPoint",
        vec![1],
        Vec::new()
    ));
    assert!(!supports(
        100004,
        "AddAdrenalineExPoint",
        vec![0],
        Vec::new()
    ));
    assert!(supports(100005, "Assassinate", Vec::new(), Vec::new()));
    assert!(!supports(100005, "Assassinate", vec![1], Vec::new()));
}

#[test]
fn card_consumption_reward_requires_three_rank_values_or_the_destroy_only_shape() {
    let supports = |raw_args: &[&str]| {
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(60222, "ConsumeCardAddBuff"),
            Vec::new(),
            raw_args.iter().map(|value| (*value).to_owned()).collect(),
        );
        find(&behavior)
            .and_then(|definition| definition.supports)
            .is_some_and(|supports| supports(&behavior))
    };

    assert!(supports(&["31280113", "20,30,50"]));
    assert!(supports(&["0", "0,0,0"]));
    assert!(!supports(&["31280113", "20,30"]));
    assert!(!supports(&["31280113", "20,0,50"]));
    assert!(!supports(&["0", "20,30,50"]));
    assert!(!supports(&["31280113", "20,30,50", "1"]));
    assert!(find_key(60222, "ConsumeCardAddBuff2").is_none());
}

#[test]
fn add_team_energy_is_parent_owned_only_during_setup() {
    let definition = find_key(60153, "AddTeamEnergy").unwrap();

    assert_eq!(definition.output_owner, OutputOwner::SetupParent);
    assert_eq!(
        definition.output_owner.resolve(None, true),
        OutputOwner::Parent
    );
    assert_eq!(
        definition.output_owner.resolve(None, false),
        OutputOwner::Skill
    );
}

#[test]
fn conduit_ex_point_is_owned_by_its_trigger() {
    let definition = find_key(60292, "AddDeviceExPoint").unwrap();

    assert_eq!(
        definition.output_owner,
        OutputOwner::SetupOrFinalSettlementParent
    );
    assert_eq!(
        definition.output_owner.resolve(None, true),
        OutputOwner::Parent
    );
    assert_eq!(
        definition
            .output_owner
            .resolve(Some(EventKind::RoundEndFinalSettlement), false),
        OutputOwner::Parent
    );
    assert_eq!(
        definition
            .output_owner
            .resolve(Some(EventKind::RoundEndAfterSideFinalExpiry), false),
        OutputOwner::Parent
    );
    assert_eq!(
        definition
            .output_owner
            .resolve(Some(EventKind::SkillAction), false),
        OutputOwner::Skill
    );
    assert_eq!(
        definition.output_owner.resolve(None, false),
        OutputOwner::Skill
    );
    assert_eq!(
        definition.reaction_frame_scope,
        Some(crate::engine::skill::condition::registry::ReactionFrameScope::Causing)
    );
}

#[test]
fn readiness_requires_and_runs_the_exact_argument_validator() {
    let valid = ParsedBehavior::from_spec(
        BehaviorSpec::new(60259, "SupplyShield2"),
        vec![31270012, 102, 1800, 0, 102, 6500, 201, 900],
        Vec::new(),
    );
    let malformed = ParsedBehavior::from_spec(
        BehaviorSpec::new(60259, "SupplyShield2"),
        vec![31270012, 102, 1800],
        Vec::new(),
    );
    let shield = find(&valid).unwrap();
    let add_buff = find_key(1, "AddBuff").unwrap();

    assert_eq!(add_buff.phase, BehaviorPhase::Immediate);
    assert!(shield.supports.is_some_and(|supports| supports(&valid)));
    assert!(!shield.supports.is_some_and(|supports| supports(&malformed)));
    assert!(
        add_buff
            .supports
            .is_some_and(|supports| supports(&ParsedBehavior::new(1, "AddBuff", vec![123])))
    );
    assert!(
        !add_buff
            .supports
            .is_some_and(|supports| supports(&ParsedBehavior::new(1, "AddBuff", Vec::new())))
    );
}

#[test]
fn field_transfer_behaviors_validate_grouped_marker_arguments() {
    let cases = [
        (
            60202,
            "AddSkillRateBySpecialCount",
            vec!["250", "31070111,31070121"],
        ),
        (
            60204,
            "AddBuffSpecialCount",
            vec!["5", "31070111,31070121,31070131"],
        ),
        (
            60205,
            "AddBuffAndAddSpecialCount",
            vec!["90071", "5", "1", "31070111,31070121,31070131"],
        ),
    ];

    for (opcode, type_name, raw_args) in cases {
        let behavior = ParsedBehavior::from_spec(
            BehaviorSpec::new(opcode, type_name),
            Vec::new(),
            raw_args.into_iter().map(str::to_owned).collect(),
        );
        assert!(
            find(&behavior)
                .and_then(|definition| definition.supports)
                .is_some_and(|supports| supports(&behavior))
        );
    }
}

#[test]
fn configured_skill_without_a_target_override_emits_once_per_slot() {
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(50012, "DirectUseSkillNoAct"),
        vec![434725, 1],
        Vec::new(),
    );

    assert_eq!(
        find(&behavior).unwrap().target_emission_mode,
        TargetEmissionMode::Once
    );
    assert_eq!(
        find(&behavior)
            .unwrap()
            .reaction_target(DefinitionKey::new(10, "BuffIdAdd")),
        Some(crate::engine::skill::condition::registry::ReactionFrameTarget::Owner)
    );
    assert_eq!(
        find(&behavior)
            .unwrap()
            .reaction_target(DefinitionKey::new(19210, "HasBuffId")),
        None
    );
}

#[test]
fn add_buff_duration_uses_the_normal_per_target_owner() {
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60145, "AddBuffDuration"),
        vec![5001, 3],
        Vec::new(),
    );

    assert_eq!(
        find(&behavior).unwrap().target_emission_mode,
        TargetEmissionMode::Each
    );
}

#[test]
fn heal_and_after_hit_consequence_flags_are_declared_on_their_entries() {
    let mut heals = definitions()
        .filter(|definition| definition.heals)
        .map(|definition| definition.key.opcode)
        .collect::<Vec<_>>();
    heals.sort_unstable();
    assert_eq!(
        heals,
        [
            20001, 20012, 20016, 20018, 60179, 60209, 60232, 60309, 90001
        ]
    );
    let mut consequences = definitions()
        .filter_map(|definition| {
            definition
                .after_hit_consequence
                .map(|policy| (definition.key.opcode, policy))
        })
        .collect::<Vec<_>>();
    consequences.sort_unstable_by_key(|(opcode, _)| *opcode);
    assert_eq!(
        consequences,
        [
            (
                50008,
                crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCast
            ),
            (
                60010,
                crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCastCleanup
            ),
            (
                60223,
                crate::engine::skill::condition::registry::ConsequencePolicy::AfterHitCast
            ),
        ]
    );
}

#[test]
fn only_bloodlust_replaces_the_generic_leech() {
    let replacing = definitions()
        .filter(|definition| definition.replaces_generic_leech)
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(replacing, [DefinitionKey::new(20010, "Bloodlust")]);
}

#[test]
fn only_the_magic_circle_condition_opens_a_field_level_grant() {
    let opening = crate::engine::skill::condition::registry::definitions()
        .filter(|definition| definition.opens_field_level_grant)
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(opening, [DefinitionKey::new(711039, "AddMagicCircle")]);
}

#[test]
fn only_add_ex_point_defers_its_self_overflow_storage() {
    let deferring = definitions()
        .filter(|definition| definition.defers_self_overflow_storage)
        .map(|definition| definition.key)
        .collect::<Vec<_>>();
    assert_eq!(deferring, [DefinitionKey::new(20002, "AddExPoint")]);
}

#[test]
fn hero_and_cloth_behavior_argument_validators_accept_witnessed_shapes_and_reject_invalid() {
    let supports = |opcode, name| {
        find_key(opcode, name)
            .and_then(|definition| definition.supports)
            .expect("validator registered")
    };
    let with_raw = |opcode, name, args: Vec<i32>, raw: &[&str]| {
        ParsedBehavior::from_spec(
            BehaviorSpec::new(opcode, name),
            args,
            raw.iter().map(|s| (*s).to_string()).collect(),
        )
    };

    // 60002 AddUniversalCard: [rank=1, count>0]; rank 2 fails loud.
    let universal = supports(60002, "AddUniversalCard");
    assert!(universal(&with_raw(
        60002,
        "AddUniversalCard",
        vec![1, 1],
        &["1", "1"]
    )));
    assert!(universal(&with_raw(
        60002,
        "AddUniversalCard",
        vec![1, 2],
        &["1", "2"]
    )));
    assert!(!universal(&with_raw(
        60002,
        "AddUniversalCard",
        vec![2, 1],
        &["2", "1"]
    )));
    assert!(!universal(&with_raw(
        60002,
        "AddUniversalCard",
        vec![1, 0],
        &["1", "0"]
    )));
    assert!(!universal(&with_raw(
        60002,
        "AddUniversalCard",
        vec![1, 1],
        &["1", "1", "extra"]
    )));

    // 60244 CrystalAddCardRank: [all_rate>0, focus_rate>0, crystal_type in 1..=3]
    let crystal = supports(60244, "CrystalAddCardRank");
    assert!(crystal(&with_raw(
        60244,
        "CrystalAddCardRank",
        vec![1200, 1200, 1],
        &["1200", "1200", "1"]
    )));
    assert!(crystal(&with_raw(
        60244,
        "CrystalAddCardRank",
        vec![1500, 1500, 3],
        &["1500", "1500", "3"]
    )));
    assert!(!crystal(&with_raw(
        60244,
        "CrystalAddCardRank",
        vec![1500, 1500, 9],
        &["1500", "1500", "9"]
    )));
    assert!(!crystal(&with_raw(
        60244,
        "CrystalAddCardRank",
        vec![0, 1500, 1],
        &["0", "1500", "1"]
    )));
    assert!(!crystal(&with_raw(
        60244,
        "CrystalAddCardRank",
        vec![1500, 1500, 1],
        &["1500", "1500", "1", "0"]
    )));

    // 60074 CatapultBuff: 6 positive args (hop_count >= 0)
    let catapult = supports(60074, "CatapultBuff");
    assert!(catapult(&with_raw(
        60074,
        "CatapultBuff",
        vec![1, 2, 3, 30980111, 1, 2],
        &["1", "2", "3", "30980111", "1", "2"]
    )));
    assert!(!catapult(&with_raw(
        60074,
        "CatapultBuff",
        vec![1, 2, -1, 30980111, 1, 2],
        &["1", "2", "-1", "30980111", "1", "2"]
    )));
    assert!(!catapult(&with_raw(
        60074,
        "CatapultBuff",
        vec![1, 2, 3, 30980111, 1, 2],
        &["1", "2", "3", "30980111", "1", "2", "0"]
    )));

    // 60110 PoisonConvertToTargetBuff & 60111 ConsumePoisonSettleDeadlyPoison
    let convert = supports(60110, "PoisonConvertToTargetBuff");
    assert!(convert(&with_raw(
        60110,
        "PoisonConvertToTargetBuff",
        vec![4, 31040001],
        &["4", "31040001"]
    )));
    assert!(!convert(&with_raw(
        60110,
        "PoisonConvertToTargetBuff",
        vec![0, 31040001],
        &["0", "31040001"]
    )));
    assert!(!convert(&with_raw(
        60110,
        "PoisonConvertToTargetBuff",
        vec![4, 31040001],
        &["4", "31040001", "1"]
    )));

    let consume_poison = supports(60111, "ConsumePoisonSettleDeadlyPoison");
    assert!(consume_poison(&with_raw(
        60111,
        "ConsumePoisonSettleDeadlyPoison",
        vec![3],
        &["3"]
    )));
    assert!(!consume_poison(&with_raw(
        60111,
        "ConsumePoisonSettleDeadlyPoison",
        vec![0],
        &["0"]
    )));
    assert!(!consume_poison(&with_raw(
        60111,
        "ConsumePoisonSettleDeadlyPoison",
        vec![3],
        &["3", "1"]
    )));

    // 60035 ConsumeBuffAttrFix: supports amount=0/delta>0, amount>0/delta=0, and both>0; rejects (0,0) and unknown attr.
    let attr_fix = supports(60035, "ConsumeBuffAttrFix");
    assert!(attr_fix(&with_raw(
        60035,
        "ConsumeBuffAttrFix",
        vec![90071, 10, 213, 500],
        &["90071", "10", "213", "500"]
    )));
    assert!(attr_fix(&with_raw(
        60035,
        "ConsumeBuffAttrFix",
        vec![90071, 0, 213, 500],
        &["90071", "0", "213", "500"]
    )));
    assert!(attr_fix(&with_raw(
        60035,
        "ConsumeBuffAttrFix",
        vec![90071, 10, 213, 0],
        &["90071", "10", "213", "0"]
    )));
    assert!(!attr_fix(&with_raw(
        60035,
        "ConsumeBuffAttrFix",
        vec![90071, 0, 213, 0],
        &["90071", "0", "213", "0"]
    )));
    assert!(!attr_fix(&with_raw(
        60035,
        "ConsumeBuffAttrFix",
        vec![90071, 10, 99999, 500],
        &["90071", "10", "99999", "500"]
    )));
    assert!(!attr_fix(&with_raw(
        60035,
        "ConsumeBuffAttrFix",
        vec![90071, 10, 213, 500],
        &["90071", "10", "213", "500", "1"]
    )));

    // 60038 OriginDamageFromInjuryBankBuff & 60040 ClearInjuryBankBuffOriginDamage
    let bank_dmg = supports(60038, "OriginDamageFromInjuryBankBuff");
    assert!(bank_dmg(&with_raw(
        60038,
        "OriginDamageFromInjuryBankBuff",
        vec![1800],
        &["1800"]
    )));
    assert!(!bank_dmg(&with_raw(
        60038,
        "OriginDamageFromInjuryBankBuff",
        vec![0],
        &["0"]
    )));
    assert!(!bank_dmg(&with_raw(
        60038,
        "OriginDamageFromInjuryBankBuff",
        vec![1800],
        &["1800", "0"]
    )));

    let clear_bank = supports(60040, "ClearInjuryBankBuffOriginDamage");
    assert!(clear_bank(&with_raw(
        60040,
        "ClearInjuryBankBuffOriginDamage",
        vec![10000, 1, 0],
        &["10000", "1", "0"]
    )));
    assert!(clear_bank(&with_raw(
        60040,
        "ClearInjuryBankBuffOriginDamage",
        vec![0, 1, 0],
        &["0", "1", "0"]
    )));
    assert!(!clear_bank(&with_raw(
        60040,
        "ClearInjuryBankBuffOriginDamage",
        vec![10000, 0, 0],
        &["10000", "0", "0"]
    )));
    assert!(!clear_bank(&with_raw(
        60040,
        "ClearInjuryBankBuffOriginDamage",
        vec![10000, 1, 1],
        &["10000", "1", "1"]
    )));
    assert!(!clear_bank(&with_raw(
        60040,
        "ClearInjuryBankBuffOriginDamage",
        vec![-1, 1, 0],
        &["-1", "1", "0"]
    )));
}
