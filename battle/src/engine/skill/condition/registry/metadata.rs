use super::*;

pub const fn definition(
    opcode: i32,
    type_name: &'static str,
    parse: Parser,
    metadata: ConditionMetadata,
) -> ConditionDefinition {
    ConditionDefinition {
        key: DefinitionKey::new(opcode, type_name),
        parse,
        strict_arguments: metadata.strict_arguments,
        role: metadata.role,
        qualified_drivers: metadata.qualified_drivers,
        required_event_driver: metadata.required_event_driver,
        required_behaviors: metadata.required_behaviors,
        behavior_trigger: metadata.behavior_trigger,
        read_timing: metadata.read_timing,
        dependencies: metadata.dependencies,
        dependency_phase: metadata.dependency_phase,
        publication: metadata.publication,
        publication_rule: metadata.publication_rule,
        reaction_timing: metadata.reaction_timing,
        reaction_multiplicity: metadata.reaction_multiplicity,
        grouped_reaction_v7: metadata.grouped_reaction_v7,
        consequence: metadata.consequence,
        behavior_ownership: metadata.behavior_ownership,
        standalone_behavior: metadata.standalone_behavior,
        filters_behavior_targets: metadata.filters_behavior_targets,
        repeats_per_share_recipient: metadata.repeats_per_share_recipient,
        behavior_target_order: metadata.behavior_target_order,
        behavior_target_source: metadata.behavior_target_source,
        child_target_source: metadata.child_target_source,
        reaction_observer_scope: metadata.reaction_observer_scope,
        reaction_frame_source: metadata.reaction_frame_source,
        reaction_frame_target: metadata.reaction_frame_target,
        reaction_frame_scope: metadata.reaction_frame_scope,
        shows_empty_cast: metadata.shows_empty_cast,
        opens_field_level_grant: metadata.opens_field_level_grant,
        skill_action_observer: metadata.skill_action_observer,
        skill_action_trigger: metadata.skill_action_trigger,
        attack_modifier_side: metadata.attack_modifier_side,
        companion_setup: metadata.companion_setup,
        defender_companion_setup: metadata.defender_companion_setup,
        reactivation_events: metadata.reactivation_events,
        setup_frame_scope: metadata.setup_frame_scope,
        setup_multiplicity: metadata.setup_multiplicity,
        opposing_array: metadata.opposing_array,
        defender_setup_after_power_clear: metadata.defender_setup_after_power_clear,
        round_start_card_behaviors: metadata.round_start_card_behaviors,
        opening_owner_eligibility: metadata.opening_owner_eligibility,
        attacker_setup_override: metadata.attacker_setup_override,
    }
}

pub const fn predicate(dependencies: &'static [EventKind]) -> ConditionMetadata {
    ConditionMetadata {
        role: ConditionRole::Predicate,
        strict_arguments: false,
        qualified_drivers: &[],
        required_event_driver: None,
        required_behaviors: &[],
        behavior_trigger: None,
        read_timing: ConditionReadTiming::Current,
        dependencies,
        dependency_phase: None,
        publication: PublicationPhase::AfterPublish,
        publication_rule: None,
        reaction_timing: ReactionTimingPolicy::Fixed(ReactionTiming::Immediate),
        reaction_multiplicity: ReactionMultiplicity::PerEvent,
        grouped_reaction_v7: None,
        consequence: ConsequencePolicy::Default,
        behavior_ownership: BehaviorOwnership::Skill,
        standalone_behavior: None,
        filters_behavior_targets: false,
        repeats_per_share_recipient: false,
        behavior_target_order: BehaviorTargetOrder::Resolved,
        behavior_target_source: BehaviorTargetSource::Resolved,
        child_target_source: ChildTargetSource::Behavior,
        reaction_observer_scope: ReactionObserverScope::AnySubscriber,
        reaction_frame_source: ReactionFrameSource::Subscriber,
        reaction_frame_target: ReactionFrameTarget::Counterparty,
        reaction_frame_scope: ReactionFrameScope::Subscriber,
        shows_empty_cast: false,
        opens_field_level_grant: false,
        skill_action_observer: SkillActionObserver::Actor,
        skill_action_trigger: SkillActionTriggerPolicy::Default,
        attack_modifier_side: None,
        companion_setup: &[],
        defender_companion_setup: None,
        reactivation_events: &[],
        setup_frame_scope: SetupFrameScope::Entity,
        setup_multiplicity: SetupMultiplicity::PerSkill,
        opposing_array: None,
        defender_setup_after_power_clear: false,
        round_start_card_behaviors: &[],
        opening_owner_eligibility: OpeningOwnerEligibility::PlayerSide,
        attacker_setup_override: None,
    }
}

