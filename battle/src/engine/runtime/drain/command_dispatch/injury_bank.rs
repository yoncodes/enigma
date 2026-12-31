use super::*;
use crate::engine::{
    manager::{
        hp_batch::HpBatchStepper,
        hp_ops::injury_bank::{self, Settlement},
    },
    runtime::{change::BattleChange, executor::outcome::hp_changes},
};

enum BatchShape {
    Single,
    Batch,
}

pub(super) fn try_commit(
    access: DrainAccess<'_>,
    scope: super::commit::Scope<'_>,
    bus: &mut EventBus,
    command: RuleOp,
) -> Result<Result<RuleOutcome, RuleOp>, DrainError> {
    let DrainAccess {
        managers,
        catalog,
        determinism,
        result,
        state,
        ..
    } = access;
    if !crate::engine::skill::buff_act::injury_bank::has_active_bank(managers) {
        return Ok(Err(command));
    }
    let (shape, mut stepper) = match &command {
        RuleOp::Command(BattleCommand::Hp(hp)) => (
            BatchShape::Single,
            HpBatchStepper::from_single(*hp, managers),
        ),
        RuleOp::Command(BattleCommand::HpBatch(commands)) => (
            BatchShape::Batch,
            HpBatchStepper::from_batch(commands.clone(), managers),
        ),
        RuleOp::Command(BattleCommand::LinkedDamage(hits)) => (
            BatchShape::Batch,
            HpBatchStepper::from_linked(hits.clone(), managers),
        ),
        RuleOp::Command(BattleCommand::LinkedDamageWithDeactivation(batch)) => (
            BatchShape::Batch,
            HpBatchStepper::from_linked(batch.hits.clone(), managers),
        ),
        _ => return Ok(Err(command)),
    };
    let has_heals = stepper
        .has_injury_bank_heals(managers)
        .map_err(RuleExecutionError::Hp)?;
    if !has_heals {
        return Ok(Err(command));
    }

    let super::commit::Scope {
        base_pool,
        frame_path,
        trigger,
        ..
    } = scope;
    let action_scope = active_skill_scope_path(&result.frames, frame_path);
    let event_scope = event_scope_path(&result.frames, frame_path);
    let entry_halo_scope = entity_entry_halo_scope_path(&result.frames, frame_path);
    let current_skill = match owner_at_path(&result.frames, frame_path) {
        FrameOwner::Skill {
            source_uid,
            skill_id,
            target_uid,
            ..
        }
        | FrameOwner::ConduitSkill {
            source_uid,
            skill_id,
            target_uid,
            ..
        } => Some((*source_uid, *skill_id, *target_uid)),
        _ => None,
    };
    let ancestor_reactive_skills =
        crate::engine::runtime::record::ancestor_reactive_skills(&result.frames, frame_path);
    let reaction_parent = super::super::reaction_scope::parent_path(
        &result.frames,
        frame_path,
        &event_scope,
        trigger,
    )
    .to_vec();
    let context = state.context();
    let action_path = action_scope.as_deref();

    let mut executions = Vec::new();
    while let Some(mut prepared) = stepper.next_hit(managers).map_err(RuleExecutionError::Hp)? {
        let mut settled_banks = Vec::new();
        for bank in prepared.take_injury_bank() {
            let (update, heals) = bank.commit_update(managers);
            push_change(
                &mut result.frames,
                frame_path,
                BattleChange::Buff(Box::new(update.clone())),
            );
            let mut settled_heals = Vec::with_capacity(heals.len());
            for heal in heals {
                let (changes, amount) = injury_bank::commit_heal(managers, heal);
                push_change(
                    &mut result.frames,
                    frame_path,
                    BattleChange::Hp(Box::new(changes.clone())),
                );
                let heal_events = injury_bank::heal_events(&changes, amount);
                result.events.extend(heal_events.iter().cloned());
                settled_heals.push((changes, amount));
                let terminal_owner_uids = managers
                    .terminal_outcome()
                    .and_then(|outcome| outcome.winning_team())
                    .map(|winning_team| base_pool.team_uids(winning_team));
                let current_pool = base_pool.runtime_view(managers);
                let mut reactions = dispatch_event_groups(
                    ReactionAccess {
                        pool: &current_pool,
                        managers,
                        catalog,
                        determinism,
                    },
                    state,
                    &[heal_events],
                    EventFrame {
                        parent_path: &reaction_parent,
                        reuse_path: frame_path,
                        action_path,
                        entry_halo_scope: Some(&entry_halo_scope),
                        current_skill,
                        ancestor_reactive_skills: &ancestor_reactive_skills,
                    },
                    ReactionSelection {
                        execute_unscoped_after_action: context.current_round > 0,
                        publication_phase:
                            crate::engine::event::subscription::PublicationPhase::AfterPublish,
                        owner_uids: terminal_owner_uids.as_deref(),
                        lane: None,
                    },
                    None,
                    None,
                )?;
                state
                    .defer_hp_thresholds(action_path, std::mem::take(&mut reactions.hp_thresholds));
                state.defer_attacked_skills(
                    action_path,
                    std::mem::take(&mut reactions.attacked_skills),
                );
                state.defer_before_after_hit_observers(
                    action_path,
                    std::mem::take(&mut reactions.before_after_hit_observers),
                );
                state.defer_after_hit_skills(
                    action_path,
                    std::mem::take(&mut reactions.after_hit_skills),
                );
                state.defer_after_hit_shell(
                    action_path,
                    std::mem::take(&mut reactions.after_hit_shell),
                );
                state.defer_after_hit(action_path, std::mem::take(&mut reactions.after_hit));
                let after_action = std::mem::take(&mut reactions.after_action);
                if action_path.is_some() {
                    state.defer_after_action(action_path, after_action);
                } else {
                    reactions.after_publish.extend(after_action);
                }
                let after_settlement = std::mem::take(&mut reactions.after_settlement);
                let immediate: VecDeque<_> = reactions
                    .into_ordered()
                    .into_iter()
                    .chain(after_settlement)
                    .collect();
                if !immediate.is_empty() {
                    drain_nested_queue(
                        managers,
                        &current_pool,
                        catalog,
                        determinism,
                        immediate,
                        result,
                        state,
                    )?;
                }
            }
            settled_banks.push(Settlement {
                update,
                heals: settled_heals,
            });
        }
        let execution = prepared.commit_damage(managers, settled_banks);
        for part in execution.parts() {
            for change in hp_changes::damage_part_without_deaths(part) {
                push_change(&mut result.frames, frame_path, change);
            }
            let hp_lost = part
                .changes
                .events()
                .into_iter()
                .filter(|event| matches!(event, BattleEvent::HpLost { .. }))
                .collect::<Vec<_>>();
            if !hp_lost.is_empty() {
                let current_pool = base_pool.runtime_view(managers);
                super::publication::drain_after_each_hit(
                    DrainAccess {
                        managers: &mut *managers,
                        pool: &current_pool,
                        catalog,
                        determinism: &mut *determinism,
                        result: &mut *result,
                        state: &mut *state,
                    },
                    EventFrame {
                        parent_path: &reaction_parent,
                        reuse_path: frame_path,
                        action_path,
                        entry_halo_scope: Some(&entry_halo_scope),
                        current_skill,
                        ancestor_reactive_skills: &ancestor_reactive_skills,
                    },
                    context,
                    hp_lost,
                )?;
            }
            if let Some(pending) = part.pending_leech
                && let Some(leech) = managers.commit_hit_leech(pending)
            {
                push_change(
                    &mut result.frames,
                    frame_path,
                    crate::engine::runtime::change::BattleChange::Hp(Box::new(leech)),
                );
            }
        }
        for event in execution.post_injury_bank_events() {
            bus.push(event);
        }
        executions.push(execution);
    }

    let outcome = match shape {
        BatchShape::Single => {
            let mut hit = executions
                .pop()
                .expect("a single HP command commits one primary result");
            hit.redirected = executions.pop().map(Box::new);
            RuleOutcome::Hp(Box::new(hit))
        }
        BatchShape::Batch => RuleOutcome::HpBatch(executions),
    };
    Ok(Ok(outcome))
}
