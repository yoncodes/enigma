macro_rules! buff_act_definitions {
    (
        $(
            ($id:literal $(as $name:ident)?, $type_name:literal) => $kind:ident
            $(, effect_time_subscription: $effect_time_subscription:expr)?
            $(, event: $event:expr)?
            $(, phase: $phase:ident)?
            $(, events: [$($events:expr),*])?
            $(, transactions: [$($transaction_events:expr),*])?
            $(, transaction_wire_markers: [$($transaction_wire_marker_events:expr),*])?
            $(, setup: [$($stage:ident($priority:expr)),*])?
            $(, side_subscriber_setup: [$($side_subscriber_stage:ident($side_subscriber_priority:expr)),*])?
            $(, root_subscriber_setup: [$($root_subscriber_stage:ident($root_subscriber_priority:expr)),*])?
            $(, mechanic_setup: [$($mechanic_stage:ident($mechanic_priority:expr)),*])?
            $(, root_mechanic_setup: [$($root_mechanic_stage:ident($root_mechanic_priority:expr)),*])?
            $(, independent_setup: [$($independent_stage:ident($independent_priority:expr, $setup_order:expr)),*])?
            $(, publication: $publication:ident)?
            $(, publications: [$($publication_event:expr => $event_phase:ident),*])?
            $(, frame: $frame:ident)?
            $(, source: $source:ident)?
            $(, team: $team:ident)?
            $(, actor: $actor:ident)?
            $(, timing: $timing:ident)?
            $(, timings: [$($timing_event:expr => $event_timing:ident),*])?
            $(, timing_override: $timing_override:expr)?
            $(, opening_round_start: $opening_round_start:expr)?
            $(, recurring_round_start: $recurring_round_start:expr)?
            $(, multiplicity: $multiplicity:ident)?
            $(, trigger_child_uid: $trigger_child_uid:expr)?
            $(, defeating_hit_receipt: $receipt_event:expr => $defeating_hit_receipt:expr)?
            $(, owns_duration: $owns_duration:expr)?
            $(, non_attack_duration: ($duration_stage:expr, $duration_phase:ident))?
            $(, stat_read: $stat_read:ident)?
            $(, runtime_marker: $marker_position:ident($marker_target:ident $(, $marker_effect_type:expr)?))?
            $(, runtime: $runtime:expr)?
            $(, scoped_runtime: $scoped_runtime:expr)?
            $(, after_settlement_runtime: $after_settlement_runtime:expr)?
            $(, fallible_scoped_runtime: $fallible_scoped_runtime:expr)?
            $(, transaction: $transaction:expr)?
            $(, replacement_publication: $replacement_publication:ident)?
            $(, expiry_publications: [$(($expiry_stage:expr, $expiry_attr:ident) => $expiry_phase:ident),*])?
            $(, setup_handler: $setup_handler:expr)?
            $(, supports: $supports:expr)?
            $(, raw_supports: $raw_supports:expr)?
            $(, parser: $parser:expr)?
            $(, references: $references:expr)?
            $(, attack_replacement: $attack_replacement:expr)?
            $(, hp_loss_state: $hp_loss_state:expr)?
            $(, shield_hit: $shield_time:path => ($shield_hit:expr, $shield_cast_admission:expr))?
            $(, riposte_damage: ($riposte_time:expr, $riposte_condition:expr))?
            $(, reserve_promotion: $reserve_event:path => $reserve_promotion:expr)?
            $(, state_consumer: $state_consumer:expr)?
            $(, card_block: $card_block:ident)?
            $(, blocks_passive_rules: $blocks_passive_rules:expr)?
            $(, blocks_ex_skill_gain: $blocks_ex_skill_gain:expr)?
            $(, reapply_uid_reservations: $reapply_uid_reservations:literal)?
            $(, timed_apply_uid_reservations: $timed_apply_uid_reservations:literal)?
            $(, initial_common_params: $initial_common_params:literal)?
            $(, grant_params: $grant_params:ident)?
            $(, defeating_hit_charge: $defeating_hit_charge:expr)?
            $(, healing_taken: $healing_taken:expr)?
            $(, effect_route: ($route_time:expr, $route_condition:expr))?
            $(, initial_state: $initial_state:ident)?
            $(, description_required: $description_required:expr)?
            $(, carrier_support: $carrier_support:expr)?
            $(, completion_gap: $completion_gap:literal)?
            $(, wire: ($wire:expr))?
        );*
        $(;)?
    ) => {
        $($(pub(crate) const $name: DefinitionKey = DefinitionKey::new($id, $type_name);)?)*
        pub(super) const DEFINITIONS: &[BuffActDefinition] = &[
            $(BuffActDefinition {
                key: DefinitionKey::new($id, $type_name),
                kind: BuffActKind::$kind,
                runtime: BuffActRuntimeDefinition {
                    subscription: RuntimeSubscriptionSpec {
                        effect_time_subscription: buff_act_definitions!(@effect_time_subscription $($effect_time_subscription)?),
                        event_override: buff_act_definitions!(@event $($event)?),
                        phase_override: buff_act_definitions!(@phase $($phase)?),
                        events: &[$($($events),*)?],
                        team_scope: buff_act_definitions!(@team $($team)?),
                        actor_scope: buff_act_definitions!(@actor $($actor)?),
                        event_multiplicity: buff_act_definitions!(@multiplicity $($multiplicity)?),
                    },
                    schedule: RuntimeScheduleSpec {
                        publication: buff_act_definitions!(@publication $($publication)?),
                        publications: &[$($(($publication_event, PublicationPhase::$event_phase)),*)?],
                        reaction_timing: buff_act_definitions!(@timing $($timing)?),
                        timings: &[$($(($timing_event, ReactionTiming::$event_timing)),*)?],
                        timing_override: buff_act_definitions!(@timing_override $($timing_override)?),
                        round_start: RoundStartSchedule {
                            opening: buff_act_definitions!(@opening_round_start $($opening_round_start)?),
                            recurring: buff_act_definitions!(@recurring_round_start $($recurring_round_start)?),
                        },
                    },
                    frame: RuntimeFrameSpec {
                        frame_scope: buff_act_definitions!(@frame $($frame)?),
                        frame_source: buff_act_definitions!(@source $($source)?),
                        marker: buff_act_definitions!(@runtime_marker $($marker_position($marker_target $(, $marker_effect_type)?))?),
                        reserves_trigger_child_uid: buff_act_definitions!(@trigger_child_uid $($trigger_child_uid)?),
                    },
                    execution: RuntimeExecutionSpec {
                        handler: buff_act_definitions!(@runtime_handler ($($runtime)?) ($($scoped_runtime)?) ($($fallible_scoped_runtime)?)),
                        after_settlement_handler: buff_act_definitions!(@after_settlement_runtime $($after_settlement_runtime)?),
                        defeating_hit_receipt: buff_act_definitions!(@defeating_hit_receipt $($receipt_event => $defeating_hit_receipt)?),
                        owns_duration: buff_act_definitions!(@owns_duration $($owns_duration)?),
                        non_attack_duration: buff_act_definitions!(@non_attack_duration $($duration_stage => $duration_phase)?),
                    },
                },
                setup: BuffActSetupDefinition {
                    routes: buff_act_definitions!(@setup [$($($stage($priority)),*)?]),
                    frame_routes: &[
                        $($(SetupFrameRoute {
                            stage: SetupStage::$side_subscriber_stage,
                            priority: $side_subscriber_priority,
                            scope: SetupFrameScope::SideSubscriberFrame,
                            order: 0,
                        },)*)?
                        $($(SetupFrameRoute {
                            stage: SetupStage::$root_subscriber_stage,
                            priority: $root_subscriber_priority,
                            scope: SetupFrameScope::RootSubscriberFrame,
                            order: 0,
                        },)*)?
                        $($(SetupFrameRoute {
                            stage: SetupStage::$root_mechanic_stage,
                            priority: $root_mechanic_priority,
                            scope: SetupFrameScope::RootMechanicFrame,
                            order: 0,
                        },)*)?
                        $($(SetupFrameRoute {
                            stage: SetupStage::$mechanic_stage,
                            priority: $mechanic_priority,
                            scope: SetupFrameScope::MechanicFrame,
                            order: 0,
                        },)*)?
                        $($(SetupFrameRoute {
                            stage: SetupStage::$independent_stage,
                            priority: $independent_priority,
                            scope: SetupFrameScope::IndependentStep,
                            order: $setup_order,
                        },)*)?
                    ],
                    handler: buff_act_definitions!(@setup_handler $($setup_handler)?),
                },
                transaction: BuffActTransactionDefinition {
                    events: &[$($($transaction_events),*)?],
                    wire_marker_events: &[$($($transaction_wire_marker_events),*)?],
                    handler: buff_act_definitions!(@transaction $($transaction)?),
                    replacement_publication: buff_act_definitions!(@replacement_publication $($replacement_publication)?),
                    expiry_publications: &[$($(($expiry_stage, crate::engine::entity::attr::AttrId::$expiry_attr, PublicationPhase::$expiry_phase)),*)?],
                },
                state: BuffActStateDefinition {
                    read_timing: buff_act_definitions!(@stat_read $($stat_read)?),
                    consumer: buff_act_definitions!(@state_consumer $($state_consumer)?),
                    lifecycle: StateLifecycleSpec {
                        initial: buff_act_definitions!(@initial_state $($initial_state)?),
                        initial_common_params: buff_act_definitions!(@some $($initial_common_params)?),
                        grant_params: buff_act_definitions!(@grant_params $($grant_params)?),
                        reapply_uid_reservations: buff_act_definitions!(@count $($reapply_uid_reservations)?),
                        timed_apply_uid_reservations: buff_act_definitions!(@count $($timed_apply_uid_reservations)?),
                    },
                    restrictions: StateRestrictionSpec {
                        card_block: buff_act_definitions!(@card_block $($card_block)?),
                        blocks_passive_rules: buff_act_definitions!(@flag $($blocks_passive_rules)?),
                        blocks_ex_skill_gain: buff_act_definitions!(@flag $($blocks_ex_skill_gain)?),
                    },
                    hooks: StateHookSpec {
                        attack_replacement: buff_act_definitions!(@attack_replacement $($attack_replacement)?),
                        hp_loss: buff_act_definitions!(@hp_loss_state $($hp_loss_state)?),
                        shield_hit: buff_act_definitions!(@shield_hit $($shield_time => ($shield_hit, $shield_cast_admission))?),
                        riposte_damage: buff_act_definitions!(@riposte_damage $(($riposte_time, $riposte_condition))?),
                        reserve_promotion: buff_act_definitions!(@reserve_promotion $($reserve_event => $reserve_promotion)?),
                        defeating_hit_charge: buff_act_definitions!(@some_fn $($defeating_hit_charge)?),
                        healing_taken: buff_act_definitions!(@some_fn $($healing_taken)?),
                    },
                },
                supports: buff_act_definitions!(@supports $($supports)?),
                raw_supports: buff_act_definitions!(@raw_supports $($raw_supports)?),
                parser: buff_act_definitions!(@parser $($parser)?),
                references: buff_act_definitions!(@references $($references)?),
                effect_route: buff_act_definitions!(@effect_route $(($route_time, $route_condition))?),
                description_required: buff_act_definitions!(@description_required $($description_required)?),
                carrier_support: buff_act_definitions!(@carrier_support $($carrier_support)?),
                completion_gap: buff_act_definitions!(@completion_gap $($completion_gap)?),
                wire: buff_act_definitions!(@wire $($wire)?),
            }),*
        ];
    };
    (@effect_time_subscription $value:expr) => { $value };
    (@effect_time_subscription) => { true };
    (@event $event:expr) => { Some($event) };
    (@event) => { None };
    (@phase $phase:ident) => { Some(crate::engine::skill::action::SkillPhase::$phase) };
    (@phase) => { None };
    (@setup [$($stage:ident($priority:expr)),*]) => {
        &[$((SetupStage::$stage, $priority)),*]
    };
    (@publication $publication:ident) => { PublicationPhase::$publication };
    (@publication) => { PublicationPhase::AfterPublish };
    (@replacement_publication $publication:ident) => { Some(PublicationPhase::$publication) };
    (@replacement_publication) => { None };
    (@frame $frame:ident) => { RuntimeFrameScope::$frame };
    (@frame) => { RuntimeFrameScope::SubscriberFrame };
    (@source $source:ident) => { RuntimeFrameSource::$source };
    (@source) => { RuntimeFrameSource::Counterparty };
    (@team $team:ident) => { RuntimeTeamScope::$team };
    (@team) => { RuntimeTeamScope::Same };
    (@actor $actor:ident) => { RuntimeActorScope::$actor };
    (@actor) => { RuntimeActorScope::Owner };
    (@timing $timing:ident) => { ReactionTiming::$timing };
    (@timing) => { ReactionTiming::Immediate };
    (@timing_override $handler:expr) => { Some($handler) };
    (@timing_override) => { None };
    (@opening_round_start $value:expr) => { $value };
    (@opening_round_start) => { OpeningRoundStart::Standard };
    (@recurring_round_start $value:expr) => { $value };
    (@recurring_round_start) => { RecurringRoundStart::BeforeSettlement };
    (@owns_duration $handler:expr) => { Some($handler) };
    (@owns_duration) => { None };
    (@multiplicity $multiplicity:ident) => { RuntimeEventMultiplicity::$multiplicity };
    (@multiplicity) => { RuntimeEventMultiplicity::EveryEvent };
    (@trigger_child_uid $value:expr) => { $value };
    (@trigger_child_uid) => { false };
    (@defeating_hit_receipt $event:expr => $accepts:expr) => {
        Some(DefeatingHitReceipt { subscription: $event, accepts: $accepts })
    };
    (@defeating_hit_receipt) => { None };
    (@non_attack_duration $stage:expr => $phase:ident) => {
        Some(($stage, crate::engine::skill::action::SkillPhase::$phase))
    };
    (@non_attack_duration) => { None };
    (@stat_read $value:ident) => { StatReadTiming::$value };
    (@stat_read) => { StatReadTiming::None };
    (@runtime_marker $position:ident($target:ident $(, $effect_type:expr)?)) => {
        Some(RuntimeMarker {
            position: RuntimeMarkerPosition::$position,
            target: RuntimeMarkerTarget::$target,
            effect_type: buff_act_definitions!(@marker_effect_type $($effect_type)?),
        })
    };
    (@runtime_marker) => { None };
    (@marker_effect_type $effect_type:expr) => { Some($effect_type) };
    (@marker_effect_type) => { None };
    (@runtime_handler ($handler:expr) () ()) => { RuntimeHandlerSpec::Simple($handler) };
    (@runtime_handler () ($handler:expr) ()) => { RuntimeHandlerSpec::Scoped($handler) };
    (@runtime_handler () () ($handler:expr)) => { RuntimeHandlerSpec::FallibleScoped($handler) };
    (@runtime_handler () () ()) => { RuntimeHandlerSpec::None };
    (@after_settlement_runtime $handler:expr) => { Some($handler) };
    (@after_settlement_runtime) => { None };
    (@transaction $handler:expr) => { Some($handler) };
    (@transaction) => { None };
    (@setup_handler $handler:expr) => { Some($handler) };
    (@setup_handler) => { None };
    (@supports $handler:expr) => { Some($handler) };
    (@supports) => { None };
    (@raw_supports $handler:expr) => { Some($handler) };
    (@raw_supports) => { None };
    (@parser $handler:expr) => { Some($handler) };
    (@parser) => { None };
    (@references $handler:expr) => { $handler };
    (@references) => { empty_references };
    (@description_required $value:expr) => { $value };
    (@description_required) => { false };
    (@carrier_support $value:expr) => { Some($value) };
    (@carrier_support) => { None };
    (@completion_gap $gap:literal) => { Some($gap) };
    (@completion_gap) => { None };
    (@attack_replacement $handler:expr) => { Some($handler) };
    (@attack_replacement) => { None };
    (@hp_loss_state $handler:expr) => { Some($handler) };
    (@hp_loss_state) => { None };
    (@shield_hit $time:path => ($handler:expr, $admits_cast:expr)) => { Some(ShieldHitRoute { effect_time: $time, handler: $handler, admits_cast: $admits_cast }) };
    (@shield_hit) => { None };
    (@riposte_damage ($time:expr, $condition:expr)) => { Some(($time, $condition)) };
    (@riposte_damage) => { None };
    (@reserve_promotion $event:path => $plan:expr) => { Some(ReservePromotionRoute { event: $event, plan: $plan }) };
    (@reserve_promotion) => { None };
    (@state_consumer $value:expr) => { $value };
    (@state_consumer) => { false };
    (@card_block $rule:ident) => { Some(CardBlock::$rule) };
    (@card_block) => { None };
    (@flag $value:expr) => { $value };
    (@flag) => { false };
    (@count $value:literal) => { $value };
    (@count) => { 0 };
    (@some $value:literal) => { Some($value) };
    (@some) => { None };
    (@some_fn $value:expr) => { Some($value) };
    (@some_fn) => { None };
    (@grant_params $value:ident) => { Some(GrantParams::$value) };
    (@grant_params) => { None };
    (@effect_route ($time:expr, $condition:expr)) => { Some(($time, $condition)) };
    (@effect_route) => { None };
    (@initial_state $rule:ident) => { Some(BuffActInitialStateRule::$rule) };
    (@initial_state) => { None };
    (@wire $wire:expr) => { Some($wire) };
    (@wire) => { None };
}
