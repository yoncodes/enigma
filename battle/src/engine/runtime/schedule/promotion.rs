use super::*;
use crate::engine::fight::rules::Side;
use crate::engine::{
    fight::reserve::{Promotion, PromotionBatch},
    mechanic::reserve_cycle::{self, Window},
};

pub(crate) fn sync_cycle_roster(
    fight: &mut sonettobuf::Fight,
    managers: &mut BattleManagers,
    pool: &mut TargetPool,
    actions: &DrainResult,
) {
    if actions
        .outcomes
        .iter()
        .any(|outcome| matches!(outcome, RuleOutcome::ReserveCycleCommitted))
        && pool.roster_changed(managers)
    {
        managers.sync_entities(fight);
        managers.sync_roster(fight);
        *pool = TargetPool::from_fight_with_catalog(pool.catalog(), fight);
    }
}

pub(in crate::engine::runtime) fn run_cycles(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    settle_cycles(
        managers,
        pool,
        catalog,
        determinism,
        context,
        Window::AfterAction,
    )
}

pub(super) fn settle_reaction_cycles(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    result: &mut DrainResult,
) -> Result<(), DrainError> {
    let defeated = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::EntityDied(death) => Some(death.target_uid),
            _ => None,
        })
        .collect::<Vec<_>>();
    if defeated.is_empty() {
        return Ok(());
    }
    let next = settle_cycles(
        managers,
        pool,
        catalog,
        determinism,
        context,
        Window::AfterReaction(&defeated),
    )?;
    if let Some(frame) = result.frames.last_mut().filter(|frame| {
        matches!(
            frame.owner,
            FrameOwner::RoundPhase(RoundPhase::RoundStartLossReactions)
                | FrameOwner::BuffAct { .. }
        )
    }) {
        result.outcomes.extend(next.outcomes);
        result.events.extend(next.events);
        let children = next
            .frames
            .into_iter()
            .map(|frame| FrameItem::Child(Box::new(frame)));
        if frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartLossReactions)
            && let Some(child_items) = frame.items.iter_mut().rev().find_map(|item| match item {
                FrameItem::Child(child) => Some(&mut child.items),
                _ => None,
            })
        {
            child_items.extend(children);
        } else {
            frame.items.extend(children);
        }
    } else {
        append(result, next);
    }
    Ok(())
}

fn record_promotion_entry_rounds(
    managers: &mut BattleManagers,
    promotions: &PromotionBatch,
    current_round: i32,
) {
    for promotion in promotions.promotions() {
        managers
            .entity
            .record_entry_round(promotion.entering_uid, current_round);
    }
}

fn settle_cycles(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    window: Window<'_>,
) -> Result<DrainResult, DrainError> {
    if crate::engine::round::outcome::battle_ended_for_battle_id(context.battle_id, pool, managers)
    {
        return Ok(DrainResult::default());
    }
    let promotions = reserve_cycle::promote(managers, window);
    record_promotion_entry_rounds(managers, &promotions, context.current_round);
    let Some(team_type) = promotions
        .promotions()
        .first()
        .map(|promotion| promotion.team_type)
    else {
        if matches!(window, Window::AfterAction) {
            return run_wave_wipe_card_cleanup(pool, managers, catalog, determinism, context);
        }
        return Ok(DrainResult::default());
    };
    let mut result = run_cycles_batch(
        pool,
        managers,
        catalog,
        determinism,
        context,
        &promotions,
        team_type,
    )?;
    result.outcomes.push(RuleOutcome::ReserveCycleCommitted);
    Ok(result)
}

