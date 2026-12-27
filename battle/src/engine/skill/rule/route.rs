use crate::engine::fight::rules::Side;
use crate::engine::fight::versions::FightVersion;
use crate::engine::{
    event::kind::EventKind,
    skill::{
        action::SkillPhase,
        behavior::{
            classify::{BehaviorKey, BehaviorSpec},
            registry::ConditionRouteOverride,
        },
        condition::{
            ParsedCondition, ParsedConditionKind,
            registry::{self, ConditionRole},
        },
        effect::ParsedBehavior,
        rule::{DefinitionKey, RuleDescriptor, RuleDomain, SetupStage},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConditionTrigger {
    pub key: crate::engine::skill::rule::DefinitionKey,
    pub event: EventKind,
    pub phase: Option<SkillPhase>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConditionSetup {
    pub key: crate::engine::skill::rule::DefinitionKey,
    pub stage: SetupStage,
    pub priority: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionDriver {
    Trigger(ConditionTrigger),
    Setup(ConditionSetup),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionBranchRoute {
    pub driver: Option<ConditionDriver>,
    pub conditions: Vec<RuleDescriptor>,
}

impl ConditionBranchRoute {
    pub fn driver_key(&self) -> Option<crate::engine::skill::rule::DefinitionKey> {
        match self.driver? {
            ConditionDriver::Trigger(trigger) => Some(trigger.key),
            ConditionDriver::Setup(setup) => Some(setup.key),
        }
    }

    pub fn subscriptions(&self) -> Vec<ConditionTrigger> {
        match self.driver {
            Some(ConditionDriver::Trigger(trigger)) => vec![trigger],
            Some(ConditionDriver::Setup(_)) => Vec::new(),
            None => self
                .conditions
                .iter()
                .find_map(|descriptor| {
                    let definition =
                        registry::find_key(descriptor.key.opcode, descriptor.key.type_name)?;
                    (!definition.dependencies.is_empty()).then(|| {
                        definition
                            .dependencies
                            .iter()
                            .copied()
                            .map(|event| ConditionTrigger {
                                key: definition.key,
                                event,
                                phase: definition.dependency_phase,
                            })
                            .collect()
                    })
                })
                .unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConditionRoute {
    pub branches: Vec<ConditionBranchRoute>,
    attacker_setup_override: Option<(SetupStage, i32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteError {
    UnregisteredExactKey {
        opcode: i32,
        type_name: String,
    },
    MalformedConditionArguments {
        condition: DefinitionKey,
        args: Vec<String>,
    },
    UnsupportedConditionBehavior {
        condition: DefinitionKey,
        required: &'static [DefinitionKey],
    },
    MissingConditionDriver {
        condition: DefinitionKey,
        event: EventKind,
    },
    ConflictingConditionDrivers {
        first: ConditionDriver,
        second: ConditionDriver,
    },
    StandaloneConditionRequired {
        condition: DefinitionKey,
        actual: BehaviorKey,
        required: DefinitionKey,
    },
}

#[derive(Default)]
pub struct RouteOptions {
    contextual_route: Option<ConditionRouteOverride>,
    predicate_only: bool,
    is_passive: bool,
    behavior: Option<DefinitionKey>,
}

impl ConditionRoute {
    pub(crate) fn setup_drivers(
        &self,
        stage: SetupStage,
        priority: i32,
        owner: Option<(FightVersion, i32)>,
    ) -> impl Iterator<Item = DefinitionKey> + '_ {
        let applies_attacker_override = owner
            .is_some_and(|(version, team)| Side::Attacker.is(team) && version == FightVersion::V7);
        self.branches.iter().filter_map(move |branch| {
            let Some(ConditionDriver::Setup(setup)) = branch.driver else {
                return None;
            };
            let default = (setup.stage, setup.priority);
            let timing = if applies_attacker_override {
                self.attacker_setup_override.unwrap_or(default)
            } else {
                default
            };
            (timing == (stage, priority)).then_some(setup.key)
        })
    }

    pub fn compile_for_behavior(
        conditions: &[ParsedCondition],
        behavior: &BehaviorSpec,
    ) -> Result<Self, RouteError> {
        Self::compile_slot(conditions, behavior, None, false)
    }

    pub(crate) fn compile_configured(
        db: &config::GameDB,
        conditions: &[ParsedCondition],
        behavior: &ParsedBehavior,
        is_passive: bool,
    ) -> Result<Self, RouteError> {
        let setup = crate::engine::skill::buff_act::riposte::grant_setup(db, behavior, conditions);
        Self::compile_slot(conditions, &behavior.spec, setup, is_passive)
    }

    fn compile_slot(
        conditions: &[ParsedCondition],
        behavior: &BehaviorSpec,
        configured_setup: Option<ConditionSetup>,
        is_passive: bool,
    ) -> Result<Self, RouteError> {
        validate_behavior(conditions, behavior, conditions.len() == 1)?;
        let definition = crate::engine::skill::behavior::registry::find_key(
            behavior.key.opcode,
            &behavior.key.type_name,
        );
        let contextual_route = configured_setup
            .map(|setup| ConditionRouteOverride::Setup {
                key: setup.key,
                stage: setup.stage,
                priority: setup.priority,
            })
            .or_else(|| {
                definition
                    .and_then(|definition| definition.condition_route_override)
                    .filter(|route| {
                        matches!(
                            route,
                            ConditionRouteOverride::Trigger { .. }
                                | ConditionRouteOverride::Triggers(_)
                                | ConditionRouteOverride::ActiveCompletionAndTriggers { .. }
                                | ConditionRouteOverride::Setup { .. }
                        )
                    })
            });
        let predicate_only = contextual_route.is_none()
            && definition.is_some_and(|definition| definition.attack_modifier_only)
            && registry::attack_modifier_side(conditions).is_some();
        Self::compile(
            conditions,
            RouteOptions {
                contextual_route,
                predicate_only,
                is_passive,
                behavior: definition.map(|definition| definition.key),
            },
        )
    }

    pub fn compile(
        conditions: &[ParsedCondition],
        options: RouteOptions,
    ) -> Result<Self, RouteError> {
        let branches = if let [
            ParsedCondition {
                kind: ParsedConditionKind::Any(groups),
                ..
            },
        ] = conditions
        {
            groups
                .iter()
                .map(|group| compile_branch(group, &options))
                .collect::<Result<Vec<_>, _>>()?
        } else {
            vec![compile_branch(conditions, &options)?]
        };

        let attacker_setup_override = match (conditions, branches.as_slice()) {
            ([condition], [branch])
                if options.contextual_route.is_none()
                    && !matches!(
                        condition.kind,
                        ParsedConditionKind::Any(_) | ParsedConditionKind::Not(_)
                    ) =>
            {
                branch
                    .driver_key()
                    .and_then(|key| registry::find_key(key.opcode, key.type_name))
                    .and_then(|definition| definition.attacker_setup_override)
            }
            _ => None,
        };
        Ok(Self {
            branches,
            attacker_setup_override,
        })
    }
}

fn validate_behavior(
    conditions: &[ParsedCondition],
    behavior: &BehaviorSpec,
    standalone: bool,
) -> Result<(), RouteError> {
    for condition in conditions {
        if let ParsedConditionKind::Any(groups) = &condition.kind {
            for group in groups {
                validate_behavior(group, behavior, false)?;
            }
        } else if let Some(definition) = registry::find_key(condition.opcode, &condition.type_name)
            && let Some(required) = definition.standalone_behavior
            && (!standalone
                || matches!(condition.kind, ParsedConditionKind::Not(_))
                || behavior.key.opcode != required.opcode
                || behavior.key.type_name != required.type_name)
        {
            return Err(RouteError::StandaloneConditionRequired {
                condition: definition.key,
                actual: behavior.key.clone(),
                required,
            });
        }
    }
    Ok(())
}

fn compile_branch(
    conditions: &[ParsedCondition],
    options: &RouteOptions,
) -> Result<ConditionBranchRoute, RouteError> {
    let mut driver = None;
    let mut required_drivers = Vec::new();
    let mut descriptors = Vec::with_capacity(conditions.len());

    let has_native_driver = conditions.iter().any(|condition| {
        registry::find_key(condition.opcode, &condition.type_name).is_some_and(|definition| {
            let role = definition
                .behavior_trigger
                .filter(|(behavior, _)| Some(*behavior) == options.behavior)
                .map_or(definition.role, |(_, role)| role);
            !matches!(role, ConditionRole::Predicate)
        })
    });

    for condition in conditions {
        let definition =
            registry::find_key(condition.opcode, &condition.type_name).ok_or_else(|| {
                RouteError::UnregisteredExactKey {
                    opcode: condition.opcode,
                    type_name: condition.type_name.clone(),
                }
            })?;
        if !definition.required_behaviors.is_empty()
            && !options
                .behavior
                .is_some_and(|behavior| definition.required_behaviors.contains(&behavior))
        {
            return Err(RouteError::UnsupportedConditionBehavior {
                condition: definition.key,
                required: definition.required_behaviors,
            });
        }
        if definition.strict_arguments
            && matches!(condition.kind, ParsedConditionKind::Unsupported(_))
        {
            return Err(RouteError::MalformedConditionArguments {
                condition: definition.key,
                args: condition.raw_args.clone(),
            });
        }
        descriptors.push(RuleDescriptor::new(RuleDomain::Condition, definition.key));

        if let Some(event) = definition.required_event_driver {
            required_drivers.push((definition.key, event));
        }

        if options.predicate_only {
            continue;
        }

        let role = definition
            .behavior_trigger
            .filter(|(behavior, _)| Some(*behavior) == options.behavior)
            .map_or(definition.role, |(_, role)| role);
        let candidate = match options
            .contextual_route
            .filter(|_| !(matches!(role, ConditionRole::Predicate) && has_native_driver))
            .and_then(|route| contextual_driver(route, definition.key, options.is_passive))
        {
            Some(driver) => driver,
            None if definition.qualifies_driver.is_some_and(|driver| {
                !matches!(
                    condition.kind,
                    ParsedConditionKind::Not(_) | ParsedConditionKind::Unsupported(_)
                ) && conditions.iter().any(|companion| {
                    driver.matches(companion.opcode, &companion.type_name)
                        && !matches!(
                            companion.kind,
                            ParsedConditionKind::Not(_) | ParsedConditionKind::Unsupported(_)
                        )
                })
            }) =>
            {
                continue;
            }
            None => match role {
                ConditionRole::Predicate => continue,
                ConditionRole::Trigger { event, phase } => {
                    ConditionDriver::Trigger(ConditionTrigger {
                        key: definition.key,
                        event,
                        phase,
                    })
                }
                ConditionRole::Setup { stage, priority } => {
                    ConditionDriver::Setup(ConditionSetup {
                        key: definition.key,
                        stage,
                        priority,
                    })
                }
            },
        };
        if let Some(first) = driver {
            driver = Some(merge_driver(first, candidate)?);
            continue;
        }
        driver = Some(candidate);
    }

    for (condition, event) in required_drivers {
        if !matches!(driver, Some(ConditionDriver::Trigger(trigger)) if trigger.event == event) {
            return Err(RouteError::MissingConditionDriver { condition, event });
        }
    }

    Ok(ConditionBranchRoute {
        driver,
        conditions: descriptors,
    })
}

fn contextual_driver(
    route: ConditionRouteOverride,
    condition: DefinitionKey,
    is_passive: bool,
) -> Option<ConditionDriver> {
    match route {
        ConditionRouteOverride::Trigger { key, event, phase } if key == condition => {
            Some(ConditionDriver::Trigger(ConditionTrigger {
                key,
                event,
                phase,
            }))
        }
        ConditionRouteOverride::Triggers(triggers) => triggers
            .iter()
            .find(|trigger| trigger.key == condition)
            .copied()
            .map(ConditionDriver::Trigger),
        ConditionRouteOverride::ActiveCompletionAndTriggers {
            triggers,
            passive_triggers,
            ..
        } => triggers
            .iter()
            .chain(passive_triggers.iter().filter(|_| is_passive))
            .find(|trigger| trigger.key == condition)
            .copied()
            .map(ConditionDriver::Trigger),
        ConditionRouteOverride::Setup {
            key,
            stage,
            priority,
        } if key == condition => Some(ConditionDriver::Setup(ConditionSetup {
            key,
            stage,
            priority,
        })),
        _ => None,
    }
}

fn merge_driver(
    first: ConditionDriver,
    second: ConditionDriver,
) -> Result<ConditionDriver, RouteError> {
    match (first, second) {
        (ConditionDriver::Trigger(first), ConditionDriver::Trigger(second)) => {
            if first.event != second.event {
                // Both events carry the same action context; the pre-effect event owns
                // a combined route when they describe the same explicit phase.
                match (first.event, second.event) {
                    (EventKind::SkillEffectStarted, EventKind::SkillAction)
                        if first.phase.is_some() && first.phase == second.phase =>
                    {
                        Some(ConditionDriver::Trigger(first))
                    }
                    (EventKind::SkillAction, EventKind::SkillEffectStarted)
                        if first.phase.is_some() && first.phase == second.phase =>
                    {
                        Some(ConditionDriver::Trigger(second))
                    }
                    _ => None,
                }
            } else {
                match (first.phase, second.phase) {
                    (Some(first_phase), Some(second_phase)) if first_phase != second_phase => None,
                    (None, Some(_)) => Some(ConditionDriver::Trigger(second)),
                    _ => Some(ConditionDriver::Trigger(first)),
                }
            }
        }
        (ConditionDriver::Setup(first), ConditionDriver::Setup(second)) => {
            (first.stage == second.stage).then_some(ConditionDriver::Setup(
                if second.priority > first.priority {
                    second
                } else {
                    first
                },
            ))
        }
        _ => None,
    }
    .ok_or(RouteError::ConflictingConditionDrivers { first, second })
}

#[cfg(test)]
mod tests;
