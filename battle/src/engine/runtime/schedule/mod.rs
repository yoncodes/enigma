//! Owns when declared setup, actions, transitions, and settlement run.
//! Scheduling orders semantic work; it does not define rule meaning or mutate protobuf output.

use crate::engine::{
    event::{
        kind::EventKind,
        payload::{BattleEvent, EntityEntry},
    },
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffDurationAdvance},
        card::{
            CARD_ENERGY_CLEAR_ORIGIN, CARD_PLAY_ORIGIN, CardCommand, CardInvalidatePlayed,
            CardPersistTemporary, CardRefillOne, CardRefillStage, CardRefreshAiQueue,
            CardSetAiQueue, CardSetup,
        },
        entity::RosterLane,
        eureka::{EurekaChange, EurekaCommand, PowerType},
        ex_point::{ExPointChange, ExPointCommand},
    },
    mechanic::impromptu,
    round::{command::RoundCommand, state::ActionRound},
    runtime::{
        change::BattleChange,
        determinism::{AiSkillChoice, RoundDeterminism},
        drain::{self, DrainError, DrainResult},
        executor::RuleOutcome,
        record::{
            CardInvalidReason, FrameItem, FrameOwner, FrameTrigger, RoundCue, RoundPhase,
            SemanticFrame, push_attributed_cue, push_cue, push_cues,
        },
    },
    skill::{
        buff_act::{self, damage_over_time, effect_time},
        effect::SkillEffectCatalog,
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain, SetupStage,
            output::{BattleCommand, RuleOp},
            setup_priority,
        },
        target::{TargetContext, TargetPool},
    },
};
use crate::engine::{fight::versions::FightVersion, runtime::drain::BattleAccess};

#[cfg(test)]
pub const START: &[(SetupStage, i32)] = &[
    (SetupStage::BattleStart, setup_priority::DEFAULT),
    (SetupStage::EnterFight, setup_priority::DEFAULT),
    (SetupStage::Unconditional, setup_priority::DEFAULT),
    (SetupStage::RoundStart, setup_priority::EARLY_ROUND_START),
    (
        SetupStage::RoundStartCondition,
        setup_priority::CONDITION_OPENING,
    ),
    (
        SetupStage::RoundStartCondition,
        setup_priority::CONDITION_ACTOR_DURATION,
    ),
    (
        SetupStage::RoundStartCondition,
        setup_priority::CONDITION_BEFORE_DURATION,
    ),
    (SetupStage::RoundStart, setup_priority::ROUND_START_SKILL),
    (SetupStage::RoundStart, setup_priority::ROUND_START_BUFF_ACT),
    (SetupStage::BuffGate, setup_priority::DEFAULT),
    (SetupStage::BuffSync, setup_priority::DEFAULT),
    (SetupStage::RoundStartLate, setup_priority::DEFAULT),
    (
        SetupStage::RoundStart,
        setup_priority::ROUND_START_POST_SYNC,
    ),
    (
        SetupStage::RoundStart,
        setup_priority::ROUND_START_POST_SYNC_FOLLOWUP,
    ),
    (SetupStage::OpeningSync, setup_priority::DEFAULT),
    (SetupStage::AfterRoundStart, setup_priority::DEFAULT),
    (SetupStage::CardSetup, setup_priority::DEFAULT),
    (
        SetupStage::RoundStart,
        setup_priority::ROUND_START_THRESHOLD,
    ),
];

const ROUND_START_EVENT_SETUP: &[(SetupStage, i32)] =
    &[(SetupStage::RoundStart, setup_priority::ROUND_START_SKILL)];

const ROUND_START_BEFORE_DURATION_SETUP: &[(SetupStage, i32)] = &[
    (SetupStage::RoundStart, setup_priority::EARLY_ROUND_START),
    (
        SetupStage::RoundStartCondition,
        effect_time::ROUND_START_ACTOR_DURATION,
    ),
    (
        SetupStage::RoundStartCondition,
        setup_priority::CONDITION_BEFORE_DURATION,
    ),
];

