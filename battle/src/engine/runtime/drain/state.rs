use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
};

use crate::engine::{
    event::{dispatcher::OncePerTargetKey, payload::BattleEvent},
    manager::hp::PendingDeath,
    mechanic::shell::ShellClaim,
    runtime::record::{FrameOwner, FramePath},
    skill::{
        action::{DirectCriticals, SkillStart},
        rule::{
            DefinitionKey,
            output::{DeathEventGroup, RuleOp},
        },
        target::{TargetContext, TargetPool},
    },
};

use super::{
    DefenderCardCleanupOwner, DrainBudget, DrainError, QueuedOp, SubscriberDeathGroup,
    assign_subscriber_death_groups, share_receipts::ShareReceipts,
};

struct DeferredCast {
    caster: Option<FrameOwner>,
    queued: Option<QueuedOp>,
    cleanup: Option<Vec<QueuedOp>>,
}
pub(super) type ActionReactionKey = (i64, i32, Option<usize>, DefinitionKey);

#[derive(Default)]
pub(super) struct ActionReactions {
    pub(super) buff_removals: Vec<crate::engine::event::payload::BuffChangeEvent>,
    pub(super) skills: HashSet<ActionReactionKey>,
    pub(super) buff_targets: HashSet<OncePerTargetKey>,
    pub(super) hit_passives_released: bool,
}

#[derive(Default)]
pub(super) struct HitTargetReactions {
    attacked_skills: Vec<QueuedOp>,
    hp_thresholds: Vec<QueuedOp>,
}

impl HitTargetReactions {
    fn push_attacked(&mut self, ops: Vec<QueuedOp>) {
        prepend_ops(&mut self.attacked_skills, ops);
    }

    fn push_hp_thresholds(&mut self, ops: Vec<QueuedOp>) {
        prepend_ops(&mut self.hp_thresholds, ops);
    }

    fn drain_in_order(mut self, roster_order: &[i64]) -> Vec<QueuedOp> {
        if self.hp_thresholds.is_empty() {
            return self.attacked_skills;
        }
        let mut owners = Vec::new();
        for uid in roster_order.iter().copied().chain(
            self.attacked_skills
                .iter()
                .chain(self.hp_thresholds.iter())
                .filter_map(|op| op.subscriber.as_ref().map(|sub| sub.owner_uid)),
        ) {
            if !owners.contains(&uid) {
                owners.push(uid);
            }
        }
        let mut drained = Vec::with_capacity(self.attacked_skills.len() + self.hp_thresholds.len());
        for uid in owners {
            drained.extend(self.attacked_skills.extract_if(.., |op| {
                op.subscriber.as_ref().map(|sub| sub.owner_uid) == Some(uid)
            }));
            drained.extend(self.hp_thresholds.extract_if(.., |op| {
                op.subscriber.as_ref().map(|sub| sub.owner_uid) == Some(uid)
            }));
        }
        drained.extend(self.attacked_skills);
        drained.extend(self.hp_thresholds);
        drained
    }

    fn drain_all(mut self) -> Vec<QueuedOp> {
        self.attacked_skills.extend(self.hp_thresholds);
        self.attacked_skills
    }
}