fn run_wave_wipe_card_cleanup(
    pool: &TargetPool,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    if managers.fight_version() != crate::engine::fight::versions::FightVersion::V7
        || !managers.wave.has_next_wave()
        || !crate::engine::round::outcome::defenders_defeated(pool, managers)
    {
        return Ok(DrainResult::default());
    }
    let team_type = Side::Defender.team_type();
    let has_cycle_to_sub = managers.entity.ordered_uids().any(|uid| {
        managers.entity.team_type(uid) == Some(team_type)
            && managers.buff.has_buff_act_kind(
                uid,
                crate::engine::skill::buff_act::registry::BuffActKind::CycleToSub,
            )
    });
    if !has_cycle_to_sub {
        return Ok(DrainResult::default());
    }
    let defeated_with_cards = managers
        .entity
        .ordered_uids()
        .filter(|&uid| {
            managers.entity.team_type(uid) == Some(team_type)
                && managers.hp.current(uid) <= 0
                && managers.card.has_uncleaned_ai_cards(uid)
        })
        .collect::<Vec<_>>();
    if defeated_with_cards.is_empty() {
        return Ok(DrainResult::default());
    }
    let pool = pool.runtime_view(managers);
    let mut phase = begin_round_phase(RoundPhase::ReserveCycle);
    phase.frames[0]
        .items
        .push(FrameItem::Cue(RoundCue::ReserveSplitStart { team_type }));
    let defeated = std::sync::Arc::<[i64]>::from(defeated_with_cards.as_slice());
    super::refill::append_entity_card_cleanup(
        &mut phase,
        BattleAccess::new(managers, &pool, catalog, determinism, context),
        defeated_with_cards,
        |owner| CardCommand::RemoveDefeatedAiOwner {
            owner,
            defeated: defeated.clone(),
        },
    )?;
    phase.frames[0]
        .items
        .push(FrameItem::Cue(RoundCue::ReserveSplitEnd { team_type }));
    Ok(phase)
}

pub fn run_promotions(
    pool: &TargetPool,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    promotions: &PromotionBatch,
) -> Result<DrainResult, DrainError> {
    record_promotion_entry_rounds(managers, promotions, context.current_round);
    let pool = pool.runtime_view(managers);
    let mut result = DrainResult::default();
    for promotion in promotions.promotions() {
        let cards = remove_cards(&pool, managers, catalog, determinism, context, promotion)?;
        let entered = settle_entry(
            &pool,
            managers,
            catalog,
            determinism,
            context,
            promotion,
            cards,
        )?;
        append(&mut result, entered);
    }
    retire(managers, promotions, &mut result)?;
    Ok(result)
}

pub(in super::super) fn run_defender_reserve_entries(
    battle: BattleAccess<'_>,
    promotions: &PromotionBatch,
    defeated_defenders: &[i64],
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    record_promotion_entry_rounds(managers, promotions, context.current_round);
    let pool = pool.runtime_view(managers);
    let mut phase = begin_round_phase(RoundPhase::DefenderReserveEntry);
    let defeated = std::sync::Arc::<[i64]>::from(defeated_defenders);
    super::refill::append_entity_card_cleanup(
        &mut phase,
        BattleAccess::new(managers, &pool, catalog, determinism, context),
        defeated_defenders.iter().copied(),
        |owner| CardCommand::RemoveDefeatedAiOwner {
            owner,
            defeated: defeated.clone(),
        },
    )?;
    for promotion in promotions.promotions() {
        let entered = settle_entry(
            &pool,
            managers,
            catalog,
            determinism,
            context,
            promotion,
            DrainResult::default(),
        )?;
        let event = reserve_entry_event(promotion.entering_uid);
        phase.outcomes.extend(entered.outcomes);
        phase.events.extend(entered.events);
        for frame in entered.frames {
            append_to_event(&mut phase.frames[0].items, frame, &event);
        }
    }
    Ok(phase)
}

fn run_cycles_batch(
    pool: &TargetPool,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    promotions: &PromotionBatch,
    team_type: i32,
) -> Result<DrainResult, DrainError> {
    let pool = pool.runtime_view(managers);
    let mut phase = begin_round_phase(RoundPhase::ReserveCycle);
    phase.frames[0]
        .items
        .push(FrameItem::Cue(RoundCue::ReserveSplitStart { team_type }));
    for promotion in promotions.promotions() {
        let cleanup = remove_cards(&pool, managers, catalog, determinism, context, promotion)?;
        phase.outcomes.extend(cleanup.outcomes);
        phase.events.extend(cleanup.events);
        phase.frames[0].items.extend(
            cleanup
                .frames
                .into_iter()
                .map(|frame| FrameItem::Child(Box::new(frame))),
        );
    }
    for promotion in promotions.promotions() {
        let entered = settle_entry(
            &pool,
            managers,
            catalog,
            determinism,
            context,
            promotion,
            DrainResult::default(),
        )?;
        append_round_phase(&mut phase, entered);
    }
    retire(managers, promotions, &mut phase)?;
    phase.frames[0]
        .items
        .push(FrameItem::Cue(RoundCue::ReserveSplitEnd { team_type }));
    Ok(phase)
}

