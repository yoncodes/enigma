use crate::engine::{
    damage::{AttackPlan, DamageRateTerm, handler as damage},
    entity::attr::AttrId,
    event::payload::BuffFeatureTriggeredEvent,
    manager::{
        BattleManagers,
        buff::ActiveBuffFeature,
        eureka::{EurekaApplyResult, PowerType},
        hp::{HpCommand, LinkedHit},
    },
    runtime::determinism::{ConduitAimChoice, RoundDeterminism},
    skill::{
        action::{BuffAddition, SkillInvocation, SkillModifiers, SkillTarget},
        behavior::rate,
        buff_act::foundation_counter::riposte_damage::RiposteDamage,
        effect::SkillEffectCatalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain, output::RuleOp},
        target::{
            TargetContext, TargetPool, TargetResolver, request::SOURCE_TARGET_CODE,
            resolve::preserves_selected_frame_target,
        },
    },
};
use std::sync::Arc;

pub(in crate::engine::runtime) struct SkillExecution {
    pub(super) modifiers: SkillModifiers,
    pub(super) context: TargetContext,
    pub(super) judged_rank: Option<i32>,
    pub(super) primary_target_uid: Option<i64>,
    pub(super) configured_targets: Option<Vec<i64>>,
    pub(in crate::engine::runtime) conduit_aim: Option<ConduitAimChoice>,
    pub(super) additional_damage_targets: Option<Vec<i64>>,
    pub(super) planned_crits: Option<Vec<(i64, bool)>>,
    pub(super) action_start_managers: Option<Arc<BattleManagers>>,
    pub(super) opening_target_buffs: Option<rate::OpeningTargetBuffs>,
    pub(super) assassination_marks_at_action_start:
        Option<Vec<crate::engine::skill::buff_act::assassination::TargetMark>>,
    pub(super) assassination_rate_marks_at_action_start: Option<Vec<(i64, i32)>>,
    pub(in crate::engine::runtime) teammate_injury_count: i32,
    pub(super) affected_targets: Vec<i64>,
    pub(super) attacked_targets: Vec<i64>,
    triggered_buff_features: Vec<BuffFeatureTriggeredEvent>,
    pub(super) buff_additions: Vec<BuffAddition>,
    pub(super) team_injury_count_round: i32,
    team_injury_count_consumed: Option<DefinitionKey>,
    pub(super) resolved_hit_additional_damage: Vec<LinkedDamagePlan>,
    pub(super) activated_additional_damage: Vec<LinkedDamagePlan>,
    pub(super) temporary_damage_buffs: Vec<(CommandOrigin, i32)>,
    pub(super) pending_additional_damage: Vec<AdditionalDamageBatch>,
    pending_after_damage_ops: Vec<RuleOp>,
    pending_after_damage_frame_owner: Option<crate::engine::runtime::record::FrameOwner>,
    payment: Option<crate::engine::skill::action::ActionPayment>,
    pub(super) moxie_spent: i32,
    pub(in crate::engine::runtime) payment_critical_damage: i32,
    // The next slot to run when a phase continues after an earlier slot's changes commit.
    pub(super) resume_slot: usize,
    // The next target in a slot whose prior target must settle first.
    pub(super) resume_target: usize,
    // The resolved targets for a suspended EachSettled slot so prior-target deaths do not shift indices.
    pub(super) resume_targets: Option<Vec<i64>>,
    // SkillEffectStarted subscribers settle before the skill's immediate slots.
    pub(super) effect_started: bool,
    // Action healing modifiers are collected once, after start subscribers settle.
    pub(super) healing_modifiers_collected: bool,
    // Extra-action opening effects settle once after SkillEffectStarted subscribers.
    pub(super) opening_effects_emitted: bool,
    // An exact immediate-settlement rule defeated this action's source.
    immediate_source_death: bool,
}

impl SkillExecution {
    pub(in crate::engine::runtime) fn inherit_assassination_marks(&mut self, parent: &Self) {
        self.assassination_marks_at_action_start
            .clone_from(&parent.assassination_marks_at_action_start);
    }