const ROUND_START_DEFENDER_BEFORE_DURATION_SETUP_V7: &[(SetupStage, i32)] = &[
    (
        SetupStage::RoundStartCondition,
        setup_priority::CONDITION_ACTION_PHASE_PREP,
    ),
    (
        SetupStage::RoundStartCondition,
        effect_time::ROUND_START_ACTOR_DURATION,
    ),
    (
        SetupStage::RoundStartCondition,
        setup_priority::CONDITION_BEFORE_DURATION,
    ),
];

const ROUND_START_SETTLEMENT_SETUP: &[(SetupStage, i32)] = &[
    (
        SetupStage::RoundStart,
        setup_priority::ROUND_START_POST_SYNC,
    ),
    (
        SetupStage::RoundTransitionStart,
        setup_priority::ROUND_START_POST_SYNC,
    ),
    (
        SetupStage::RoundStart,
        setup_priority::ROUND_START_POST_SYNC_FOLLOWUP,
    ),
];

const ROUND_START_THRESHOLD_SETUP: &[(SetupStage, i32)] = &[(
    SetupStage::RoundStart,
    setup_priority::ROUND_START_THRESHOLD,
)];

const HAND_LIMIT_CLEANUP_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "RoundHandLimitCleanup"),
};

const ROUND_START_VERSION6_SYNC_SETUP: &[(SetupStage, i32)] = &[
    (
        SetupStage::RoundStart,
        setup_priority::ROUND_START_THRESHOLD,
    ),
    (SetupStage::BuffSync, setup_priority::DEFAULT),
];

mod ai;
mod card_rewards;
mod defender_entry;
mod duration;
mod extra_round;
mod player;
mod promotion;
mod refill;
mod resolution;
mod settlement;
mod sovereign;
mod start;

use ai::run_ai_preparation;
pub(super) use defender_entry::activate_defenders;
use duration::*;
pub(super) use extra_round::run_extra_round_skill;
pub(crate) use player::card_skill_is_blocked;
pub use player::*;
use player::{
    ActiveActionRequest, card_play_resource_delta, run_active_action, run_card_composition_rewards,
};
pub use promotion::run_promotions;
pub(super) use promotion::{run_cycles, run_defender_reserve_entries, sync_cycle_roster};
use refill::run_opening_hand_refill;
pub use refill::*;
pub use resolution::*;
pub use settlement::*;
pub use start::*;
#[cfg(test)]
use start::{RoundStartSettlementPlan, raspberry_losses, run_round_start_owner_settlement};

pub fn run_wave_start_triggers(
    battle_catalog: crate::catalog::BattleCatalog,
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    wave: i32,
) -> Result<DrainResult, DrainError> {
    let actions = battle_catalog.wave_start_actions(context.battle_id, wave)?;
    if actions.is_empty() {
        return Ok(DrainResult::default());
    }

    let mut emitted = drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        actions.into_iter().map(|action| action.rule_op()),
    )?;
    let mut result = DrainResult::default();
    let root = crate::engine::runtime::record::push_root(
        &mut result.frames,
        FrameOwner::StageWave { wave },
        FrameTrigger::Active,
    );
    let root = result
        .frames
        .get_mut(root[0])
        .expect("wave-start trigger has a stage-wave owner");
    root.items.extend(
        emitted
            .frames
            .drain(..)
            .map(|frame| FrameItem::Child(Box::new(frame))),
    );
    result.outcomes = emitted.outcomes;
    result.events = emitted.events;
    Ok(result)
}