fn remove_cards(
    pool: &TargetPool,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    promotion: &Promotion,
) -> Result<DrainResult, DrainError> {
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "ReservePromotion"),
    };
    let mut promoted = drain::run_command_group(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::remove_owner(crate::engine::manager::card::CardRemoveOwner {
                origin,
                owner_uid: promotion.defeated_uid,
                team_type: promotion.team_type,
            }),
        ))],
    )?;
    let composed_owners = promoted
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Card(changes) => Some(changes.composed_owners.as_slice()),
            _ => None,
        })
        .flatten()
        .copied()
        .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(*owner_uid))
        .collect::<Vec<_>>();
    let mut rewards = run_card_composition_rewards(
        managers,
        pool,
        catalog,
        determinism,
        context,
        origin,
        composed_owners.into_iter().map(|owner_uid| (owner_uid, 1)),
    )?;
    promoted.outcomes.append(&mut rewards.outcomes);
    promoted.events.append(&mut rewards.events);
    promoted
        .frames
        .first_mut()
        .expect("a promotion command group owns one root frame")
        .items
        .extend(
            rewards
                .frames
                .pop()
                .expect("composition rewards own one root frame")
                .items,
        );
    debug_assert!(rewards.frames.is_empty());
    Ok(promoted)
}

fn settle_entry(
    pool: &TargetPool,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    promotion: &Promotion,
    mut promoted: DrainResult,
) -> Result<DrainResult, DrainError> {
    let mut promotion = promotion.clone();
    let team_type = promotion.team_type;
    let entering_uid = promotion.entering_uid;
    let mut items = promoted
        .frames
        .drain(..)
        .map(|frame| FrameItem::Child(Box::new(frame)))
        .collect::<Vec<_>>();
    let queued = promotion.queued_reserve.take();
    items.push(FrameItem::Change(Box::new(BattleChange::EntityPromotion(
        Box::new(promotion),
    ))));
    if let Some(queued) = queued {
        items.push(FrameItem::Change(Box::new(BattleChange::ReserveQueued(
            Box::new(queued),
        ))));
    }
    if Side::Defender.is(team_type) {
        let event = BattleEvent::Kind(EventKind::DefenderReservePromoted);
        let settlement = drain::run_group_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            event.clone(),
            drain::ReactionLane::BuffActs,
            None,
        )?;
        for frame in settlement.frames {
            append_to_event(&mut items, frame, &event);
        }
        promoted.outcomes.extend(settlement.outcomes);
        promoted.events.extend(settlement.events);
    }
    let entered = drain::run_owner_event(
        managers,
        pool,
        catalog,
        determinism,
        context,
        reserve_entry_event(entering_uid),
        std::slice::from_ref(&entering_uid),
    )?;
    items.extend(
        entered
            .frames
            .into_iter()
            .map(|frame| FrameItem::Child(Box::new(frame))),
    );
    promoted.frames.push(SemanticFrame {
        owner: FrameOwner::Command,
        trigger: FrameTrigger::Active,
        items,
    });
    promoted.outcomes.extend(entered.outcomes);
    promoted.events.extend(entered.events);
    if Side::Defender.is(team_type) {
        managers.entity.queue_defender_entry(entering_uid);
    }
    Ok(promoted)
}

fn reserve_entry_event(entering_uid: i64) -> BattleEvent {
    BattleEvent::EntityEntered {
        target_uid: entering_uid,
        entry: EntityEntry::Reserve,
    }
}

fn retire(
    managers: &mut BattleManagers,
    promotions: &PromotionBatch,
    result: &mut DrainResult,
) -> Result<(), DrainError> {
    for promotion in promotions
        .promotions()
        .iter()
        .filter(|promotion| promotion.queued_reserve.is_some())
    {
        let retired = managers
            .entity
            .retire_reserve(promotion.defeated_uid)
            .map_err(|error| DrainError::Command(error.into()))?;
        result
            .frames
            .last_mut()
            .expect("reserve retirement follows a promotion")
            .items
            .push(FrameItem::Change(Box::new(BattleChange::ReserveRetired(
                retired,
            ))));
    }
    Ok(())
}
