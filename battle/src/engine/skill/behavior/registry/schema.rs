macro_rules! behavior_definitions {
    ($slice:ident; $([$opcode:literal $(as $name:ident)?] $type_name:literal => $handler:ty, $kind:ident, $phase:ident, $mode:ident $(, @route($route:expr))? $(, @flags[$($flag:ident),+])? $(, $supports:path)?);+ $(;)?) => {
        pub(super) const $slice: &[$crate::engine::skill::behavior::registry::BehaviorDefinition] =
            &[$($crate::engine::skill::behavior::registry::with_flags(
                behavior_definitions!(@maybe_support $mode, $handler, $opcode, $type_name, $kind, $phase $(, @route($route))? $(, $supports)?),
                &[$($($crate::engine::skill::behavior::registry::BehaviorFlag::$flag),+)?],
            )),+];
        $($(pub(crate) const $name: $crate::engine::skill::rule::DefinitionKey = $crate::engine::skill::rule::DefinitionKey::new($opcode, $type_name);)?)+
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident, @route($route:expr), $supports:path) => {
        $crate::engine::skill::behavior::registry::with_argument_parser(
            $crate::engine::skill::behavior::registry::with_condition_route(
                behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase),
                $route,
            ),
            $supports,
        )
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident, @route($route:expr)) => {
        $crate::engine::skill::behavior::registry::with_condition_route(
            behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase),
            $route,
        )
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident, $supports:path) => {
        $crate::engine::skill::behavior::registry::with_argument_parser(
            behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase),
            $supports,
        )
    };
    (@maybe_support $mode:ident, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        behavior_definitions!(@definition $mode, $handler, $opcode, $type_name, $kind, $phase)
    };
    (@definition plain, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition immediate_death_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::immediate_death_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition ally_action_owner_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::ally_action_owner_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition settled_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::settled_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition primary_hit_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::primary_hit_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition queue_preparation, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::queue_preparation_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition owner_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::owner_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition once_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::once_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition parent, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::parent_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition parent_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::parent_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition setup_parent_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::setup_parent_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition trigger_owned_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::trigger_owned_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition causing_event_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::causing_event_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition transfer, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::transfer_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition modifier, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::modifier_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition context_modifier, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::context_modifier_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition round_modifier_only, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::round_modifier_only_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition round_modifier_with_output, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::round_modifier_with_output_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition aggregated_destination, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::aggregated_destination_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
    (@definition aggregated_modifier, $handler:ty, $opcode:expr, $type_name:literal, $kind:ident, $phase:ident) => {
        $crate::engine::skill::behavior::registry::aggregated_modifier_definition::<$handler>($opcode, $type_name, $crate::engine::skill::behavior::classify::BehaviorKind::$kind, $crate::engine::skill::behavior::registry::BehaviorPhase::$phase)
    };
}