/// Owns bookkeeping shared by the root drain and every nested reaction drain.
#[derive(Default)]
pub(super) struct DrainState {
    after_hit: HashMap<FramePath, Vec<QueuedOp>>,
    hit_target_reactions_by_owner: HashMap<FramePath, HitTargetReactions>,
    target_hit_reactions: HashMap<FramePath, Vec<QueuedOp>>,
    hit_passive_skills: HashMap<FramePath, Vec<QueuedOp>>,
    hit_skills: HashMap<FramePath, Vec<QueuedOp>>,
    before_after_hit_observers: HashMap<FramePath, Vec<QueuedOp>>,
    after_hit_skills: HashMap<FramePath, Vec<QueuedOp>>,
    after_hit_shell: HashMap<FramePath, Vec<QueuedOp>>,
    after_action: HashMap<FramePath, Vec<QueuedOp>>,
    // Casts held until their action completes, with the step that cast them.
    after_action_casts: HashMap<FramePath, Vec<DeferredCast>>,
    pub(super) round_start_loss_casts: Option<VecDeque<QueuedOp>>,
    // Actions that will publish ActionCompleted and have not yet done so.
    open_actions: HashSet<FramePath>,
    completed_actions: HashSet<FramePath>,
    pub(super) shield_counter: super::shield_counter::Tally,
    pub(super) assist_actions: super::assist_action::Chains,
    action_reactions: HashMap<FramePath, ActionReactions>,
    action_shared_damage: HashMap<FramePath, ShareReceipts>,
    pub(super) status_grants: crate::engine::skill::buff_act::probability_status_grant::Tally,
    action_skill_reaction_frames: HashMap<(FramePath, i64, i32), FramePath>,
    event_batch_reactions: HashMap<u64, HashSet<ActionReactionKey>>,
    next_event_batch_id: u64,
    injuries: HashMap<FramePath, Vec<i64>>,
    direct_criticals: HashMap<FramePath, DirectCriticals>,
    deaths: HashMap<FramePath, Vec<PendingDeath>>,
    completed_death_event_groups: Vec<DeathEventGroup>,
    target_modifiers: HashMap<FramePath, i32>,
    budget: DrainBudget,
    context: TargetContext,
    depth: usize,
    pub(super) defeats: super::defeat::Settlements,
    pub(super) team_exits: super::team_exits::BatchTeamExits,
    defender_card_cleanup_owner: DefenderCardCleanupOwner,
}

impl DrainState {
    pub(super) fn new(context: TargetContext) -> Self {
        Self {
            context,
            ..Self::default()
        }
    }

    pub(super) fn with_defender_card_cleanup_owner(
        mut self,
        owner: DefenderCardCleanupOwner,
    ) -> Self {
        self.defender_card_cleanup_owner = owner;
        self
    }

    pub(super) fn defender_card_cleanup_owner(&self) -> DefenderCardCleanupOwner {
        self.defender_card_cleanup_owner
    }

    pub(super) fn context(&self) -> TargetContext {
        self.context
    }

    pub(super) fn depth(&self) -> usize {
        self.depth
    }

    pub(super) fn enter_nested(&mut self) {
        self.depth += 1;
    }

    pub(super) fn leave_nested(&mut self) {
        self.depth -= 1;
    }

    pub(super) fn consume_budget(&mut self) -> Result<(), DrainError> {
        self.budget.consume(self.depth)
    }

    pub(super) fn defer_after_hit(&mut self, action_path: Option<&[usize]>, queued: Vec<QueuedOp>) {
        defer(&mut self.after_hit, action_path, queued);
    }

    pub(super) fn take_after_hit(
        &mut self,
        action_path: Option<&FramePath>,
    ) -> Option<Vec<QueuedOp>> {
        action_path.and_then(|path| self.after_hit.remove(path))
    }

    pub(super) fn defer_after_hit_skills(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        defer(&mut self.after_hit_skills, action_path, queued);
    }

    pub(super) fn defer_after_hit_shell(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        defer(&mut self.after_hit_shell, action_path, queued);
    }

    pub(super) fn defer_before_after_hit_observers(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        defer(&mut self.before_after_hit_observers, action_path, queued);
    }

    pub(super) fn defer_hit_skills(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        defer(&mut self.hit_skills, action_path, queued);
    }

    pub(super) fn defer_target_hit_reactions(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        defer(&mut self.target_hit_reactions, action_path, queued);
    }

    pub(super) fn take_target_hit_reactions(
        &mut self,
        action_path: Option<&[usize]>,
    ) -> Vec<QueuedOp> {
        action_path
            .and_then(|path| self.target_hit_reactions.remove(path))
            .unwrap_or_default()
    }

    pub(super) fn defer_hit_passive_skills(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        defer(&mut self.hit_passive_skills, action_path, queued);
    }

    pub(super) fn defer_hp_thresholds(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        if let Some(path) = action_path {
            self.hit_target_reactions_by_owner
                .entry(path.to_vec())
                .or_default()
                .push_hp_thresholds(queued);
        }
    }

    pub(super) fn defer_attacked_skills(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        if let Some(path) = action_path {
            self.hit_target_reactions_by_owner
                .entry(path.to_vec())
                .or_default()
                .push_attacked(queued);
        }
    }