pub(super) const fn phased_predicate(
    dependencies: &'static [EventKind],
    phase: SkillPhase,
) -> ConditionMetadata {
    let mut metadata = predicate(dependencies);
    metadata.dependency_phase = Some(phase);
    metadata
}

pub const fn event_trigger(event: EventKind, phase: Option<SkillPhase>) -> ConditionMetadata {
    ConditionMetadata {
        role: ConditionRole::Trigger { event, phase },
        strict_arguments: false,
        qualified_drivers: &[],
        required_event_driver: None,
        required_behaviors: &[],
        behavior_trigger: None,
        read_timing: ConditionReadTiming::Current,
        dependencies: &[],
        dependency_phase: None,
        publication: PublicationPhase::AfterPublish,
        publication_rule: None,
        reaction_timing: ReactionTimingPolicy::Fixed(ReactionTiming::Immediate),
        reaction_multiplicity: ReactionMultiplicity::PerEvent,
        grouped_reaction_v7: None,
        consequence: ConsequencePolicy::Default,
        behavior_ownership: BehaviorOwnership::Skill,
        standalone_behavior: None,
        filters_behavior_targets: false,
        repeats_per_share_recipient: false,
        behavior_target_order: BehaviorTargetOrder::Resolved,
        behavior_target_source: BehaviorTargetSource::Resolved,
        child_target_source: ChildTargetSource::Behavior,
        reaction_observer_scope: ReactionObserverScope::AnySubscriber,
        reaction_frame_source: ReactionFrameSource::Subscriber,
        reaction_frame_target: ReactionFrameTarget::Counterparty,
        reaction_frame_scope: ReactionFrameScope::Subscriber,
        shows_empty_cast: false,
        opens_field_level_grant: false,
        skill_action_observer: SkillActionObserver::Actor,
        skill_action_trigger: SkillActionTriggerPolicy::Default,
        attack_modifier_side: None,
        companion_setup: &[],
        defender_companion_setup: None,
        reactivation_events: &[],
        setup_frame_scope: SetupFrameScope::Entity,
        setup_multiplicity: SetupMultiplicity::PerSkill,
        opposing_array: None,
        defender_setup_after_power_clear: false,
        round_start_card_behaviors: &[],
        opening_owner_eligibility: OpeningOwnerEligibility::PlayerSide,
        attacker_setup_override: None,
    }
}

pub const fn setup_route(
    stage: SetupStage,
    priority: i32,
    dependencies: &'static [EventKind],
) -> ConditionMetadata {
    ConditionMetadata {
        role: ConditionRole::Setup { stage, priority },
        strict_arguments: false,
        qualified_drivers: &[],
        required_event_driver: None,
        required_behaviors: &[],
        behavior_trigger: None,
        read_timing: ConditionReadTiming::Current,
        dependencies,
        dependency_phase: None,
        publication: PublicationPhase::AfterPublish,
        publication_rule: None,
        reaction_timing: ReactionTimingPolicy::Fixed(ReactionTiming::Immediate),
        reaction_multiplicity: ReactionMultiplicity::PerEvent,
        grouped_reaction_v7: None,
        consequence: ConsequencePolicy::Default,
        behavior_ownership: BehaviorOwnership::Skill,
        standalone_behavior: None,
        filters_behavior_targets: false,
        repeats_per_share_recipient: false,
        behavior_target_order: BehaviorTargetOrder::Resolved,
        behavior_target_source: BehaviorTargetSource::Resolved,
        child_target_source: ChildTargetSource::Behavior,
        reaction_observer_scope: ReactionObserverScope::AnySubscriber,
        reaction_frame_source: ReactionFrameSource::Subscriber,
        reaction_frame_target: ReactionFrameTarget::Counterparty,
        reaction_frame_scope: ReactionFrameScope::Subscriber,
        shows_empty_cast: false,
        opens_field_level_grant: false,
        skill_action_observer: SkillActionObserver::Actor,
        skill_action_trigger: SkillActionTriggerPolicy::Default,
        attack_modifier_side: None,
        companion_setup: &[],
        defender_companion_setup: None,
        reactivation_events: &[],
        setup_frame_scope: SetupFrameScope::Entity,
        setup_multiplicity: SetupMultiplicity::PerSkill,
        opposing_array: None,
        defender_setup_after_power_clear: false,
        round_start_card_behaviors: &[],
        opening_owner_eligibility: OpeningOwnerEligibility::PlayerSide,
        attacker_setup_override: None,
    }
}