pub fn run_round_start_triggers(
    battle_catalog: crate::catalog::BattleCatalog,
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    round: i32,
) -> Result<DrainResult, DrainError> {
    let actions = battle_catalog.round_start_actions(context.battle_id, round)?;
    if actions.is_empty() {
        return Ok(DrainResult::default());
    }

    let mut emitted = drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        actions.into_iter().map(|action| action.rule_op()),
    )?;
    let mut result = DrainResult::default();
    let root = crate::engine::runtime::record::push_root(
        &mut result.frames,
        FrameOwner::StageWave { wave: round },
        FrameTrigger::Active,
    );
    let root = result
        .frames
        .get_mut(root[0])
        .expect("round-start trigger has a stage owner");
    root.items.extend(
        emitted
            .frames
            .drain(..)
            .map(|frame| FrameItem::Child(Box::new(frame))),
    );
    result.outcomes = emitted.outcomes;
    result.events = emitted.events;
    Ok(result)
}

#[cfg(test)]
pub fn run_round_end_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_round_end_settlement_with_cleanup(
        managers,
        pool,
        catalog,
        determinism,
        context,
        owner_uids,
        drain::DefenderCardCleanupOwner::DeathAction,
    )
}

fn run_round_end_settlement_with_cleanup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
    defender_card_cleanup_owner: drain::DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let mut result = begin_round_phase(RoundPhase::EntitySettlement);
    let ops = damage_over_time::settlement_rule_ops(managers, owner_uids);
    append_round_phase(
        &mut result,
        drain::run_buff_act_ops(managers, pool, catalog, determinism, context, ops)?,
    );
    let event = BattleEvent::Kind(EventKind::RoundEndEntitySettlement);
    let mut buff_acts = drain::run_grouped_owner_event_lanes_with_cleanup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        event.clone(),
        owner_uids,
        &[drain::ReactionLane::BuffActs],
        defender_card_cleanup_owner,
    )?;
    if let Some(index) = buff_acts.events.iter().position(|item| item == &event) {
        buff_acts.events.remove(index);
    }
    append_round_phase(&mut result, buff_acts);
    let duration = drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Buff(
            BuffCommand::AdvanceDuration(
                BuffDurationAdvance::new(
                    effect_time::ROUND_END_ENTITY_SETTLEMENT,
                    owner_uids.to_vec(),
                    None,
                )
                .expect("round-end settlement effect time is registered"),
            ),
        ))],
    )?;
    append_round_phase(&mut result, duration);
    Ok(result)
}

fn begin_round_phase(phase: RoundPhase) -> DrainResult {
    DrainResult {
        frames: vec![SemanticFrame {
            owner: FrameOwner::RoundPhase(phase),
            trigger: FrameTrigger::Active,
            items: Vec::new(),
        }],
        ..Default::default()
    }
}

fn begin_round_start_event() -> DrainResult {
    DrainResult {
        frames: vec![SemanticFrame {
            owner: FrameOwner::RoundPhase(RoundPhase::RoundStartEvent),
            trigger: FrameTrigger::Active,
            items: vec![FrameItem::Child(Box::new(SemanticFrame {
                owner: FrameOwner::EventRule,
                trigger: FrameTrigger::Event(BattleEvent::RoundStart),
                items: Vec::new(),
            }))],
        }],
        ..Default::default()
    }
}

fn append_round_phase(result: &mut DrainResult, next: DrainResult) {
    append_round_phase_frames(result, next, false);
}

fn append_opening_round_phase(result: &mut DrainResult, next: DrainResult) {
    append_round_phase_frames(result, next, true);
}