    pub(super) fn take_hit_target_reactions(
        &mut self,
        action_path: Option<&FramePath>,
        roster_order: &[i64],
    ) -> Vec<QueuedOp> {
        action_path
            .and_then(|path| self.hit_target_reactions_by_owner.remove(path))
            .map(|reactions| reactions.drain_in_order(roster_order))
            .unwrap_or_default()
    }

    pub(super) fn take_hit_passive_skills(
        &mut self,
        action_path: Option<&FramePath>,
    ) -> Option<Vec<QueuedOp>> {
        action_path.and_then(|path| self.hit_passive_skills.remove(path))
    }

    pub(super) fn take_hit_skills(
        &mut self,
        action_path: Option<&FramePath>,
    ) -> Option<Vec<QueuedOp>> {
        action_path.and_then(|path| self.hit_skills.remove(path))
    }

    pub(super) fn take_after_hit_skills(
        &mut self,
        action_path: Option<&FramePath>,
    ) -> Option<Vec<QueuedOp>> {
        action_path.and_then(|path| self.after_hit_skills.remove(path))
    }

    pub(super) fn take_after_hit_shell(
        &mut self,
        action_path: Option<&FramePath>,
    ) -> Option<Vec<QueuedOp>> {
        action_path.and_then(|path| self.after_hit_shell.remove(path))
    }

    pub(super) fn take_before_after_hit_observers(
        &mut self,
        action_path: Option<&FramePath>,
    ) -> Option<Vec<QueuedOp>> {
        action_path.and_then(|path| self.before_after_hit_observers.remove(path))
    }

    pub(super) fn defer_after_action(
        &mut self,
        action_path: Option<&[usize]>,
        queued: Vec<QueuedOp>,
    ) {
        defer(&mut self.after_action, action_path, queued);
    }

    pub(super) fn bind_followup_cleanup(
        &mut self,
        action_path: &[usize],
        command: QueuedOp,
    ) -> Option<QueuedOp> {
        let Some(cleanup) = self
            .after_action_casts
            .get_mut(action_path)
            .and_then(|casts| {
                casts
                    .iter_mut()
                    .rev()
                    .find_map(|cast| cast.cleanup.as_mut())
            })
        else {
            return Some(command);
        };
        cleanup.push(command);
        None
    }

    pub(super) fn take_followup_cleanup(&mut self, action_path: &[usize]) -> Vec<QueuedOp> {
        self.after_action_casts
            .get_mut(action_path)
            .into_iter()
            .flatten()
            .filter_map(|cast| cast.cleanup.as_mut())
            .flat_map(std::mem::take)
            .collect()
    }

    pub(super) fn push_after_hit_cast(&mut self, action_path: FramePath, queued: QueuedOp) {
        self.after_action_casts
            .entry(action_path)
            .or_default()
            .push(DeferredCast {
                caster: None,
                queued: Some(queued),
                cleanup: Some(Vec::new()),
            });
    }

    pub(super) fn push_after_action_cast(
        &mut self,
        action_path: FramePath,
        caster: Option<FrameOwner>,
        queued: QueuedOp,
    ) {
        self.after_action_casts
            .entry(action_path)
            .or_default()
            .push(DeferredCast {
                caster,
                queued: Some(queued),
                cleanup: None,
            });
    }

    pub(super) fn take_shell_claim(
        &mut self,
        action_path: &[usize],
        claim: ShellClaim,
    ) -> Option<(Option<FrameOwner>, QueuedOp)> {
        for depth in (1..action_path.len()).rev() {
            let Some(casts) = self.after_action_casts.get_mut(&action_path[..depth]) else {
                continue;
            };
            if let Some(index) = casts.iter().position(|cast| {
                matches!(
                    cast.queued.as_ref().map(|queued| &queued.op),
                    Some(RuleOp::Skill(invocation)) if claim.matches(invocation)
                )
            }) {
                let cast = casts.remove(index);
                return cast.queued.map(|queued| (cast.caster, queued));
            }
        }
        None
    }

    pub(super) fn take_after_action(&mut self, action_path: &FramePath) -> Vec<QueuedOp> {
        self.after_action.remove(action_path).unwrap_or_default()
    }