    pub(in crate::engine::runtime) fn set_causing_skill_target(&mut self, target_uid: i64) {
        self.context.causing_skill_target_uid = target_uid;
    }

    pub(in crate::engine::runtime) fn mark_causing_skill_attack(&mut self) {
        self.context.causing_skill_is_attack = true;
    }

    pub(in crate::engine::runtime) fn active_skill_mode(
        &self,
    ) -> crate::engine::skill::action::SkillExecutionMode {
        self.context.active_skill_mode
    }

    pub(in crate::engine::runtime) fn preserves_selected_frame_target(
        &self,
        target: SkillTarget,
        source_uid: i64,
        pool: &TargetPool,
    ) -> bool {
        let SkillTarget::Explicit(selected) = target else {
            return false;
        };
        preserves_selected_frame_target(
            self.context.logic_target,
            source_uid,
            selected,
            pool,
            self.context,
        )
    }

    pub(in crate::engine::runtime) fn configured_target_replaces(
        &self,
        target: SkillTarget,
        source_uid: i64,
        pool: &TargetPool,
    ) -> bool {
        let SkillTarget::Explicit(selected) = target else {
            return false;
        };
        self.configured_targets_exclude(selected)
            && !self.preserves_selected_frame_target(target, source_uid, pool)
    }

    pub(super) fn configured_targets_exclude(&self, selected: i64) -> bool {
        self.context.logic_target != SOURCE_TARGET_CODE
            && self
                .configured_targets
                .as_ref()
                .is_some_and(|targets| !targets.is_empty() && !targets.contains(&selected))
    }

    pub(in crate::engine::runtime) fn resumes_phase(&self) -> bool {
        self.resume_slot > 0 || self.resume_target > 0
    }

    pub(in crate::engine::runtime) fn new(mut context: TargetContext) -> Self {
        context.action_start_ex_point = None;
        context.action_moxie_cost = None;
        context.assist_boss_power_spent = 0;
        Self {
            modifiers: SkillModifiers::default(),
            context,
            judged_rank: None,
            primary_target_uid: None,
            configured_targets: None,
            conduit_aim: None,
            additional_damage_targets: None,
            planned_crits: None,
            action_start_managers: None,
            opening_target_buffs: None,
            assassination_marks_at_action_start: None,
            assassination_rate_marks_at_action_start: None,
            teammate_injury_count: 0,
            affected_targets: Vec::new(),
            attacked_targets: Vec::new(),
            triggered_buff_features: Vec::new(),
            buff_additions: Vec::new(),
            team_injury_count_round: 0,
            team_injury_count_consumed: None,
            resolved_hit_additional_damage: Vec::new(),
            activated_additional_damage: Vec::new(),
            temporary_damage_buffs: Vec::new(),
            pending_additional_damage: Vec::new(),
            pending_after_damage_ops: Vec::new(),
            pending_after_damage_frame_owner: None,
            payment: None,
            moxie_spent: 0,
            payment_critical_damage: 0,
            resume_slot: 0,
            resume_target: 0,
            resume_targets: None,
            effect_started: false,
            healing_modifiers_collected: false,
            opening_effects_emitted: false,
            immediate_source_death: false,
        }
    }

    pub(in crate::engine::runtime) fn with_modifiers(
        mut context: TargetContext,
        modifiers: SkillModifiers,
    ) -> Self {
        context.action_start_ex_point = None;
        context.action_moxie_cost = None;
        context.assist_boss_power_spent = 0;
        Self {
            modifiers,
            context,
            judged_rank: None,
            primary_target_uid: None,
            configured_targets: None,
            conduit_aim: None,
            additional_damage_targets: None,
            planned_crits: None,
            action_start_managers: None,
            opening_target_buffs: None,
            assassination_marks_at_action_start: None,
            assassination_rate_marks_at_action_start: None,
            teammate_injury_count: 0,
            affected_targets: Vec::new(),
            attacked_targets: Vec::new(),
            triggered_buff_features: Vec::new(),
            buff_additions: Vec::new(),
            team_injury_count_round: 0,
            team_injury_count_consumed: None,
            resolved_hit_additional_damage: Vec::new(),
            activated_additional_damage: Vec::new(),
            temporary_damage_buffs: Vec::new(),
            pending_additional_damage: Vec::new(),
            pending_after_damage_ops: Vec::new(),
            pending_after_damage_frame_owner: None,
            payment: None,
            moxie_spent: 0,
            payment_critical_damage: 0,
            resume_slot: 0,
            resume_target: 0,
            resume_targets: None,
            effect_started: false,
            healing_modifiers_collected: false,
            opening_effects_emitted: false,
            immediate_source_death: false,
        }
    }