pub(super) const fn strict_arguments(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.strict_arguments = true;
    metadata
}

pub(super) const fn per_owned_passive_v7(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.setup_multiplicity = SetupMultiplicity::PerOwnedPassiveV7;
    metadata
}

pub(super) const fn group_reaction_v7(
    behavior: BehaviorKind,
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.grouped_reaction_v7 = Some(behavior);
    metadata
}

pub(super) const fn defender_setup_after_power_clear(
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.defender_setup_after_power_clear = true;
    metadata
}

pub const fn opposing_array_setup(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.opposing_array = Some(OpposingArrayRoute::SetupBySide);
    metadata
}

pub const fn opposing_array_entrant(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.opposing_array = Some(OpposingArrayRoute::SetupPerEntrant);
    metadata
}

pub const fn opposing_array_event(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.opposing_array = Some(OpposingArrayRoute::Event);
    metadata
}

pub(super) const fn timed_array_deployment(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.publication_rule = Some(PublicationRule::TimedArrayDeployment);
    metadata
}

pub const fn before_publish(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.publication = PublicationPhase::BeforePublish;
    metadata
}

pub(super) const fn qualifies_drivers(
    mut metadata: ConditionMetadata,
    keys: &'static [DefinitionKey],
) -> ConditionMetadata {
    metadata.qualified_drivers = keys;
    metadata
}

pub(super) const fn requires_behaviors(
    mut metadata: ConditionMetadata,
    keys: &'static [DefinitionKey],
) -> ConditionMetadata {
    metadata.required_behaviors = keys;
    metadata
}

pub(super) const fn requires_event_driver(
    mut metadata: ConditionMetadata,
    event: EventKind,
) -> ConditionMetadata {
    metadata.required_event_driver = Some(event);
    metadata
}

pub(super) const fn behavior_trigger(
    mut metadata: ConditionMetadata,
    behavior: DefinitionKey,
    event: EventKind,
    phase: SkillPhase,
) -> ConditionMetadata {
    metadata.behavior_trigger = Some((
        behavior,
        ConditionRole::Trigger {
            event,
            phase: Some(phase),
        },
    ));
    metadata
}

pub const fn reads_action_start(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.read_timing = ConditionReadTiming::ActionStart;
    metadata
}

pub(super) const fn reads_psychube_target_at_action_start(
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.read_timing = ConditionReadTiming::PsychubeTargetAtActionStart;
    metadata
}

pub const fn after_skill(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::AfterSkill);
    metadata
}

pub(super) const fn after_each_hit(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.publication = PublicationPhase::AfterEachHit;
    metadata
}

pub(super) const fn cast_psychube(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::CastPsychube;
    metadata
}

pub const fn after_field_level_skill(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::AfterFieldLevelSkill;
    metadata
}

pub(super) const fn after_hit_observers(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::AfterHitObservers);
    metadata
}

pub const fn after_shared_hit(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::AfterSharedHit);
    metadata
}

pub(super) const fn released_target_hit(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::ReleasedTargetHit);
    metadata
}