fn append_round_phase_frames(
    result: &mut DrainResult,
    next: DrainResult,
    flatten_setup_side: bool,
) {
    result.outcomes.extend(next.outcomes);
    result.events.extend(next.events);
    let root = result.frames.first_mut().expect("round phase has a root");
    let items = if matches!(
        root.owner,
        FrameOwner::RoundPhase(RoundPhase::RoundStartEvent)
    ) {
        let [FrameItem::Child(event)] = root.items.as_mut_slice() else {
            unreachable!("round-start event phase has one event owner")
        };
        &mut event.items
    } else {
        &mut root.items
    };
    let event = matches!(
        root.owner,
        FrameOwner::RoundPhase(RoundPhase::RoundStartEvent)
    )
    .then_some(BattleEvent::RoundStart);
    for frame in next.frames {
        if let Some(event) = event.as_ref() {
            append_to_event(items, frame, event);
        } else if (flatten_setup_side && matches!(frame.owner, FrameOwner::SetupSide(_)))
            || (matches!(frame.owner, FrameOwner::Command)
                && matches!(frame.trigger, FrameTrigger::Active))
            || (matches!(
                root.owner,
                FrameOwner::RoundPhase(RoundPhase::RoundStartSync)
            ) && matches!(frame.owner, FrameOwner::EventRule)
                && matches!(&frame.trigger, FrameTrigger::Event(BattleEvent::RoundStart)))
            || (matches!(
                root.owner,
                FrameOwner::RoundPhase(RoundPhase::EntitySettlement)
            ) && matches!(frame.owner, FrameOwner::EventRule)
                && matches!(
                    &frame.trigger,
                    FrameTrigger::Event(BattleEvent::Kind(EventKind::RoundEndEntitySettlement))
                ))
        {
            items.extend(frame.items);
        } else {
            items.push(FrameItem::Child(Box::new(frame)));
        }
    }
}

fn append_to_event(items: &mut Vec<FrameItem>, frame: SemanticFrame, event: &BattleEvent) {
    let transparent = (matches!(frame.owner, FrameOwner::Command)
        && matches!(frame.trigger, FrameTrigger::Active))
        || (matches!(frame.owner, FrameOwner::EventRule)
            && matches!(&frame.trigger, FrameTrigger::Event(trigger) if trigger == event))
        || matches!(
            frame.owner,
            FrameOwner::SetupSide(_) | FrameOwner::SetupEntity { .. }
        );
    if !transparent {
        items.push(FrameItem::Child(Box::new(frame)));
        return;
    }
    for item in frame.items {
        match item {
            FrameItem::Child(child) => append_to_event(items, *child, event),
            item => items.push(item),
        }
    }
}

pub(crate) struct AiTurnPlan {
    choices: Option<Vec<AiSkillChoice>>,
}

impl AiTurnPlan {
    pub(crate) fn new(
        round: ActionRound,
        captured: Option<Vec<AiSkillChoice>>,
        cards: &[sonettobuf::CardInfo],
    ) -> Result<Self, String> {
        // Enemies do not act in an allied extra round, so a captured enemy action there has no owner.
        if matches!(round, ActionRound::AlliedExtra(_))
            && let Some(captured) = captured.as_ref().filter(|choices| !choices.is_empty())
        {
            return Err(format!(
                "captured enemy actions in an allied extra round: {captured:?}"
            ));
        }
        let choices = match round {
            ActionRound::Standard => Some(captured.unwrap_or_else(|| {
                cards
                    .iter()
                    .filter_map(|card| {
                        Some(AiSkillChoice {
                            source_uid: card.uid?,
                            skill_id: card.skill_id?,
                            target_uid: card.target_uid.unwrap_or_default(),
                        })
                    })
                    .collect()
            })),
            ActionRound::AlliedExtra(_) => {
                let choices: Vec<_> = cards
                    .iter()
                    .filter_map(|card| {
                        Some(AiSkillChoice {
                            source_uid: card.uid?,
                            skill_id: card.skill_id?,
                            target_uid: card.target_uid.unwrap_or_default(),
                        })
                    })
                    .collect();
                (!choices.is_empty()).then_some(choices)
            }
        };
        Ok(Self { choices })
    }

    pub(crate) fn observe(&mut self, result: &DrainResult) {
        let Some(choices) = &mut self.choices else {
            return;
        };
        let canceled_owners = canceled_ai_owners(result);
        choices.retain(|choice| !canceled_owners.contains(&choice.source_uid));
    }