    pub(super) fn take_after_action_casts(
        &mut self,
        action_path: &FramePath,
    ) -> Vec<(Option<FrameOwner>, QueuedOp)> {
        let _ = self.status_grants.take(action_path);
        self.open_actions.remove(action_path);
        self.completed_actions.insert(action_path.clone());
        self.direct_criticals.remove(action_path);
        self.action_reactions.remove(action_path);
        self.action_shared_damage.remove(action_path);
        let mut casts = self
            .after_action_casts
            .remove(action_path)
            .unwrap_or_default();
        casts.sort_by_key(|cast| matches!(
            cast.queued.as_ref().map(|queued| &queued.op),
            Some(RuleOp::Skill(invocation)) if invocation.start == SkillStart::AfterShellReceipts
        ));
        casts
            .into_iter()
            .flat_map(|cast| {
                cast.queued
                    .map(|queued| (cast.caster, queued))
                    .into_iter()
                    .chain(
                        cast.cleanup
                            .into_iter()
                            .flatten()
                            .map(|queued| (None, queued)),
                    )
            })
            .collect()
    }

    pub(super) fn action_skill_reaction_frame(
        &mut self,
        action_path: &[usize],
        source_uid: i64,
        skill_id: i32,
        current: &[usize],
    ) -> FramePath {
        self.action_skill_reaction_frames
            .entry((action_path.to_vec(), source_uid, skill_id))
            .or_insert_with(|| current.to_vec())
            .clone()
    }

    pub(super) fn retire_replaced_subscriber_casts(
        &mut self,
        owner_uid: i64,
        active_skills: impl IntoIterator<Item = i32>,
    ) {
        let active_skills = active_skills.into_iter().collect::<HashSet<_>>();
        for casts in self.after_action_casts.values_mut() {
            casts.retain_mut(|cast| {
                let stale = cast
                    .queued
                    .as_ref()
                    .and_then(|queued| queued.subscriber.as_ref())
                    .is_some_and(|subscriber| {
                        subscriber.owner_uid == owner_uid
                            && subscriber
                                .skill_id
                                .is_some_and(|skill_id| !active_skills.contains(&skill_id))
                    });
                if stale {
                    cast.queued = None;
                }
                cast.queued.is_some() || cast.cleanup.is_some()
            });
        }
    }