pub(super) const fn after_settlement(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::AfterSettlement);
    metadata
}

pub const fn attacked_skills(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::AttackedSkills);
    metadata
}

pub(super) const fn received_target_count(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::ReceivedTargetCount;
    metadata
}

pub const fn hp_thresholds(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::HpThresholds);
    metadata
}

pub const fn after_action(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::AfterAction);
    metadata
}

pub const fn late_ally_action(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::Fixed(ReactionTiming::LateAllyAction);
    metadata
}

pub const fn psychube_after_action(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::PsychubeAfterActionV6;
    metadata
}

pub const fn battle_rule_after_shared_hit(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_timing = ReactionTimingPolicy::ByPassiveSource {
        psychube: ReactionTiming::AttackedSkills,
        battle_rule: ReactionTiming::AfterSharedHit,
        fallback: ReactionTiming::AttackedSkills,
    };
    metadata
}

pub const fn once_per_action(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_multiplicity = ReactionMultiplicity::OncePerAction;
    metadata
}

pub const fn once_per_event_batch(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_multiplicity = ReactionMultiplicity::OncePerEventBatch;
    metadata
}

pub const fn initial_critical_follow_up(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_trigger = SkillActionTriggerPolicy::InitialCriticalFollowUp;
    metadata
}

pub const fn attack_only(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_trigger = SkillActionTriggerPolicy::AttackOnly;
    metadata
}

pub const fn actions_only(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_trigger = SkillActionTriggerPolicy::ActionsOnly;
    metadata
}

pub const fn active_actions_only(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_trigger = SkillActionTriggerPolicy::ActiveActionsOnly;
    metadata
}

pub const fn skip_energy_cards(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_trigger = SkillActionTriggerPolicy::SkipEnergyCards;
    metadata
}

pub const fn psychube_requires_synchronization_damage(
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.skill_action_trigger = SkillActionTriggerPolicy::PsychubeRequiresSynchronizationDamage;
    metadata
}

pub const fn ally_action_buff_grant(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.consequence = ConsequencePolicy::AllyActionBuffGrant;
    metadata
}

pub const fn latest_holder_grant(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.consequence = ConsequencePolicy::LatestHolderGrant;
    metadata
}

pub const fn matching_buff_act_owns_behavior(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.behavior_ownership = BehaviorOwnership::MatchingBuffAct;
    metadata
}

pub(super) const fn bloodtithe_gain(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.standalone_behavior = Some(DefinitionKey::new(60107, "ProgressChange"));
    metadata
}

pub(super) const fn team_buff_layer_reward(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.standalone_behavior = Some(DefinitionKey::new(1, "AddBuff"));
    reaction_targets_owner(metadata)
}

pub const fn repeats_per_share_recipient(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.repeats_per_share_recipient = true;
    metadata
}

pub const fn filters_behavior_targets(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.filters_behavior_targets = true;
    metadata.behavior_target_order = BehaviorTargetOrder::EntityIdentityMap;
    metadata
}

pub const fn orders_behavior_targets(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.behavior_target_order = BehaviorTargetOrder::EntityIdentityMap;
    metadata
}

pub const fn uses_active_skill_targets(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.behavior_target_source = BehaviorTargetSource::ActiveSkillTargets;
    metadata
}

pub const fn uses_active_skill_target_group(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.behavior_target_source = BehaviorTargetSource::ActiveSkillTargetGroup;
    metadata
}

pub(super) const fn uses_inherited_skill_targets(
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.behavior_target_source = BehaviorTargetSource::InheritedSkillTargets;
    metadata
}

pub const fn uses_hit_targets(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.behavior_target_source = BehaviorTargetSource::HitTargets;
    metadata
}

pub const fn uses_event_subject(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.behavior_target_source = BehaviorTargetSource::EventSubject;
    metadata
}

pub const fn child_targets_event(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.child_target_source = ChildTargetSource::Event;
    metadata
}

pub(super) const fn moxie_spend_targets(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::Owner;
    metadata.child_target_source = ChildTargetSource::MoxieSpender;
    metadata
}