    pub(crate) fn into_choices(self) -> Option<Vec<AiSkillChoice>> {
        self.choices
    }
}

fn canceled_ai_owners(result: &DrainResult) -> Vec<i64> {
    let mut canceled_owners = Vec::new();
    for outcome in &result.outcomes {
        let changes = match outcome {
            RuleOutcome::Card(changes) => Some(changes.as_ref()),
            RuleOutcome::MonsterChange(changes) => changes.cards.as_ref(),
            RuleOutcome::MonsterChangeCleanup(changes) => changes.cards.as_ref(),
            _ => None,
        };
        let Some(changes) = changes.filter(|changes| {
            changes.kind == crate::engine::manager::card::CardChangeKind::AiCardsInvalidated
        }) else {
            continue;
        };
        canceled_owners.extend(
            changes
                .ai_invalidations
                .iter()
                .filter_map(|invalidated| invalidated.card.uid),
        );
    }
    canceled_owners
}

/// Executes registered AI choices through the same skill and manager pipeline.
#[cfg(test)]
pub fn run_ai_actions(
    fight: &sonettobuf::Fight,
    battle: BattleAccess<'_>,
    choices: impl IntoIterator<Item = AiSkillChoice>,
    promotions: &[crate::engine::fight::reserve::Promotion],
) -> Result<DrainResult, DrainError> {
    run_ai_actions_for_round(fight, battle, ActionRound::Standard, choices, promotions)
}

pub(crate) fn run_ai_actions_for_round(
    fight: &sonettobuf::Fight,
    battle: BattleAccess<'_>,
    action_round: ActionRound,
    choices: impl IntoIterator<Item = AiSkillChoice>,
    promotions: &[crate::engine::fight::reserve::Promotion],
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    defender_entry::with_defender_entry_window(
        managers,
        crate::engine::manager::entity::DefenderEntryWindow::Immediate,
        |managers| {
            run_ai_actions_for_round_body(
                fight,
                BattleAccess::new(managers, pool, catalog, determinism, context),
                action_round,
                choices,
                promotions,
            )
        },
    )
}

