use crate::engine::{
    manager::card::convert_and_use::Change,
    runtime::{change::BattleChange, schedule::card_skill_is_blocked},
    skill::action::{SkillExecutionMode, SkillInvocation, SkillRequest},
};

use super::*;

pub(super) fn run(
    access: DrainAccess<'_>,
    context: TargetContext,
    parent: &[usize],
    owner_uid: i64,
) -> Result<(), DrainError> {
    let DrainAccess {
        managers,
        pool,
        catalog,
        determinism,
        result,
        state,
    } = access;
    if managers.terminal_outcome().is_some() || managers.hp.current(owner_uid) <= 0 {
        return Ok(());
    }
    let owner = managers
        .entity
        .identity(owner_uid)
        .ok_or(DrainError::MissingCardStateTeam(owner_uid))?;
    let team_type = pool
        .team_type(owner_uid)
        .ok_or(DrainError::MissingCardStateTeam(owner_uid))?;
    let (cards, changes) = managers.card.convert_incantations(
        owner_uid,
        team_type,
        &owner.skill_group1,
        &owner.skill_group2,
    );
    if cards.is_empty() {
        return Ok(());
    }
    record(&mut result.frames, parent, Change::Started { owner_uid });
    for change in changes {
        record(&mut result.frames, parent, change);
    }

    let mut target_uid = active_skill_target_uid(&result.frames, parent);
    let mut last_cast = None;
    for card in cards {
        if managers.terminal_outcome().is_some() || managers.hp.current(owner_uid) <= 0 {
            break;
        }
        let Some((_, card_info)) = managers.card.converted_card(card) else {
            continue;
        };
        let Some(skill_id) = card_info.skill_id else {
            continue;
        };
        if card_skill_is_blocked(managers, catalog, owner_uid, skill_id) {
            continue;
        }
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: owner_uid,
            skill_id,
        }
        .into();
        invocation.mode = SkillExecutionMode::Direct;
        invocation.card_enchants = card_info
            .enchants
            .iter()
            .filter_map(|enchant| enchant.enchant_id)
            .collect();
        let current = pool.runtime_view(managers);
        if targets_enemy(catalog.logic_target(skill_id))
            .unwrap_or_else(|| catalog.is_attack(skill_id))
            && let Some(target) = target_uid.filter(|uid| pool.team_type(*uid) != Some(team_type))
            && let Some(replacement) =
                TargetResolver::retarget_stale_explicit(owner_uid, target, pool, managers)
        {
            invocation.target = SkillTarget::Explicit(replacement);
        }
        if current.entity(owner_uid).is_none()
            || attack_has_no_target(
                &invocation,
                catalog,
                &current,
                managers,
                determinism,
                context,
            )
        {
            continue;
        }
        let Some(change) = managers.card.use_converted_card(card, team_type) else {
            continue;
        };
        invocation.converted_incantation = true;
        record(&mut result.frames, parent, change);

        let frame_group = Rc::new(RefCell::new(None));
        let queue = VecDeque::from([QueuedOp {
            op: RuleOp::Skill(invocation),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: None,
            parent_path: Some(parent.to_vec()),
            frame_group: Some(frame_group.clone()),
            independent_parent_group: None,
            frame_owner: None,
            subscriber: None,
            caster_frame: None,
        }]);
        drain_nested_queue(managers, pool, catalog, determinism, queue, result, state)?;
        let path = frame_group
            .take()
            .ok_or(DrainError::MissingActiveSkillContext)?;
        target_uid = active_skill_target_uid(&result.frames, &path);
        last_cast = Some(path);
    }

    let finish = Change::Finished { owner_uid };
    if let Some(path) = last_cast {
        push_change(
            &mut result.frames,
            &path,
            BattleChange::ConvertedCards(finish),
        );
    } else {
        record(&mut result.frames, parent, finish);
    }
    Ok(())
}

fn record(frames: &mut [SemanticFrame], parent: &[usize], change: Change) {
    let path = push_child(frames, parent, FrameOwner::Command, FrameTrigger::Active);
    push_change(frames, &path, BattleChange::ConvertedCards(change));
}

#[cfg(test)]
mod tests;