    pub(in crate::engine::runtime) fn with_payment(
        context: TargetContext,
        payment: Option<crate::engine::skill::action::ActionPayment>,
    ) -> Self {
        let mut execution = Self::new(context);
        execution.context.action_moxie_cost = payment
            .as_ref()
            .and_then(crate::engine::skill::action::ActionPayment::moxie_spent);
        execution.payment = payment;
        execution
    }

    pub(super) fn take_payment(&mut self) -> Option<crate::engine::skill::action::ActionPayment> {
        self.payment.take()
    }

    pub(super) fn has_assist_payment(&self) -> bool {
        matches!(
            self.payment,
            Some(crate::engine::skill::action::ActionPayment::AssistPower(_))
        )
    }

    pub(super) fn record_payment(&mut self, payment: &crate::engine::skill::action::ActionPayment) {
        self.moxie_spent = payment.moxie_spent().unwrap_or_default();
    }

    pub(in crate::engine::runtime) fn prepare_direct_big(
        &mut self,
        moxie_spent: i32,
        remaining_moxie_cost: i32,
    ) {
        self.context.direct_skill_body = true;
        self.context.action_moxie_cost = Some(remaining_moxie_cost);
        self.moxie_spent = moxie_spent;
    }

    pub(in crate::engine::runtime) fn freeze_rate_amounts(
        &mut self,
        gauges: &crate::engine::manager::gauge::GaugeManager,
    ) {
        self.modifiers.freeze_rate_amounts(gauges);
    }

    pub(in crate::engine::runtime) fn apply_opening_might(&mut self, modifier: (AttrId, i32)) {
        self.modifiers.attack_attributes.push(modifier);
    }

    pub(in crate::engine::runtime) fn apply_action_start_missing_hp_attribute(
        &mut self,
        owner_skill_id: i32,
        args: [i32; 4],
        attribute: AttrId,
        delta: i32,
    ) {
        let key = (owner_skill_id, args);
        if !self
            .modifiers
            .applied_action_start_missing_hp
            .contains(&key)
        {
            self.modifiers.applied_action_start_missing_hp.push(key);
        }
        if delta != 0 {
            self.modifiers.attack_attributes.push((attribute, delta));
        }
    }

    pub(in crate::engine::runtime) fn add_skill_targets(&mut self, count: i32) {
        self.context.additional_skill_target_count += count.max(0);
    }

    pub(in crate::engine::runtime) fn expand_skill_targets(
        &mut self,
        managers: &BattleManagers,
        pool: &TargetPool,
        count: i32,
    ) -> bool {
        if count <= 0 {
            return false;
        }
        let source_uid = self.context.active_skill_source_uid;
        let occupied = self
            .configured_targets
            .as_ref()
            .filter(|targets| !targets.is_empty())
            .map_or_else(
                || {
                    managers
                        .catalog()
                        .target_count(self.context.logic_target)
                        .max(1) as usize
                },
                Vec::len,
            )
            + self.context.additional_skill_target_count.max(0) as usize;
        if pool.enemies(source_uid, false).len() <= occupied {
            return false;
        }
        self.add_skill_targets(count);
        true
    }

    pub(super) fn sync_team_injury_count(&mut self, count: i32) {
        self.team_injury_count_round = count.max(0);
        self.context.team_injury_count_round = self.team_injury_count_round;
    }

    pub(super) fn take_team_injury_count_consumption(&mut self) -> Option<DefinitionKey> {
        self.team_injury_count_consumed.take()
    }

