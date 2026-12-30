use super::*;
use std::collections::{HashMap, HashSet};

pub(super) mod selection;

pub struct PlayerPhaseResult {
    pub drain: DrainResult,
    pub(crate) refill_slots: RefillSlots,
    pub(crate) next_action_index: i32,
    pub(crate) extra_round_card_index: Option<i32>,
    pub(crate) canceled_plays: Vec<i32>,
    pub(crate) spent_action_points: i32,
}

/// Allocates configured card energy before the owning action phase begins.
pub fn run_card_energy_allocation(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Result<DrainResult, DrainError> {
    let ops = impromptu::allocate_team_energy_rule_ops(managers, catalog, determinism, team)
        .map_err(DrainError::Impromptu)?
        .unwrap_or_default();
    drain::run_command_group(managers, pool, catalog, determinism, context, ops)
}

pub fn run_action_phase_start(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Result<DrainResult, DrainError> {
    let ops = managers
        .conduit
        .action_phase_start_commands(team)
        .into_iter()
        .map(|command| RuleOp::Command(BattleCommand::Conduit(command)));
    drain::run_command_group(managers, pool, catalog, determinism, context, ops)
}

pub fn run_action_phase_end(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    team: i32,
) -> Result<DrainResult, DrainError> {
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "ActionPhaseEnd"),
    };
    let mut phase = begin_round_phase(RoundPhase::ActionPhaseEnd { team });
    let carried_cards =
        crate::engine::mechanic::card::CardMechanic.carried_team_cards(managers, pool);
    append_round_phase(
        &mut phase,
        drain::run(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::CompleteActionPhase {
                    origin,
                    carried_cards,
                },
            ))],
        )?,
    );
    Ok(phase)
}

fn free_skill_consumed_remaining_buff(action: &DrainResult, source_uid: i64) -> bool {
    let mut amounts = HashMap::new();
    let mut record = |changes: &crate::engine::manager::buff::BuffChanges| {
        for event in changes.events() {
            let change = match event {
                BattleEvent::BuffAdded(change)
                | BattleEvent::BuffChanged(change)
                | BattleEvent::BuffRemoved(change) => change,
                _ => continue,
            };
            if change.target_uid != source_uid {
                continue;
            }
            amounts
                .entry((change.target_uid, change.buff_uid))
                .and_modify(|(_, after)| *after = change.after_amount)
                .or_insert((change.before_amount, change.after_amount));
        }
    };
    for outcome in &action.outcomes {
        match outcome {
            RuleOutcome::Buff(changes) => record(changes),
            RuleOutcome::BuffBatch(changes) => changes.iter().for_each(&mut record),
            _ => {}
        }
    }

    amounts
        .into_values()
        .any(|(before, after)| after > 0 && after < before)
}

pub(crate) struct ConduitPhase<'a> {
    pub(crate) fight: &'a sonettobuf::Fight,
    pub(crate) operations: &'a [sonettobuf::FightDeviceOper],
}

#[cfg(test)]
pub fn run_player_commands(
    battle: BattleAccess<'_>,
    commands: impl IntoIterator<Item = RoundCommand>,
    team: i32,
    emitter_uid: i64,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let ops = player_ops_from_commands(commands, determinism);
    run_player_card_ops(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        ops,
        team,
        emitter_uid,
        None,
        &[],
        None,
    )
    .map(|result| result.drain)
}

pub fn run_player_phase(
    fight: &sonettobuf::Fight,
    battle: BattleAccess<'_>,
    commands: impl IntoIterator<Item = RoundCommand>,
    device_operations: &[sonettobuf::FightDeviceOper],
    team: i32,
    emitter_uid: i64,
) -> Result<PlayerPhaseResult, DrainError> {
    run_player_phase_inner(
        fight,
        battle,
        commands,
        device_operations,
        team,
        emitter_uid,
        None,
    )
}

pub fn run_extra_round_player_phase(
    fight: &sonettobuf::Fight,
    battle: BattleAccess<'_>,
    commands: impl IntoIterator<Item = RoundCommand>,
    device_operations: &[sonettobuf::FightDeviceOper],
    team: i32,
    emitter_uid: i64,
    grant: crate::engine::mechanic::extra_round::ExtraRoundGrant,
) -> Result<PlayerPhaseResult, DrainError> {
    run_player_phase_inner(
        fight,
        battle,
        commands,
        device_operations,
        team,
        emitter_uid,
        Some(grant),
    )
}