fn run_ai_actions_for_round_body(
    fight: &sonettobuf::Fight,
    battle: BattleAccess<'_>,
    action_round: ActionRound,
    choices: impl IntoIterator<Item = AiSkillChoice>,
    promotions: &[crate::engine::fight::reserve::Promotion],
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut result = DrainResult::default();
    let mut canceled_owners = Vec::new();
    for (index, choice) in choices.into_iter().enumerate() {
        if crate::engine::round::outcome::battle_ended(fight, pool, managers)
            && managers.hp.current(choice.source_uid) > 0
        {
            break;
        }
        if canceled_owners.contains(&choice.source_uid) {
            continue;
        }
        managers
            .execute_card(CardCommand::ConsumeAiQueueHead(
                crate::engine::manager::card::CardConsumeAiQueueHead {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "AiActionQueueConsume"),
                    },
                    owner_uid: choice.source_uid,
                },
            ))
            .map_err(|error| DrainError::Command(error.into()))?;
        let current_pool = pool.runtime_view(managers);
        let pool = &current_pool;
        let card_index = index as i32 + 1;
        if managers.hp.current(choice.source_uid) <= 0 {
            let promotion = promotions
                .iter()
                .find(|promotion| promotion.defeated_uid == choice.source_uid);
            let resource_owner_uid = match promotion {
                Some(promotion)
                    if managers.fight_version() == FightVersion::V6
                        || promotion.queued_reserve.is_some() =>
                {
                    Some(promotion.entering_uid)
                }
                Some(_) => None,
                None if matches!(
                    managers.entity.roster_lane(choice.source_uid),
                    Some(
                        RosterLane::Reserve
                            | RosterLane::RetiringReserve
                            | RosterLane::Replaced
                            | RosterLane::Inactive
                    )
                ) =>
                {
                    None
                }
                None => Some(choice.source_uid),
            };
            push_attributed_cue(
                &mut result.frames,
                choice.source_uid,
                RoundCue::CardInvalid {
                    card_index,
                    team_type: managers
                        .buff
                        .team_type(choice.source_uid)
                        .unwrap_or_default(),
                    reason: CardInvalidReason::Default,
                },
            );
            let is_ultimate = pool.entity(choice.source_uid).is_some_and(|entity| {
                crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
                    managers,
                    choice.skill_id,
                    entity,
                )
            });
            if let Some((resource_owner_uid, delta)) = resource_owner_uid.and_then(|owner_uid| {
                card_play_resource_delta(
                    managers,
                    owner_uid,
                    catalog.grants_resource_on_card_play(choice.skill_id),
                    is_ultimate,
                )
                .map(|delta| (owner_uid, delta))
            }) {
                append(
                    &mut result,
                    run_card_composition_rewards(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        CARD_PLAY_ORIGIN,
                        [(resource_owner_uid, delta)],
                    )?,
                );
            }
            continue;
        }
        if matches!(action_round, ActionRound::AlliedExtra(_)) {
            let is_ultimate = pool.entity(choice.source_uid).is_some_and(|entity| {
                crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
                    managers,
                    choice.skill_id,
                    entity,
                )
            });
            if let Some(delta) = card_play_resource_delta(
                managers,
                choice.source_uid,
                catalog.grants_resource_on_card_play(choice.skill_id),
                is_ultimate,
            ) {
                append(
                    &mut result,
                    run_card_composition_rewards(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        CARD_PLAY_ORIGIN,
                        [(choice.source_uid, delta)],
                    )?,
                );
            }
            continue;
        }
        if card_skill_is_blocked(managers, catalog, choice.source_uid, choice.skill_id) {
            push_attributed_cue(
                &mut result.frames,
                choice.source_uid,
                RoundCue::CardInvalid {
                    card_index,
                    team_type: managers
                        .buff
                        .team_type(choice.source_uid)
                        .unwrap_or_default(),
                    reason: CardInvalidReason::Default,
                },
            );
            let is_ultimate = pool.entity(choice.source_uid).is_some_and(|entity| {
                crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
                    managers,
                    choice.skill_id,
                    entity,
                )
            });
            if let Some(delta) = card_play_resource_delta(
                managers,
                choice.source_uid,
                catalog.grants_resource_on_card_play(choice.skill_id),
                is_ultimate,
            ) {
                append(
                    &mut result,
                    run_card_composition_rewards(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        CARD_PLAY_ORIGIN,
                        [(choice.source_uid, delta)],
                    )?,
                );
            }
            continue;
        }
        if let Some(entity) = pool.entity(choice.source_uid)
            && crate::engine::mechanic::card::CardMechanic.is_ultimate_skill(
                managers,
                choice.skill_id,
                entity,
            )
            && !crate::engine::mechanic::card::CardMechanic.ultimate_ready(managers, entity)
        {
            push_attributed_cue(
                &mut result.frames,
                choice.source_uid,
                RoundCue::CardInvalid {
                    card_index,
                    team_type: managers
                        .buff
                        .team_type(choice.source_uid)
                        .unwrap_or_default(),
                    reason: CardInvalidReason::Default,
                },
            );
            continue;
        }
        managers
            .execute_card(CardCommand::RecordAiCast(
                crate::engine::manager::card::CardRecordAiCast {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "AiActionCast"),
                    },
                    owner_uid: choice.source_uid,
                },
            ))
            .map_err(|error| DrainError::Command(error.into()))?;
        let mut invocation: crate::engine::skill::action::SkillInvocation =
            crate::engine::skill::action::SkillRequest {
                source_uid: choice.source_uid,
                skill_id: choice.skill_id,
            }
            .into();
        invocation.card_index = card_index;
        if choice.target_uid != 0
            && catalog.logic_target(choice.skill_id)
                != crate::engine::skill::target::request::SOURCE_TARGET_CODE
        {
            invocation.target =
                crate::engine::skill::action::SkillTarget::Explicit(choice.target_uid);
        }
        let action_result = run_active_action(
            managers,
            pool,
            catalog,
            determinism,
            context,
            ActiveActionRequest {
                skill: invocation,
                grants_ex_point: true,
                grant_after_action: false,
                composition_rewards: Vec::new(),
                assist_payment: None,
                prelude: Vec::new(),
            },
        )?;
        canceled_owners.extend(canceled_ai_owners(&action_result));
        append(&mut result, action_result);
    }
    append(
        &mut result,
        drain::run_command_group(
            managers,
            pool,
            catalog,
            determinism,
            context,
            [RuleOp::Command(BattleCommand::Card(
                CardCommand::SetAiQueue(CardSetAiQueue {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "AiActionQueueSettlement"),
                    },
                    cards: Vec::new(),
                }),
            ))],
        )?,
    );
    Ok(result)
}