    pub(in crate::engine::runtime) fn record_kills(&mut self, count: i32) {
        self.context.action_kill_count += count.max(0);
    }

    pub(in crate::engine::runtime) fn set_team_entity_exit_count(&mut self, count: i32) {
        self.context.team_entity_exit_count = Some(count.max(0));
    }

    pub(in crate::engine::runtime) fn record_immediate_source_death(&mut self) {
        self.immediate_source_death = true;
    }

    pub(super) fn immediate_source_death(&self) -> bool {
        self.immediate_source_death
    }

    pub(in crate::engine::runtime) fn record_guard_breaks(&mut self, count: i32) {
        self.context.action_guard_break_count += count.max(0);
    }

    pub(in crate::engine::runtime) fn record_damage(&mut self, amount: i32) {
        self.context.action_damage_amount += amount.max(0);
        self.context.action_dealt_damage = self.context.action_damage_amount > 0;
    }

    pub(super) fn record_crits(&mut self, count: i32) {
        self.context.action_crit_count += count.max(0);
    }

    pub(in crate::engine::runtime) fn record_attacks(
        &mut self,
        targets: impl IntoIterator<Item = i64>,
    ) {
        for target_uid in targets {
            if !self.attacked_targets.contains(&target_uid) {
                self.attacked_targets.push(target_uid);
            }
        }
    }

    pub(super) fn attack_target(&self) -> Option<i64> {
        if let Some(uid) = self.primary_target_uid
            && self.attacked_targets.contains(&uid)
        {
            return Some(uid);
        }
        let [uid] = self.attacked_targets.as_slice() else {
            return None;
        };
        Some(*uid)
    }

    pub(super) fn record_triggered_buff_feature(&mut self, event: BuffFeatureTriggeredEvent) {
        self.triggered_buff_features.push(event);
    }

    pub(super) fn take_triggered_buff_features(&mut self) -> Vec<BuffFeatureTriggeredEvent> {
        std::mem::take(&mut self.triggered_buff_features)
    }

    pub(in crate::engine::runtime) fn record_assist_boss_power_spend(
        &mut self,
        change: EurekaApplyResult,
        caster_uid: i64,
    ) {
        if change.power_id == PowerType::AssistBoss.id()
            && change.source_uid == caster_uid
            && change.target_uid == caster_uid
            && change.applied_delta < 0
        {
            self.context.assist_boss_power_spent = self
                .context
                .assist_boss_power_spent
                .saturating_add(change.applied_delta.saturating_neg());
        }
    }

    pub(in crate::engine::runtime) fn record_buff_additions(
        &mut self,
        additions: impl IntoIterator<Item = (i32, i32)>,
    ) {
        for (buff_id, amount) in additions {
            if amount > 0 {
                let total = self.buff_addition(buff_id);
                total.stored = total.stored.saturating_add(amount);
            }
        }
    }

    pub(in crate::engine::runtime) fn record_burn(
        &mut self,
        application: crate::engine::manager::buff::BurnApplication,
    ) {
        let main_target = self.primary_target_uid == Some(application.target_uid);
        let total = self.buff_addition(application.buff_id);
        total.admitted = total.admitted.saturating_add(application.layers);
        if main_target {
            total.main_burn_overflow = total
                .main_burn_overflow
                .saturating_add(application.partial_overflow);
        }
    }

    fn buff_addition(&mut self, buff_id: i32) -> &mut BuffAddition {
        let index = self
            .buff_additions
            .iter()
            .position(|total| total.buff_id == buff_id)
            .unwrap_or_else(|| {
                self.buff_additions.push(BuffAddition {
                    buff_id,
                    ..Default::default()
                });
                self.buff_additions.len() - 1
            });
        &mut self.buff_additions[index]
    }

    pub(in crate::engine::runtime) fn sync_lifecycle_event(
        &self,
        event: &mut crate::engine::skill::action::SkillActionEvent,
    ) {
        event.damage_amount = self.context.action_damage_amount;
        event.kill_count = self.context.action_kill_count;
        event.crit_count = self.context.action_crit_count;
        event.guard_break_count = self.context.action_guard_break_count;
        event.attacked_target_uids = self.attacked_targets.clone();
        event.teammate_injury_count = self.teammate_injury_count;
        event.teammate_injury_count_not_reset = self.teammate_injury_count;
        event.team_injury_count_round = self.team_injury_count_round;
        event.buff_additions = self.buff_additions.as_slice().into();
    }