fn run_player_phase_inner(
    fight: &sonettobuf::Fight,
    battle: BattleAccess<'_>,
    commands: impl IntoIterator<Item = RoundCommand>,
    device_operations: &[sonettobuf::FightDeviceOper],
    team: i32,
    emitter_uid: i64,
    extra_grant: Option<crate::engine::mechanic::extra_round::ExtraRoundGrant>,
) -> Result<PlayerPhaseResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let context = TargetContext {
        battle_id: fight.battle_id.unwrap_or_default(),
        ..context
    };
    let ops = player_ops_from_commands(commands, determinism);
    run_player_card_ops(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        ops,
        team,
        emitter_uid,
        Some(fight),
        device_operations,
        extra_grant,
    )
}

enum PlayerCardOp {
    Move {
        from_index: usize,
        to_index: usize,
    },
    UseUniversal {
        universal_index: usize,
        target_index: usize,
    },
    Dissolve {
        card_index: usize,
    },
    AssistBoss {
        skill_id: i32,
        target_uid: Option<i64>,
    },
    Play(crate::engine::manager::card::CardPlay),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlayerActionSource {
    Card,
    Queued,
    AssistBoss,
}

pub(super) struct QueuedPlayerAction {
    skill: crate::engine::skill::action::SkillInvocation,
    source: PlayerActionSource,
    grants_ex_point: bool,
    grant_after_action: bool,
    composed_owners: Vec<(i64, i32)>,
    before_rewards: Vec<(i64, i32)>,
    assist_payment: Option<EurekaCommand>,
    prelude: Vec<RuleOp>,
}

pub(super) struct ActiveActionRequest {
    pub(super) skill: crate::engine::skill::action::SkillInvocation,
    pub(super) grants_ex_point: bool,
    pub(super) grant_after_action: bool,
    pub(super) composition_rewards: Vec<ExPointChange>,
    pub(super) assist_payment: Option<EurekaCommand>,
    pub(super) prelude: Vec<RuleOp>,
}

pub(super) fn run_active_action(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    request: ActiveActionRequest,
) -> Result<DrainResult, DrainError> {
    let ActiveActionRequest {
        mut skill,
        grants_ex_point,
        grant_after_action,
        composition_rewards,
        assist_payment,
        prelude,
    } = request;
    let mut result = DrainResult::default();
    if skill.mode == crate::engine::skill::action::SkillExecutionMode::Nested {
        skill.mode = crate::engine::skill::action::SkillExecutionMode::Active;
    }
    let source_uid = skill.plan.source_uid;
    let live_pool = pool.runtime_view(managers);
    if let Some(target_uid) = crate::engine::skill::target::resolve::provoke_target(
        source_uid,
        &live_pool,
        catalog.is_attack(skill.plan.skill_id),
    ) {
        skill.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
    } else if skill.card_index > 0
        && let Some(target_uid) = crate::engine::skill::target::resolve::confused_target(
            source_uid,
            skill.plan.skill_id,
            skill.card_index,
            &live_pool,
            catalog,
            determinism,
        )
    {
        skill.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
    } else if let crate::engine::skill::action::SkillTarget::Explicit(current_uid) = skill.target {
        let extra_skill_kind = skill
            .extra_skill_kind
            .map(|kind| kind.id())
            .unwrap_or_else(|| catalog.extra_kind(skill.plan.skill_id));
        if let Some(target_uid) = crate::engine::skill::target::resolve::taunt_target(
            source_uid,
            Some(current_uid),
            &live_pool,
            catalog.is_attack(skill.plan.skill_id),
            extra_skill_kind,
        ) {
            skill.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
        }
    }
    let is_ultimate = pool.entity(source_uid).is_some_and(|entity| {
        crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
            managers,
            skill.plan.skill_id,
            entity,
        )
    });
    let boss_power =
        crate::engine::mechanic::card::CardMechanic.boss_ultimate_power(managers, source_uid);
    let current_resource = boss_power
        .map(|power| power.current)
        .unwrap_or_else(|| managers.ex_point.get(source_uid));
    let ultimate_cost = if is_ultimate {
        if let Some(power) = boss_power {
            power.max
        } else if crate::engine::manager::ex_point::ExPointKind::from_wire(
            managers.ex_point.kind(source_uid),
        ) == crate::engine::manager::ex_point::ExPointKind::Common
        {
            pool.entity(source_uid)
                .map(|entity| {
                    crate::engine::skill::cost::moxie(managers, entity, skill.plan.skill_id)
                })
                .unwrap_or(current_resource)
        } else if crate::engine::manager::ex_point::ExPointKind::from_wire(
            managers.ex_point.kind(source_uid),
        ) == crate::engine::manager::ex_point::ExPointKind::Clue
        {
            0
        } else {
            current_resource
        }
    } else {
        0
    };
    if is_ultimate && current_resource < ultimate_cost {
        return Err(DrainError::InsufficientUltimateResource {
            owner_uid: source_uid,
            skill_id: skill.plan.skill_id,
            required: ultimate_cost,
            current: current_resource,
        });
    }
    if let Some(card) = managers
        .card
        .played()
        .iter()
        .find(|played| played.card_index == skill.card_index)
        .map(|played| played.card.clone())
    {
        let uses_action_point = crate::engine::mechanic::card::CardMechanic.uses_action_point(
            &card,
            source_uid,
            skill.plan.skill_id,
            managers,
            catalog,
        );
        managers
            .card
            .record_action_point_use(skill.card_index, uses_action_point);
    }
    let resource_delta =
        card_play_resource_delta(managers, source_uid, grants_ex_point, is_ultimate);
    let ultimate_moxie = if boss_power.is_some() {
        0
    } else {
        ultimate_cost.max(0)
    };
    let (pre_composition, payment) = if ultimate_moxie > 0 {
        (
            Vec::new(),
            Some(crate::engine::skill::action::ActionPayment::ExPoint {
                cost: ExPointCommand::Spend(ExPointChange {
                    origin: CARD_PLAY_ORIGIN,
                    source_uid,
                    target_uid: source_uid,
                    delta: -ultimate_moxie,
                    config_effect: 0,
                    effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
                }),
                composition: composition_rewards,
            }),
        )
    } else {
        (
            composition_rewards,
            assist_payment.map(crate::engine::skill::action::ActionPayment::AssistPower),
        )
    };
    for change in pre_composition {
        append(
            &mut result,
            drain::run_command_group(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::ExPoint(
                    ExPointCommand::Change(change),
                ))],
            )?,
        );
    }
    if let Some(delta) = resource_delta.filter(|&delta| !grant_after_action && delta > 0) {
        append(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::ExPoint(
                    ExPointCommand::Change(ExPointChange {
                        origin: CARD_PLAY_ORIGIN,
                        source_uid,
                        target_uid: source_uid,
                        delta,
                        config_effect: 0,
                        effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
                    }),
                ))],
            )?,
        );
    }
    let current_pool = pool.runtime_view(managers);
    let tracked_action_order = skill.mode
        == crate::engine::skill::action::SkillExecutionMode::Active
        && !drain::attack_has_no_target(
            &skill,
            catalog,
            &current_pool,
            managers,
            determinism,
            context,
        )
        && current_pool.team_type(source_uid).is_some_and(|team_type| {
            managers.action_order.begin_action(
                team_type,
                source_uid,
                skill.plan.skill_id,
                skill.card_index,
            );
            true
        });
    let round_action = drain::run_round_action(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        prelude,
        payment,
        skill,
    );
    if tracked_action_order {
        managers.action_order.end_action();
    }
    append(&mut result, round_action?);
    if let Some(delta) = resource_delta.filter(|_| grant_after_action) {
        append(
            &mut result,
            drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::ExPoint(
                    ExPointCommand::Change(ExPointChange {
                        origin: CARD_PLAY_ORIGIN,
                        source_uid,
                        target_uid: source_uid,
                        delta,
                        config_effect: 0,
                        effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange as i32,
                    }),
                ))],
            )?,
        );
    }
    append(
        &mut result,
        promotion::run_cycles(managers, pool, catalog, determinism, context)?,
    );
    Ok(result)
}

mod card_ops;
mod conduit;
mod queue;

pub(super) use card_ops::card_play_resource_delta;
pub(crate) use card_ops::card_skill_is_blocked;
pub(super) use card_ops::run_card_composition_rewards;
use card_ops::run_player_card_ops;
pub use conduit::run_conduit_phase;
use queue::player_ops_from_commands;
#[cfg(test)]
pub(super) use queue::run_action_queue_committed;
pub use queue::run_player_action_queue;