pub fn run_no_action_round(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    for &owner_uid in owner_uids {
        append(
            &mut result,
            drain::run_group_event(
                BattleAccess::new(managers, pool, catalog, determinism, context),
                BattleEvent::Kind(EventKind::NoActionRound),
                drain::ReactionLane::Skills,
                Some(std::slice::from_ref(&owner_uid)),
            )?,
        );
    }
    Ok(result)
}

pub fn run_wave_entry_setup(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let mut result = begin_round_phase(RoundPhase::EntityEntrySetup);
    for &entering_uid in owner_uids {
        let event = BattleEvent::EntityEntered {
            target_uid: entering_uid,
            entry: EntityEntry::Wave,
        };
        append_entry_event(
            &mut result,
            event.clone(),
            drain::run_owner_event(
                managers,
                pool,
                catalog,
                determinism,
                context,
                event,
                std::slice::from_ref(&entering_uid),
            )?,
        );
    }
    for (stage, priority) in [(SetupStage::RoundStartCondition, 100)] {
        let next = drain::run_setup_stage_for_owners(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            stage,
            priority,
            owner_uids,
        )?;
        result.outcomes.extend(next.outcomes);
        result.events.extend(next.events);
        let root = result
            .frames
            .first_mut()
            .expect("entry-setup phase has a root");
        for frame in next.frames {
            if matches!(frame.owner, FrameOwner::SetupSide(_)) {
                root.items.extend(frame.items);
            } else {
                root.items.push(FrameItem::Child(Box::new(frame)));
            }
        }
    }
    Ok(result)
}

pub fn run_wave_entry(
    change: crate::engine::manager::wave::WaveAdvanced,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    let root = crate::engine::runtime::record::push_root(
        &mut result.frames,
        crate::engine::runtime::record::FrameOwner::StageWave { wave: change.wave },
        crate::engine::runtime::record::FrameTrigger::Active,
    );
    crate::engine::runtime::record::push_change(
        &mut result.frames,
        &root,
        BattleChange::WaveAdvanced(Box::new(change.clone())),
    );
    Ok(result)
}

fn append_entry_event(result: &mut DrainResult, event: BattleEvent, next: DrainResult) {
    result.outcomes.extend(next.outcomes);
    result.events.extend(next.events);
    let mut event_frame = SemanticFrame {
        owner: FrameOwner::EventRule,
        trigger: FrameTrigger::Event(event.clone()),
        items: Vec::new(),
    };
    for frame in next.frames {
        append_to_event(&mut event_frame.items, frame, &event);
    }
    let root = result
        .frames
        .first_mut()
        .expect("entry-setup phase has a root");
    root.items.push(FrameItem::Child(Box::new(event_frame)));
}

fn append(result: &mut DrainResult, next: DrainResult) {
    result.outcomes.extend(next.outcomes);
    result.events.extend(next.events);
    result.frames.extend(next.frames);
}

#[cfg(test)]
mod tests;