    pub(super) fn take_additional_damage(&mut self) -> Vec<AdditionalDamageBatch> {
        std::mem::take(&mut self.pending_additional_damage)
    }

    pub(super) fn set_after_damage_ops(
        &mut self,
        ops: Vec<RuleOp>,
        frame_owner: Option<crate::engine::runtime::record::FrameOwner>,
    ) {
        self.pending_after_damage_ops = ops;
        self.pending_after_damage_frame_owner = frame_owner;
    }

    pub(super) fn has_after_damage_ops(&self) -> bool {
        !self.pending_after_damage_ops.is_empty()
    }

    pub(super) fn take_after_damage_ops(
        &mut self,
    ) -> (
        Vec<RuleOp>,
        Option<crate::engine::runtime::record::FrameOwner>,
    ) {
        (
            std::mem::take(&mut self.pending_after_damage_ops),
            self.pending_after_damage_frame_owner.take(),
        )
    }

    pub(in crate::engine::runtime) fn record_targets(
        &mut self,
        targets: impl IntoIterator<Item = i64>,
    ) {
        for target_uid in targets {
            if target_uid != 0 && !self.affected_targets.contains(&target_uid) {
                self.affected_targets.push(target_uid);
            }
        }
    }

    pub(super) fn activate_additional_damage(&mut self, planned: LinkedDamagePlan) {
        if planned.is_resolved_hit_derived() {
            self.resolved_hit_additional_damage.push(planned);
        } else {
            self.activated_additional_damage.push(planned);
        }
    }

    pub(super) fn has_activated_additional_damage(&self, candidate: &LinkedDamagePlan) -> bool {
        self.resolved_hit_additional_damage
            .iter()
            .chain(&self.activated_additional_damage)
            .any(|planned| {
                planned.feature.buff_uid == candidate.feature.buff_uid
                    && planned.feature.buff_id == candidate.feature.buff_id
            })
    }
}

pub(super) struct DeferredAdditionalDamage {
    pub(super) source_uid: i64,
    pub(super) action_owner_uid: i64,
    pub(super) target_uid: i64,
    pub(super) skill_id: i32,
    pub(super) rate: i32,
    pub(super) attack_attributes: Vec<(AttrId, i32)>,
    pub(super) attack_bonus: i32,
    pub(super) career_ratio_bonus: i32,
    pub(super) attack_career: Option<i32>,
    pub(super) additional_attack_career: Option<i32>,
    pub(super) force_career_restraint: bool,
    pub(super) critical_multiplier_remainder: i32,
    pub(super) is_crit: bool,
    pub(super) extra_skill_kind: i32,
    pub(super) performs_extra_action: bool,
    pub(super) formula: crate::engine::damage::DamageFormula,
    pub(super) attack_replacement: Option<crate::engine::skill::buff_act::AttackReplacement>,
    pub(super) credited_source_uid: i64,
    pub(super) assassination_triggered_by_target: bool,
    pub(super) origin: CommandOrigin,
    pub(super) ignore_riposte: bool,
}

pub(super) enum PendingAdditionalHit {
    Resolved(LinkedHit),
    Deferred(Box<DeferredAdditionalDamage>),
}

impl PendingAdditionalHit {
    pub(super) fn target_uid(&self) -> i64 {
        match self {
            Self::Resolved(hit) => hit.target_uid,
            Self::Deferred(deferred) => deferred.target_uid,
        }
    }