pub const fn reaction_targets_owner(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::Owner;
    metadata
}

pub(super) const fn enemy_buff_family_self_grant(
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::EnemyBuffFamilySelfGrant;
    metadata
}

pub(super) const fn self_origin_damage_targets(
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::SelfOriginDamage;
    metadata
}

pub const fn reaction_targets_owner_on_side(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::OwnerOnSide;
    metadata
}

pub const fn reaction_targets_event(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::EventTarget;
    metadata
}

pub const fn reaction_targets_event_source(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::EventSource;
    metadata
}

pub const fn event_target_observes(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_observer_scope = ReactionObserverScope::EventTarget;
    metadata
}

pub const fn condition_target_observes(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_observer_scope = ReactionObserverScope::ConditionTarget;
    metadata
}

pub const fn side_reaction_frame(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_source = ReactionFrameSource::Side;
    metadata
}

pub const fn reaction_targets_causing_frame(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::CausingFrame;
    metadata
}

pub(super) const fn reaction_targets_delegated_anchor(
    mut metadata: ConditionMetadata,
) -> ConditionMetadata {
    metadata.reaction_frame_target = ReactionFrameTarget::DelegatedAnchor;
    metadata
}

pub const fn in_causing_frame(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_scope = ReactionFrameScope::Causing;
    metadata
}

pub const fn in_independent_frame(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_scope = ReactionFrameScope::Independent;
    metadata
}

pub const fn in_shared_independent_frame(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_scope = ReactionFrameScope::SharedIndependent;
    metadata
}

pub const fn opens_field_level_grant(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.opens_field_level_grant = true;
    metadata
}

pub const fn shows_empty_cast(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.shows_empty_cast = true;
    metadata
}

pub const fn in_event_sibling_frame(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.reaction_frame_scope = ReactionFrameScope::EventSibling;
    metadata
}

pub const fn attack_target_observes(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_observer = SkillActionObserver::AttackTarget;
    metadata
}

pub const fn opposing_target_observes(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_observer = SkillActionObserver::OpposingTarget;
    metadata
}

pub const fn team_observes(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_observer = SkillActionObserver::Team;
    metadata
}

pub const fn opposing_team_observes(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.skill_action_observer = SkillActionObserver::OpposingTeam;
    metadata
}

pub const fn incoming_attack_modifier(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.attack_modifier_side = Some(AttackModifierSide::IncomingTarget);
    metadata
}

pub const fn companion_setup(
    mut metadata: ConditionMetadata,
    routes: &'static [(SetupStage, i32)],
) -> ConditionMetadata {
    metadata.companion_setup = routes;
    metadata
}

pub(super) const fn with_defender_companion_setup(
    mut metadata: ConditionMetadata,
    stage: SetupStage,
    priority: i32,
) -> ConditionMetadata {
    metadata.defender_companion_setup = Some((stage, priority));
    metadata
}

pub const fn reactivates_on(
    mut metadata: ConditionMetadata,
    events: &'static [EventKind],
) -> ConditionMetadata {
    metadata.reactivation_events = events;
    metadata
}

pub const fn setup_in_side_frame(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.setup_frame_scope = SetupFrameScope::Side;
    metadata
}

pub const fn opening_owner_both_sides(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.opening_owner_eligibility = OpeningOwnerEligibility::BothSides;
    metadata
}

pub(super) const fn late_round_start_card(
    mut metadata: ConditionMetadata,
    behaviors: &'static [DefinitionKey],
) -> ConditionMetadata {
    metadata.round_start_card_behaviors = behaviors;
    metadata
}

pub(super) const fn with_attacker_setup_override(
    mut metadata: ConditionMetadata,
    stage: SetupStage,
    priority: i32,
) -> ConditionMetadata {
    metadata.attacker_setup_override = Some((stage, priority));
    metadata
}

pub const fn opening_buff_maintenance(mut metadata: ConditionMetadata) -> ConditionMetadata {
    metadata.opening_owner_eligibility = OpeningOwnerEligibility::BuffMaintenance;
    metadata
}