    pub(super) fn cancel_action(&mut self, action_path: &FramePath) -> Vec<QueuedOp> {
        self.shield_counter.close(action_path);
        self.assist_actions.cancel(action_path);
        let _ = self.status_grants.take(action_path);
        self.open_actions.remove(action_path);
        self.completed_actions.insert(action_path.clone());
        self.injuries.remove(action_path);
        self.direct_criticals.remove(action_path);
        self.deaths.remove(action_path);
        self.target_modifiers.remove(action_path);
        self.action_reactions.remove(action_path);
        self.action_shared_damage.remove(action_path);
        let mut abandoned = self.after_hit.remove(action_path).unwrap_or_default();
        if let Some(reactions) = self.hit_target_reactions_by_owner.remove(action_path) {
            abandoned.extend(reactions.drain_all());
        }
        abandoned.extend(self.take_target_hit_reactions(Some(action_path)));
        abandoned.extend(
            self.hit_passive_skills
                .remove(action_path)
                .unwrap_or_default(),
        );
        abandoned.extend(self.hit_skills.remove(action_path).unwrap_or_default());
        abandoned.extend(
            self.before_after_hit_observers
                .remove(action_path)
                .unwrap_or_default(),
        );
        abandoned.extend(
            self.after_hit_skills
                .remove(action_path)
                .unwrap_or_default(),
        );
        abandoned.extend(self.after_hit_shell.remove(action_path).unwrap_or_default());
        abandoned.extend(self.after_action.remove(action_path).unwrap_or_default());
        abandoned.extend(
            self.after_action_casts
                .remove(action_path)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|cast| cast.queued),
        );
        abandoned
    }

    pub(super) fn open_action(&mut self, action_path: FramePath) {
        if !self.completed_actions.contains(&action_path) {
            self.open_actions.insert(action_path);
        }
    }

    // Only an action that will still complete releases held casts; otherwise they run at once.
    pub(super) fn action_in_progress(&self, action_path: &[usize]) -> bool {
        self.open_actions.contains(action_path)
    }

    pub(super) fn hit_passives_released(&self, action_path: &[usize]) -> bool {
        self.action_reactions
            .get(action_path)
            .is_some_and(|reactions| reactions.hit_passives_released)
    }

    pub(super) fn innermost_open_action(&self, path: &[usize]) -> Option<FramePath> {
        (1..=path.len())
            .rev()
            .map(|depth| &path[..depth])
            .take_while(|prefix| !self.completed_actions.contains(*prefix))
            .find(|prefix| self.open_actions.contains(*prefix))
            .map(<[usize]>::to_vec)
    }

    pub(super) fn has_open_ancestor_action(&self, path: &[usize]) -> bool {
        (1..path.len()).any(|depth| self.open_actions.contains(&path[..depth]))
    }

    pub(super) fn record_direct_criticals(
        &mut self,
        action_path: &FramePath,
        criticals: DirectCriticals,
    ) {
        if (criticals.count() > 0 || criticals.count_with_origin() > 0)
            && self.open_actions.contains(action_path)
        {
            let current = self
                .direct_criticals
                .entry(action_path.clone())
                .or_default();
            current.damage |= criticals.damage;
            current.primary_damage |= criticals.primary_damage;
            current.origin_damage |= criticals.origin_damage;
            current.heal |= criticals.heal;
        }
    }

    pub(super) fn take_direct_criticals(&mut self, action_path: &[usize]) -> DirectCriticals {
        self.direct_criticals
            .remove(action_path)
            .unwrap_or_default()
    }

    pub(super) fn action_chain(&self, path: &[usize]) -> Option<FramePath> {
        let mut chain = None;
        for depth in 1..=path.len() {
            let prefix = &path[..depth];
            if self.completed_actions.contains(prefix) {
                chain = None;
            } else if chain.is_none() && self.open_actions.contains(prefix) {
                chain = Some(prefix);
            }
        }
        chain.map(<[usize]>::to_vec)
    }

    pub(super) fn reactions(&mut self, action_path: &[usize]) -> &mut ActionReactions {
        self.action_reactions
            .entry(action_path.to_vec())
            .or_default()
    }

    pub(super) fn action_reactions(
        &mut self,
        action_path: &[usize],
    ) -> &mut HashSet<ActionReactionKey> {
        &mut self.reactions(action_path).skills
    }

    pub(super) fn record_action_shared_damage(
        &mut self,
        action_path: &[usize],
        events: &[BattleEvent],
    ) {
        if events
            .iter()
            .any(|event| matches!(event, BattleEvent::DamageShared { .. }))
        {
            self.action_shared_damage
                .entry(action_path.to_vec())
                .or_default()
                .record(events);
        }
    }

    pub(super) fn bind_shared_damage(
        &self,
        action_path: Option<&[usize]>,
        events: &mut [BattleEvent],
    ) {
        if let Some(path) = action_path {
            if let Some(receipts) = self.action_shared_damage.get(path) {
                receipts.bind(events);
            }
        } else {
            let mut receipts = ShareReceipts::default();
            receipts.record(events);
            receipts.bind(events);
        }
    }

    pub(super) fn next_event_batch_id(&mut self) -> u64 {
        let id = self.next_event_batch_id;
        self.next_event_batch_id += 1;
        id
    }

    pub(super) fn event_batch_reactions(
        &mut self,
        batch_id: u64,
    ) -> &mut HashSet<ActionReactionKey> {
        self.event_batch_reactions.entry(batch_id).or_default()
    }

    pub(super) fn add_target_modifier(&mut self, action_path: FramePath, amount: i32) {
        *self.target_modifiers.entry(action_path).or_default() += amount;
    }

    pub(super) fn take_target_modifier(&mut self, action_path: &FramePath) -> Option<i32> {
        self.target_modifiers.remove(action_path)
    }

    pub(super) fn action_injury_count(
        &self,
        action_path: &FramePath,
        source_uid: i64,
        pool: &TargetPool,
    ) -> Option<i32> {
        let injuries = self.injuries.get(action_path)?;
        let source_is_attacker = pool.source_is_attacker(source_uid);
        Some(
            injuries
                .iter()
                .filter(|uid| pool.source_is_attacker(**uid) == source_is_attacker)
                .count() as i32,
        )
    }

    pub(super) fn record_injuries(&mut self, action_path: FramePath, target_uids: &[i64]) {
        self.injuries
            .entry(action_path)
            .or_default()
            .extend_from_slice(target_uids);
    }

    pub(super) fn record_deaths(
        &mut self,
        action_path: FramePath,
        deaths: impl IntoIterator<Item = PendingDeath>,
    ) {
        self.deaths.entry(action_path).or_default().extend(deaths);
    }

    pub(super) fn take_deaths(&mut self, action_path: &FramePath) -> Option<Vec<PendingDeath>> {
        self.deaths.remove(action_path)
    }

    pub(super) fn complete_death_event_group(&mut self, group: DeathEventGroup) {
        self.completed_death_event_groups.push(group);
    }

    pub(super) fn take_completed_death_event_groups(
        &mut self,
        pending: &[PendingDeath],
    ) -> Vec<DeathEventGroup> {
        let mut completed = Vec::new();
        self.completed_death_event_groups.retain(|group| {
            if pending.contains(&group.death()) {
                completed.push(*group);
                false
            } else {
                true
            }
        });
        completed
    }

    pub(super) fn record_subscriber_deaths(
        &mut self,
        group: &Rc<RefCell<SubscriberDeathGroup>>,
        parent_path: &FramePath,
        deaths: impl IntoIterator<Item = PendingDeath>,
    ) {
        let mut group = group.borrow_mut();
        for death in deaths {
            let current = (death, parent_path.clone());
            if let Some(existing) = group.deaths.iter_mut().find(|(recorded, _)| {
                recorded.transition().target_uid == death.transition().target_uid
            }) {
                *existing = current;
            } else {
                group.deaths.push(current);
            }
        }
    }

    pub(super) fn take_subscriber_deaths(
        &mut self,
        group: &Rc<RefCell<SubscriberDeathGroup>>,
    ) -> Vec<(PendingDeath, FramePath)> {
        std::mem::take(&mut group.borrow_mut().deaths)
    }
}