    pub(super) fn resolve(self, pool: &TargetPool, managers: &BattleManagers) -> Option<LinkedHit> {
        match self {
            Self::Resolved(hit) => Some(hit),
            Self::Deferred(deferred) => {
                let mut command = damage::resolve_additional_damage_command(
                    damage::DamageRequest {
                        source_uid: deferred.source_uid,
                        action_owner_uid: deferred.action_owner_uid,
                        target_uid: deferred.target_uid,
                        skill_id: deferred.skill_id,
                        rate: deferred.rate,
                        rate_terms: &[],
                        attack_attributes: &deferred.attack_attributes,
                        attack_bonus: deferred.attack_bonus,
                        career_ratio_bonus: deferred.career_ratio_bonus,
                        attack_career: deferred.attack_career,
                        additional_attack_career: deferred.additional_attack_career,
                        force_career_restraint: deferred.force_career_restraint,
                        critical_multiplier_remainder: deferred.critical_multiplier_remainder,
                        is_conduit: false,
                        is_crit: deferred.is_crit,
                        extra_skill_kind: deferred.extra_skill_kind,
                        performs_extra_action: deferred.performs_extra_action,
                    },
                    damage::DamageRuntime {
                        fight_version: managers.fight_version(),
                        pool,
                        attributes: &managers.attribute,
                        buffs: &managers.buff,
                        target_buffs: &managers.buff,
                        hp: &managers.hp,
                        fields: Some((&managers.field, managers.catalog())),
                        emitter: Some(&managers.emitter),
                        team_inspiration: 0,
                    },
                    deferred.formula,
                    deferred.attack_replacement,
                    deferred.credited_source_uid,
                    deferred.assassination_triggered_by_target,
                    deferred.origin,
                )?;
                if let HpCommand::Damage(damage) = &mut command {
                    damage.ignore_riposte = deferred.ignore_riposte;
                    let attack_rate = deferred
                        .attack_attributes
                        .iter()
                        .filter(|(attr, _)| *attr == crate::engine::entity::attr::AttrId::LeechRate)
                        .map(|(_, delta)| *delta)
                        .sum();
                    damage.leech = Some(damage::leech(
                        managers,
                        damage.source_uid,
                        attack_rate,
                        damage.amount,
                    ))
                    .filter(|leech| leech.rate > 0 && leech.efficacy > 0);
                }
                Some(LinkedHit {
                    target_uid: deferred.target_uid,
                    commands: vec![command],
                })
            }
        }
    }
}

pub(super) struct AdditionalDamageBatch {
    pub(super) hits: Vec<PendingAdditionalHit>,
    pub(super) remove_buff_id: Option<i32>,
}

pub(super) struct DamageOps {
    pub(super) buff_act_frame_owner: Option<crate::engine::runtime::record::FrameOwner>,
    pub(super) before_damage: Vec<RuleOp>,
    pub(super) forced_critical_markers: Vec<RuleOp>,
    pub(super) damage: Vec<HpCommand>,
    pub(super) additional_damage: Vec<AdditionalDamageBatch>,
    pub(super) after_damage: Vec<RuleOp>,
    pub(super) main_target: Option<i64>,
    pub(super) avoided: Vec<(ActiveBuffFeature, Vec<RuleOp>)>,
}
pub(super) struct AdditionalDamageActivation {
    pub(super) additional: LinkedDamagePlan,
    pub(super) buff_act_ops: Vec<RuleOp>,
    pub(super) skill_ops: Vec<RuleOp>,
    pub(super) temporary_buff: Option<(CommandOrigin, i32)>,
    pub(super) pays_extra_action_cost: bool,
}

#[derive(Clone)]
pub(super) struct LinkedDamagePlan {
    pub(super) feature: ActiveBuffFeature,
    spec: crate::engine::skill::buff_act::additional_damage::AdditionalDamageSpec,
    uses_extra_lane: bool,
}

struct DamageTargeting<'a> {
    managers: &'a BattleManagers,
    pool: &'a TargetPool,
    catalog: &'a SkillEffectCatalog,
}

mod crit;
mod damage_plan;
mod linked_damage;

pub(super) use crit::forces_critical;
pub(super) use crit::plan_crits;
use crit::planned_crit_chance;
pub(super) use crit::split_excess_crit_conversion;
pub(super) use damage_plan::damage_ops;
use damage_plan::damage_targets;
pub(super) use damage_plan::snapshot_action_start_damage_state;
use linked_damage::additional_damage_main_target;
use linked_damage::performs_extra_action;
