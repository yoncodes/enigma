use super::*;
use crate::engine::fight::rules::Side;
use crate::engine::fight::versions::FightVersion;
use crate::engine::{
    entity::attr::AttrId,
    skill::{
        action::SkillPhase, buff_act::registry::BuffActKind,
        condition::extra::skill_kind_from_is_extra,
    },
};

const EXTRA_ATTACK_CAST_SLOT: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub(crate) enum BuffTakeActionTrigger {
    Attacked = 2,
    OwnerCastSkill = 9,
    OwnerAttackedBySkill = 10,
    OwnerCrit = 14,
}

impl BuffTakeActionTrigger {
    fn parse(value: &str) -> Option<Self> {
        match value.parse().ok()? {
            9 => Some(Self::OwnerCastSkill),
            10 => Some(Self::OwnerAttackedBySkill),
            _ => None,
        }
    }

    pub(crate) fn key(self) -> crate::engine::skill::rule::DefinitionKey {
        match self {
            Self::Attacked => {
                crate::engine::skill::rule::DefinitionKey::new(self as i32, "Attacked")
            }
            Self::OwnerCastSkill => {
                crate::engine::skill::rule::DefinitionKey::new(self as i32, "OwnerCastSkillSlot")
            }
            Self::OwnerAttackedBySkill => crate::engine::skill::rule::DefinitionKey::new(
                self as i32,
                "OwnerAttackedBySkillSlot",
            ),
            Self::OwnerCrit => {
                crate::engine::skill::rule::DefinitionKey::new(self as i32, "OwnerCrit")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuffTakeAction {
    pub(crate) trigger: BuffTakeActionTrigger,
    pub(crate) skill_slots: Vec<i32>,
}

impl BuffTakeAction {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim();
        if trimmed == "2" {
            return Some(Self {
                trigger: BuffTakeActionTrigger::Attacked,
                skill_slots: Vec::new(),
            });
        }
        if trimmed == "14" {
            return Some(Self {
                trigger: BuffTakeActionTrigger::OwnerCrit,
                skill_slots: Vec::new(),
            });
        }
        let (trigger, slots) = value.split_once('#')?;
        let trigger = BuffTakeActionTrigger::parse(trigger)?;
        let skill_slots = slots
            .split([',', '，'])
            .filter_map(|slot| slot.trim().parse().ok())
            .collect::<Vec<_>>();
        (!skill_slots.is_empty()).then_some(Self {
            trigger,
            skill_slots,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BuffActionSettlement {
    pub(crate) owner_uid: i64,
    pub(crate) source_uid: i64,
    pub(crate) buff_uid: i64,
    pub(crate) buff_id: i32,
    pub(crate) trigger: BuffTakeActionTrigger,
    pub(crate) command: BuffCommand,
    pub(crate) in_action: bool,
    pub(crate) after_hit_reactions: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BuffDurationPlan {
    target_uid: i64,
    buff_uid: i64,
    take_stage: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BuffDurationTarget {
    pub(crate) owner_uid: i64,
    pub(crate) buff_uid: i64,
    pub(crate) remaining: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BuffLifecyclePlan {
    pub(crate) target_uid: i64,
    pub(crate) buff_uid: i64,
}

impl BuffManager {
    fn halo_child_emitted_by(&self, child: &ActiveBuff, emitter_uid: i64) -> bool {
        child.fanout_emitter_uid.map_or_else(
            || {
                self.buffs.iter().any(|carrier| {
                    carrier.owner_uid == emitter_uid
                        && carrier.buff.from_uid == child.buff.from_uid
                        && carrier.buff.buff_id.into_iter().any(|buff_id| {
                            halo::carriers(self.catalog(), buff_id)
                                .into_iter()
                                .any(|halo| {
                                    let in_scope = match halo.scope {
                                        halo::HaloScope::AlliedTeam => {
                                            child.team_type == carrier.team_type
                                        }
                                        halo::HaloScope::OtherAllies => {
                                            child.team_type == carrier.team_type
                                                && child.owner_uid != emitter_uid
                                        }
                                        halo::HaloScope::OpposingTeam => {
                                            child.team_type != carrier.team_type
                                        }
                                    };
                                    in_scope
                                        && Some(halo.linked_buff_id.unwrap_or(buff_id))
                                            == child.buff.buff_id
                                        && (halo.linked_buff_id.is_some()
                                            || carrier.owner_uid
                                                == child.buff.from_uid.unwrap_or(child.owner_uid))
                                })
                        })
                })
            },
            |emitter| emitter == emitter_uid,
        )
    }

    pub(crate) fn settles_on_owner_cast(&self, owner_uid: i64, buff_uid: i64) -> bool {
        self.buffs
            .iter()
            .find(|active| active.owner_uid == owner_uid && active.buff.uid == Some(buff_uid))
            .and_then(|active| active.definition.as_ref())
            .filter(|definition| !definition.preserves_action_lifetime())
            .and_then(BuffDefinition::take_action)
            .is_some_and(|action| action.trigger == BuffTakeActionTrigger::OwnerCastSkill)
    }

    pub(crate) fn plan_action_settlements(
        &self,
        action: &crate::engine::skill::action::SkillActionEvent,
        owner_cast_slot: i32,
    ) -> Vec<BuffActionSettlement> {
        if action.phase != SkillPhase::HitPassives {
            return Vec::new();
        }

        let extra_attack = owner_cast_slot == -1
            && action.is_attack
            && skill_kind_from_is_extra(action.extra_skill_kind)
                .is_some_and(|kind| kind.is_extra_action());

        let mut settled_copies = Vec::new();
        let mut settlements = self
            .buffs
            .iter()
            .filter_map(|active| {
                let definition = active.definition.as_ref()?;
                if definition.preserves_action_lifetime() {
                    return None;
                }
                let take_action = definition.take_action()?;
                let attacked = action.is_attack
                    && (action.target_uid == active.owner_uid
                        || action.target_uids.contains(&active.owner_uid));
                let copy = take_action.trigger == BuffTakeActionTrigger::Attacked
                    && definition.stacks_as_copies();
                let matches = match take_action.trigger {
                    BuffTakeActionTrigger::Attacked => {
                        let key = (active.owner_uid, active.buff.buff_id);
                        attacked
                            && if copy {
                                !settled_copies.contains(&key) && {
                                    settled_copies.push(key);
                                    true
                                }
                            } else {
                                definition.features().is_empty() && !definition.uses_stack_layer()
                            }
                    }
                    BuffTakeActionTrigger::OwnerCastSkill => {
                        active.owner_uid == action.source_uid
                            && (take_action.skill_slots.contains(&owner_cast_slot)
                                || (extra_attack
                                    && take_action.skill_slots == [1, 2, EXTRA_ATTACK_CAST_SLOT]
                                    && definition.features().iter().any(|feature| {
                                        feature.arguments_supported
                                            && feature.kind
                                                == Some(BuffActKind::AttrOnlyCalDamageAttack)
                                            && feature.values.get(1)
                                                == Some(&(AttrId::IncantationMight as i32))
                                    })))
                    }
                    BuffTakeActionTrigger::OwnerAttackedBySkill => {
                        take_action.skill_slots.contains(&action.skill_slot) && attacked
                    }
                    BuffTakeActionTrigger::OwnerCrit => {
                        active.owner_uid == action.source_uid && action.crit_count > 0
                    }
                };
                if !matches {
                    return None;
                }
                let buff_uid = active.buff.uid?;
                let origin = crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                    key: take_action.trigger.key(),
                };
                let command = if definition.has_effect_count()
                    && active.buff.count.unwrap_or_default() > 0
                    && !copy
                    && matches!(
                        take_action.trigger,
                        BuffTakeActionTrigger::OwnerCastSkill
                            | BuffTakeActionTrigger::Attacked
                            | BuffTakeActionTrigger::OwnerCrit
                    ) {
                    BuffCommand::ConsumeCount(BuffConsume {
                        origin,
                        target_uid: active.owner_uid,
                        selector: BuffSelector::Uid(buff_uid),
                        amount: 1,
                        depleted: DepletedBuff::Remove,
                    })
                } else {
                    let remove = BuffRemove {
                        origin,
                        target_uid: active.owner_uid,
                        selector: BuffRemoveSelector::Uid(buff_uid),
                    };
                    if copy {
                        BuffCommand::LoseStack(remove)
                    } else {
                        BuffCommand::ExpireAction(remove)
                    }
                };
                Some(BuffActionSettlement {
                    owner_uid: active.owner_uid,
                    source_uid: active.buff.from_uid.unwrap_or(active.owner_uid),
                    buff_uid,
                    buff_id: active.buff.buff_id?,
                    trigger: take_action.trigger,
                    command,
                    in_action: copy,
                    after_hit_reactions: take_action.trigger
                        == BuffTakeActionTrigger::OwnerCastSkill
                        && definition.features().iter().any(|feature| {
                            feature.arguments_supported
                                && feature.kind == Some(BuffActKind::AttrOnlyCalDamageAttack)
                        }),
                })
            })
            .collect::<Vec<_>>();
        let attacked_slots = settlements
            .iter()
            .enumerate()
            .filter(|(_, settlement)| settlement.trigger == BuffTakeActionTrigger::Attacked)
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        let target_rank = |owner_uid: i64| {
            std::iter::once(action.target_uid)
                .chain(action.target_uids.iter().copied())
                .position(|uid| uid == owner_uid)
                .unwrap_or(usize::MAX)
        };
        let mut attacked = attacked_slots
            .iter()
            .map(|index| settlements[*index].clone())
            .collect::<Vec<_>>();
        attacked.sort_by_key(|settlement| target_rank(settlement.owner_uid));
        for (index, settlement) in attacked_slots.into_iter().zip(attacked) {
            settlements[index] = settlement;
        }
        settlements
    }

    pub(crate) fn defeated_entity_halo_cleanup(
        &self,
        defeated_uid: i64,
        hp: &HpManager,
    ) -> Vec<BuffCommand> {
        if self.team_type(defeated_uid).is_none() {
            return Vec::new();
        }
        self.buffs
            .iter()
            .filter(|active| {
                active.owner_uid != defeated_uid
                    && hp.current(active.owner_uid) > 0
                    && self.halo_child_emitted_by(active, defeated_uid)
                    && (!active.effective
                        || !self.entities.iter().any(|entity| {
                            entity.active
                                && entity.uid != defeated_uid
                                && hp.current(entity.uid) > 0
                                && self.halo_child_emitted_by(active, entity.uid)
                        }))
            })
            .filter_map(|active| Some((active.owner_uid, active.buff.uid?)))
            .map(|(target_uid, buff_uid)| {
                BuffCommand::Remove(BuffRemove {
                    origin: CommandOrigin {
                        domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                        key: crate::engine::skill::rule::DefinitionKey::new(
                            0,
                            "DefeatedEntityHaloCleanup",
                        ),
                    },
                    target_uid,
                    selector: BuffRemoveSelector::Uid(buff_uid),
                })
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn seed(&mut self, fight: &Fight) {
        self.seed_snapshot(
            fight,
            FightVersion::declared(fight.version).unwrap_or_default(),
        );
    }

    pub(crate) fn seed_snapshot(&mut self, fight: &Fight, fight_version: FightVersion) {
        self.buffs.clear();
        self.entities.clear();
        self.team_types.clear();
        self.added_by_owner.clear();
        self.added_by_owner_type.clear();
        self.added_by_team.clear();
        self.added_history.clear();
        self.triggered_buff_additions.clear();
        self.act_states.clear();
        self.act_values.clear();
        self.grant_values.clear();
        self.attr_snapshots.clear();
        (self.mode_career, self.mode_attributes) = rouge2_mode(fight);
        self.transition_progress.clear();
        self.fight_version = fight_version;
        self.attacker = BuffUidAllocator::new(uid::attacker_start(fight_version));
        self.defender = BuffUidAllocator::new(DEFENDER_BUFF_UID_START);

        if let Some(team) = &fight.attacker {
            self.seed_team(team, 1);
        }
        if let Some(team) = &fight.defender {
            self.seed_team(team, 2);
        }
        self.reconcile_transition_progress();
        self.seed_grant_values();
        self.seed_rouge2_hp_deltas();
    }

    pub(crate) fn mode_attribute(&self, id: i32) -> i32 {
        self.mode_attributes.get(&id).copied().unwrap_or_default()
    }

    pub(crate) fn mode_career(&self) -> i32 {
        self.mode_career
    }

    pub(crate) fn recommended_mode_total(&self) -> i32 {
        self.catalog()
            .rouge2_recommended_attributes(self.mode_career)
            .map(|id| self.mode_attribute(id))
            .fold(0, i32::saturating_add)
    }

    fn seed_rouge2_hp_deltas(&mut self) {
        let values = self
            .buffs
            .iter()
            .filter_map(|active| {
                let buff_uid = active.buff.uid?;
                let feature = active.definition.as_ref()?.features().iter().find(|feature| {
                    feature.arguments_supported
                        && feature.kind
                            == Some(
                                crate::engine::skill::buff_act::registry::BuffActKind::Rouge2AttrToRole,
                            )
                        && feature.values.get(2).copied()
                            == Some(crate::engine::entity::attr::AttrId::Hp.id())
                })?;
                let delta =
                    crate::engine::skill::buff_act::rouge2_attr_to_role::attribute_delta(
                        &feature.values,
                        crate::engine::entity::attr::AttrId::Hp,
                        self,
                    );
                (delta > 0).then_some((buff_uid, delta))
            })
            .collect::<Vec<_>>();
        for (buff_uid, delta) in values {
            self.act_values.insert(
                (
                    buff_uid,
                    crate::engine::skill::buff_act::rouge2_attr_to_role::ACT_ID,
                ),
                delta,
            );
        }
    }

    pub(crate) fn sync_entity(&self, entity: &mut FightEntityInfo) {
        let Some(uid) = entity.uid else { return };
        entity.buffs.clear();
        entity.no_effect_buffs.clear();
        for active in self.buffs.iter().filter(|active| active.owner_uid == uid) {
            if active.effective {
                entity.buffs.push(active.buff.clone());
            } else {
                entity.no_effect_buffs.push(active.buff.clone());
            }
        }
    }

    pub(crate) fn plan_round_start_duration_sync(
        &self,
        owner_uids: &[i64],
    ) -> Vec<BuffLifecyclePlan> {
        self.buffs
            .iter()
            .filter_map(|active| {
                if !Side::Attacker.is(active.team_type) || !owner_uids.contains(&active.owner_uid) {
                    return None;
                }

                let definition = active.definition.as_ref()?;
                if definition.duration <= 0 {
                    return None;
                }

                let should_sync = active.buff.layer.unwrap_or_default() > 1
                    || active.buff.count.unwrap_or_default() > 1
                    || definition.syncs_single_stack_duration();
                if !should_sync {
                    return None;
                }
                Some(BuffLifecyclePlan {
                    target_uid: active.owner_uid,
                    buff_uid: active.buff.uid?,
                })
            })
            .collect()
    }

    pub(crate) fn commit_round_start_duration_sync(
        &mut self,
        plan: BuffLifecyclePlan,
    ) -> Option<BuffUpdateResult> {
        let index = self.buffs.iter().position(|active| {
            active.owner_uid == plan.target_uid && active.buff.uid == Some(plan.buff_uid)
        })?;
        let before = self.buffs[index].buff.clone();
        let next_duration = before.duration.unwrap_or_default().saturating_sub(1);
        self.buffs[index].buff.duration = Some(next_duration);
        Some(BuffUpdateResult {
            source_uid: before.from_uid.unwrap_or_default(),
            target_uid: plan.target_uid,
            before,
            after: self.buffs[index].buff.clone(),
            added_totals: None,
        })
    }

    #[cfg(test)]
    pub(crate) fn advance_durations(&mut self, take_stage: i32) -> Vec<BuffReplaceResult> {
        self.advance_durations_for(take_stage, &[])
    }

    #[cfg(test)]
    pub(crate) fn advance_durations_for(
        &mut self,
        take_stage: i32,
        owner_uids: &[i64],
    ) -> Vec<BuffReplaceResult> {
        let plans = self.plan_duration_advances(take_stage, owner_uids);
        plans
            .into_iter()
            .filter_map(|plan| self.commit_duration_advance(plan))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn advance_durations_for_snapshot(
        &mut self,
        take_stage: i32,
        owner_uids: &[i64],
        buff_uids: &[i64],
    ) -> Vec<BuffReplaceResult> {
        let plans =
            self.plan_duration_advances_matching(take_stage, owner_uids, Some(buff_uids), None);
        plans
            .into_iter()
            .filter_map(|plan| self.commit_duration_advance(plan))
            .collect()
    }

    pub(crate) fn plan_duration_advances(
        &self,
        take_stage: i32,
        owner_uids: &[i64],
    ) -> Vec<BuffDurationPlan> {
        self.plan_duration_advances_matching(take_stage, owner_uids, None, None)
    }

    pub(crate) fn duration_buff_uids(&self, take_stage: i32, owner_uids: &[i64]) -> Vec<i64> {
        self.plan_duration_advances(take_stage, owner_uids)
            .into_iter()
            .map(|plan| plan.buff_uid)
            .collect()
    }

    pub(crate) fn duration_targets(
        &self,
        take_stage: i32,
        owner_uids: &[i64],
    ) -> Vec<BuffDurationTarget> {
        self.plan_duration_advances(take_stage, owner_uids)
            .into_iter()
            .filter_map(|plan| {
                let remaining = self
                    .buffs
                    .iter()
                    .find(|active| {
                        active.owner_uid == plan.target_uid
                            && active.buff.uid == Some(plan.buff_uid)
                    })?
                    .buff
                    .duration?;
                Some(BuffDurationTarget {
                    owner_uid: plan.target_uid,
                    buff_uid: plan.buff_uid,
                    remaining,
                })
            })
            .collect()
    }

    pub(crate) fn settling_expiries(&self, take_stage: i32) -> HashSet<(i64, i64)> {
        use crate::engine::skill::buff_act::registry;
        self.buffs
            .iter()
            .filter_map(|active| {
                let definition = active.definition.as_ref()?;
                if !active.effective
                    || active.buff.duration != Some(1)
                    || definition.take_stage != take_stage
                {
                    return None;
                }
                definition
                    .features()
                    .iter()
                    .any(|feature| {
                        feature.arguments_supported
                            && registry::expiry_publication(
                                &feature.values,
                                &feature.act_type,
                                take_stage,
                            )
                            .is_some()
                    })
                    .then_some((active.owner_uid, active.buff.uid?))
            })
            .collect()
    }

    fn poison_duration_locked(&self, active: &ActiveBuff, take_stage: i32) -> bool {
        const POISON_GROUP: i32 = 7;

        take_stage == crate::engine::skill::buff_act::effect_time::ROUND_END_ENTITY_SETTLEMENT
            && active
                .definition
                .as_ref()
                .is_some_and(|definition| definition.group == POISON_GROUP)
            && self.has_buff_act_kind(active.owner_uid, BuffActKind::LockPoison)
    }

    pub(super) fn plan_duration_advances_matching(
        &self,
        take_stage: i32,
        owner_uids: &[i64],
        buff_uids: Option<&[i64]>,
        non_attack_phase: Option<SkillPhase>,
    ) -> Vec<BuffDurationPlan> {
        let mut indices = if owner_uids.is_empty() {
            (0..self.buffs.len()).collect::<Vec<_>>()
        } else {
            owner_uids
                .iter()
                .flat_map(|owner_uid| {
                    self.buffs
                        .iter()
                        .enumerate()
                        .filter(move |(_, active)| active.owner_uid == *owner_uid)
                        .map(|(index, _)| index)
                })
                .collect()
        };
        if !owner_uids.is_empty() {
            indices.sort_by_key(|index| {
                let active = &self.buffs[*index];
                (
                    owner_uids
                        .iter()
                        .position(|uid| *uid == active.owner_uid)
                        .unwrap_or(usize::MAX),
                    active.buff.uid.unwrap_or_default(),
                )
            });
        }
        indices
            .into_iter()
            .filter_map(|index| {
                let active = &self.buffs[index];
                let buff_uid = active.buff.uid?;
                let duration = active.buff.duration.unwrap_or_default();
                (duration > 0
                    && !self.follows_layer_halo_master(active)
                    && !self.poison_duration_locked(active, take_stage)
                    && active.definition.as_ref().is_some_and(|definition| {
                        definition.take_stage == take_stage
                            && non_attack_phase.is_none_or(|phase| {
                                definition
                                    .non_attack_duration()
                                    .unwrap_or(SkillPhase::HitPassives)
                                    == phase
                            })
                    })
                    && buff_uids.is_none_or(|buff_uids| buff_uids.contains(&buff_uid)))
                .then_some(BuffDurationPlan {
                    target_uid: active.owner_uid,
                    buff_uid,
                    take_stage,
                })
            })
            .collect()
    }

    pub(crate) fn commit_duration_advance(
        &mut self,
        plan: BuffDurationPlan,
    ) -> Option<BuffReplaceResult> {
        let index = self.buffs.iter().position(|active| {
            active.owner_uid == plan.target_uid && active.buff.uid == Some(plan.buff_uid)
        })?;
        let active = &self.buffs[index];
        let duration = active.buff.duration.unwrap_or_default();
        if duration <= 0
            || self.poison_duration_locked(active, plan.take_stage)
            || active
                .definition
                .as_ref()
                .is_none_or(|definition| definition.take_stage != plan.take_stage)
        {
            return None;
        }
        let before = active.buff.clone();
        self.buffs[index].buff.duration = Some(duration - 1);
        let after = self.buffs[index].buff.clone();
        for copy in self
            .buffs
            .iter_mut()
            .filter(|copy| super::layer_halo_carrier_uid(copy) == Some(plan.buff_uid))
        {
            copy.buff.duration = Some(duration - 1);
        }
        if duration == 1 {
            let mut removed = self.delete(plan.target_uid, plan.buff_uid);
            use crate::engine::event::payload::BuffExpiry;
            for removed in &mut removed {
                if removed.target_uid == plan.target_uid && removed.buff.uid == Some(plan.buff_uid)
                {
                    removed.buff.count = before.count;
                    removed.expiry = BuffExpiry::Duration(plan.take_stage);
                } else {
                    removed.expiry = BuffExpiry::Forced;
                }
            }
            while let Some((owner_uid, copy_uid)) = self.buffs.iter().find_map(|copy| {
                (super::layer_halo_carrier_uid(copy) == Some(plan.buff_uid))
                    .then_some((copy.owner_uid, copy.buff.uid?))
            }) {
                let copies = self.delete(owner_uid, copy_uid);
                if copies.is_empty() {
                    break;
                }
                removed.extend(copies.into_iter().map(|mut copy| {
                    copy.expiry = BuffExpiry::Duration(plan.take_stage);
                    copy
                }));
            }
            Some(BuffReplaceResult {
                removed,
                ..Default::default()
            })
        } else {
            Some(BuffReplaceResult {
                refreshed: vec![BuffUpdateResult {
                    source_uid: before.from_uid.unwrap_or_default(),
                    target_uid: plan.target_uid,
                    before,
                    after,
                    added_totals: None,
                }],
                ..Default::default()
            })
        }
    }

    fn seed_team(&mut self, team: &FightTeam, fallback_team_type: i32) {
        for entity in &team.entitys {
            self.seed_entity(entity, fallback_team_type, true);
        }
        for entity in &team.sp_entitys {
            if crate::engine::manager::entity::is_combatant_sp_supporter(entity) {
                self.seed_entity(entity, fallback_team_type, true);
            }
        }
        for entity in &team.sub_entitys {
            self.seed_entity(entity, fallback_team_type, false);
        }
        if let Some(entity) = &team.assist_boss {
            let team_type = entity.team_type.unwrap_or(fallback_team_type);
            if let Some(uid) = entity.uid {
                self.team_types.insert(uid, team_type);
            }
            self.seed_buffs(entity, team_type);
        }
    }

    fn seed_entity(&mut self, entity: &FightEntityInfo, fallback_team_type: i32, active: bool) {
        let Some(uid) = entity.uid else { return };
        let team_type = entity.team_type.unwrap_or(fallback_team_type);
        self.team_types.insert(uid, team_type);
        self.entities.push(TrackedEntity {
            uid,
            model_id: entity.model_id.unwrap_or_default(),
            team_type,
            career: entity.career.unwrap_or_default(),
            active,
        });
        self.seed_buffs(entity, team_type);
    }

    fn seed_buffs(&mut self, entity: &FightEntityInfo, team_type: i32) {
        let Some(uid) = entity.uid else { return };
        for buff in entity.buffs.iter().cloned() {
            if let Some(uid) = buff.uid {
                self.allocator_for(team_type).observe(uid);
            }
            let definition = BuffDefinition::configured(
                self.catalog().game_data(),
                buff.buff_id.unwrap_or_default(),
            );
            let type_id = definition
                .as_ref()
                .map(BuffDefinition::effective_type_id)
                .unwrap_or_else(|| fallback_type_id(&buff));
            self.buffs.push(ActiveBuff {
                owner_uid: uid,
                team_type,
                type_id,
                moxie_field: moxie_field::MoxieField::from_buff(&buff, definition.as_ref()),
                definition,
                fanout_emitter_uid: None,
                fanout_carrier_uid: None,
                array_owner: None,
                effective: true,
                buff,
            });
        }
    }

    pub(crate) fn register_entity(&mut self, entity: &FightEntityInfo, fallback_team_type: i32) {
        let Some(uid) = entity.uid else { return };
        self.entities.retain(|tracked| tracked.uid != uid);
        self.team_types.remove(&uid);
        let (mut previous, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.buffs)
            .into_iter()
            .partition(|active| active.owner_uid == uid);
        self.buffs = kept;
        self.seed_entity(entity, fallback_team_type, true);
        // An unchanged record keeps the manager-only state the wire cannot
        // carry, such as its halo emitter and effective flag.
        for active in self
            .buffs
            .iter_mut()
            .filter(|active| active.owner_uid == uid)
        {
            if let Some(index) = previous
                .iter()
                .position(|tracked| tracked.buff == active.buff)
            {
                *active = previous.remove(index);
            }
        }
        // Inactive copies exist only in the manager; keep those still listed.
        let (kept, dropped): (Vec<_>, Vec<_>) = previous.into_iter().partition(|tracked| {
            !tracked.effective && entity.no_effect_buffs.contains(&tracked.buff)
        });
        self.buffs.extend(kept);
        for buff_uid in dropped.into_iter().filter_map(|dropped| dropped.buff.uid) {
            if !self
                .buffs
                .iter()
                .any(|active| active.buff.uid == Some(buff_uid))
            {
                self.remove_act_states(buff_uid);
            }
        }
        self.reconcile_transition_progress();
    }

    pub(crate) fn sync_roster(&mut self, fight: &Fight) {
        for tracked in &mut self.entities {
            tracked.active = fight
                .attacker
                .iter()
                .chain(fight.defender.iter())
                .flat_map(|team| &team.entitys)
                .any(|entity| entity.uid == Some(tracked.uid));
        }
    }

    pub(crate) fn sync_promotion(&mut self, promotion: &crate::engine::fight::reserve::Promotion) {
        let queued_uid = promotion
            .queued_reserve
            .as_ref()
            .and_then(|reserve| reserve.entity.uid);
        for tracked in &mut self.entities {
            if tracked.uid == promotion.entering_uid {
                tracked.active = true;
            } else if tracked.uid == promotion.defeated_uid || Some(tracked.uid) == queued_uid {
                tracked.active = false;
            }
        }
    }

    pub(crate) fn sync_entity_order(&mut self, ordered_uids: &[i64]) {
        self.entities.sort_by_key(|tracked| {
            ordered_uids
                .iter()
                .position(|uid| *uid == tracked.uid)
                .unwrap_or(usize::MAX)
        });
    }
}

#[cfg(test)]
#[path = "lifecycle/tests.rs"]
mod tests;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rouge2Data {
    #[serde(default)]
    career: i32,
    #[serde(deserialize_with = "deserialize_rouge2_attributes")]
    attr_final_val: HashMap<i32, i32>,
    #[serde(default)]
    event_type: i32,
}

pub(crate) fn rouge2_mode(fight: &Fight) -> (i32, HashMap<i32, i32>) {
    rouge2_data(fight).map_or((0, HashMap::new()), |data| {
        (data.career, data.attr_final_val)
    })
}

pub(crate) fn rouge2_event_type(fight: &Fight) -> i32 {
    rouge2_data(fight).map_or(0, |data| data.event_type)
}

fn rouge2_data(fight: &Fight) -> Option<Rouge2Data> {
    let mut entries = fight
        .custom_data
        .iter()
        .filter(|data| data.r#type == Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32));
    let (Some(entry), None) = (entries.next(), entries.next()) else {
        return None;
    };
    entry
        .data
        .as_deref()
        .and_then(|data| serde_json::from_str::<Rouge2Data>(data).ok())
}

fn deserialize_rouge2_attributes<'de, D>(deserializer: D) -> Result<HashMap<i32, i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct AttributesVisitor;

    impl<'de> serde::de::Visitor<'de> for AttributesVisitor {
        type Value = HashMap<i32, i32>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a map of positive attribute ids to nonnegative values")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut attributes = HashMap::new();
            while let Some((raw_id, value)) = map.next_entry::<String, i32>()? {
                let id = raw_id.parse::<i32>().map_err(serde::de::Error::custom)?;
                if id <= 0 || value < 0 {
                    return Err(serde::de::Error::custom("invalid roguelike attribute"));
                }
                if attributes.insert(id, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate roguelike attribute id"));
                }
            }
            Ok(attributes)
        }
    }

    deserializer.deserialize_map(AttributesVisitor)
}
