use super::*;

#[derive(Clone, Copy)]
pub(super) struct Scope<'a> {
    pub(super) base_pool: &'a TargetPool,
    pub(super) frame_path: &'a FramePath,
    pub(super) action_scope: Option<&'a FramePath>,
    pub(super) trigger: &'a SkillOpTrigger,
}

pub(super) enum OutcomeRecording {
    Deferred,
    InlineInjuryBank,
}

pub(super) struct Committed {
    pub(super) outcome: RuleOutcome,
    pub(super) followups: Vec<(RuleOp, OutputOwner)>,
    pub(super) claimed_counters: Vec<QueuedOp>,
    pub(super) entry_halo_fanout: bool,
    pub(super) recording: OutcomeRecording,
}

pub(super) fn apply(
    access: DrainAccess<'_>,
    scope: Scope<'_>,
    queue: &mut VecDeque<QueuedOp>,
    bus: &mut EventBus,
    command: RuleOp,
) -> Result<Committed, DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    let Scope {
        base_pool,
        frame_path,
        action_scope,
        trigger,
    } = scope;
    let command = prepare_command(managers, pool, determinism, command);
    let recovery = state.defeats.recovery(&managers.hp, trigger, &command);

    let entry_halo_fanout = matches!(
        &command,
        RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Buff(
            crate::engine::manager::buff::BuffCommand::FanoutEntryHalos(_)
        ))
    );
    let direct_hp = matches!(
        &command,
        RuleOp::Command(BattleCommand::Hp(_) | BattleCommand::HpBatch(_))
    );

    // This is the single durable commit point for non-skill RuleOps.
    // The returned outcome describes committed changes and follow-ups.
    let (mut outcome, recording) = match super::injury_bank::try_commit(
        DrainAccess {
            managers: &mut *managers,
            pool,
            catalog,
            determinism: &mut *determinism,
            result: &mut *result,
            state: &mut *state,
        },
        scope,
        bus,
        command,
    )? {
        Ok(outcome) => (outcome, OutcomeRecording::InlineInjuryBank),
        Err(command) => {
            let outcome = match command {
                RuleOp::Command(BattleCommand::ActionInjuryAccrual(accrual)) => {
                    let count = active_skill_scope_path(&result.frames, frame_path)
                        .and_then(|path| state.action_injury_count(&path, accrual.source_uid, pool))
                        .unwrap_or_default();
                    match accrual.settlement(count) {
                        Some(command) => execute_rule_op(
                            managers,
                            bus,
                            determinism,
                            RuleOp::Command(BattleCommand::Buff(command)),
                        )?,
                        None => RuleOutcome::StateChanged,
                    }
                }
                RuleOp::Command(BattleCommand::ThresholdSkill(command))
                    if command.invocation.start
                        == crate::engine::skill::action::SkillStart::Banked =>
                {
                    managers.bank_rule_progress(
                        command.owner_uid,
                        command.buff_uid,
                        command.key,
                        command.threshold,
                        command.delta,
                    );
                    RuleOutcome::StateChanged
                }
                RuleOp::Command(BattleCommand::ThresholdSkill(command))
                    if command.invocation.start
                        == crate::engine::skill::action::SkillStart::AfterCurrentAction
                        && state.innermost_open_action(frame_path).is_some() =>
                {
                    managers.bank_rule_progress(
                        command.owner_uid,
                        command.buff_uid,
                        command.key,
                        command.threshold,
                        command.delta,
                    );
                    RuleOutcome::StateChanged
                }
                command => execute_rule_op(managers, bus, determinism, command)?,
            };
            (outcome, OutcomeRecording::Deferred)
        }
    };
    if let Some(recovery) = recovery {
        state.defeats.record_recovery(recovery, &outcome);
    }
    let hp_changes = match &mut outcome {
        RuleOutcome::Hp(hit) => std::slice::from_mut(hit.as_mut()),
        RuleOutcome::HpBatch(hits) => hits.as_mut_slice(),
        _ => &mut [],
    };
    if direct_hp
        && matches!(trigger, SkillOpTrigger::Active)
        && let Some(action_path) = action_scope
    {
        state.record_direct_criticals(
            action_path,
            crate::engine::skill::action::DirectCriticals {
                damage: hp_changes.iter().any(|hit| hit.changes.critical_damage()),
                primary_damage: hp_changes
                    .iter()
                    .any(|hit| hit.changes.critical_primary_damage()),
                origin_damage: hp_changes
                    .iter()
                    .any(|hit| hit.changes.critical_origin_damage()),
                heal: hp_changes.iter().any(|hit| hit.critical_heal()),
            },
        );
    }
    if let Some(chain) = state.action_chain(frame_path) {
        state.shield_counter.earn(
            chain,
            hp_changes
                .iter_mut()
                .flat_map(|hit| std::mem::take(&mut hit.shield_counter_credits))
                .filter(|&credit| {
                    !super::super::shield_counter::is_reentrant(&result.frames, frame_path, credit)
                }),
        );
    }
    let claimed_counters =
        match &outcome {
            RuleOutcome::SkillLifecycle(
                crate::engine::skill::action::SkillLifecycle::ActionCompleted(action),
            ) if state.action_in_progress(frame_path) => state
                .action_chain(frame_path)
                .map_or_else(Vec::new, |chain| {
                    state
                        .shield_counter
                        .claim(&chain, frame_path, action, managers)
                }),
            _ => Vec::new(),
        };
    let transformed = match &outcome {
        RuleOutcome::Entity(changes)
            if matches!(
                changes.operation,
                crate::engine::manager::entity::EntityOperation::Transform { .. }
            ) =>
        {
            Some(changes.as_ref())
        }
        RuleOutcome::MonsterChange(changes) => Some(&changes.entity),
        _ => None,
    };
    if let Some(changes) = transformed {
        let current_pool = base_pool.runtime_view(managers);
        if current_pool
            .team_type(changes.target_uid)
            .is_some_and(|team| crate::engine::fight::rules::Side::Defender.is(team))
        {
            match managers.entity.defender_entry_window() {
                crate::engine::manager::entity::DefenderEntryWindow::Deferred => {
                    managers.entity.queue_defender_entry(changes.target_uid);
                }
                crate::engine::manager::entity::DefenderEntryWindow::Immediate => {
                    managers.entity.clear_defender_entry(changes.target_uid);
                }
            }
        }
        let active_skills =
            crate::engine::skill::subscriber::active_skills(&current_pool, managers);
        state.retire_replaced_subscriber_casts(
            changes.target_uid,
            active_skills.iter().filter_map(|(owner_uid, skill_id)| {
                (*owner_uid == changes.target_uid).then_some(*skill_id)
            }),
        );
    }
    if let RuleOutcome::ActiveSkillTargetsModified(additional_count) = outcome {
        let action_scope = action_scope
            .cloned()
            .ok_or(DrainError::MissingActiveSkillContext)?;
        state.add_target_modifier(action_scope, additional_count);
    }
    let followups = outcome.followups();
    let damage_amount = outcome.applied_damage();
    let death_count = outcome.death_count();
    let guard_break_count = outcome.guard_break_count();
    let injured_targets = outcome.injured_targets();
    if !injured_targets.is_empty()
        && let Some(action_path) = active_skill_scope_path(&result.frames, frame_path)
    {
        state.record_injuries(action_path, &injured_targets);
    }
    if (damage_amount > 0 || death_count > 0 || guard_break_count > 0)
        && matches!(trigger, SkillOpTrigger::Active)
        && let Some(queued) = queue.iter_mut().find(|queued| {
            matches!(queued.trigger, SkillOpTrigger::Active)
                && queued.frame_path.as_ref() == Some(frame_path)
                && matches!(queued.op, RuleOp::Skill(_))
        })
        && let Some(execution) = queued.skill_execution.as_mut()
    {
        execution.record_damage(damage_amount);
        execution.record_guard_breaks(guard_break_count);
    }

    Ok(Committed {
        outcome,
        followups,
        claimed_counters,
        entry_halo_fanout,
        recording,
    })
}