fn prepend_ops(existing: &mut Vec<QueuedOp>, mut queued: Vec<QueuedOp>) {
    queued.append(existing);
    assign_subscriber_death_groups(&mut [&mut queued]);
    *existing = queued;
}

fn defer(
    deferred: &mut HashMap<FramePath, Vec<QueuedOp>>,
    action_path: Option<&[usize]>,
    queued: Vec<QueuedOp>,
) {
    let Some(action_path) = action_path else {
        return;
    };
    prepend_ops(deferred.entry(action_path.to_vec()).or_default(), queued);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        runtime::drain::{SkillOpTrigger, SubscriberContext},
        skill::action::{SkillInvocation, SkillRequest},
    };

    fn queued_op(owner_uid: i64, skill_id: i32) -> QueuedOp {
        let invocation: SkillInvocation = SkillRequest {
            source_uid: owner_uid,
            skill_id,
        }
        .into();
        QueuedOp {
            op: RuleOp::Skill(invocation),
            trigger: SkillOpTrigger::Active,
            skill_execution: None,
            frame_path: None,
            parent_path: None,
            frame_group: None,
            independent_parent_group: None,
            frame_owner: None,
            subscriber: Some(SubscriberContext::new(owner_uid)),
            caster_frame: None,
        }
    }

    #[test]
    fn mixed_attacked_skills_and_hp_thresholds_drain_in_roster_order() {
        let mut reactions = HitTargetReactions::default();
        // Simulate reversed hit order [30, 10] with both attacked_skills and hp_thresholds queued.
        reactions.push_attacked(vec![queued_op(30, 101)]);
        reactions.push_hp_thresholds(vec![queued_op(30, 201)]);
        reactions.push_attacked(vec![queued_op(10, 102)]);
        reactions.push_hp_thresholds(vec![queued_op(10, 202)]);

        let drained = reactions.drain_in_order(&[10, 20, 30]);
        let skills = drained
            .into_iter()
            .filter_map(|queued| match queued.op {
                RuleOp::Skill(invocation) => {
                    Some((invocation.plan.source_uid, invocation.plan.skill_id))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(skills, vec![(10, 102), (10, 202), (30, 101), (30, 201)]);
    }
}
