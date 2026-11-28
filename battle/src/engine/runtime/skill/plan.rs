use crate::engine::{
    damage::{AttackPlan, DamageRateTerm, handler as damage},
    entity::attr::AttrId,
    event::payload::BuffFeatureTriggeredEvent,
    manager::{
        BattleManagers,
        buff::ActiveBuffFeature,
        hp::{HpCommand, LinkedHit},
    },
    runtime::determinism::RoundDeterminism,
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
    pub(super) additional_damage_targets: Option<Vec<i64>>,
    pub(super) planned_crits: Option<Vec<(i64, bool)>>,
    pub(super) action_start_managers: Option<Arc<BattleManagers>>,
    pub(super) opening_target_buffs: Option<rate::OpeningTargetBuffs>,
    pub(super) assassination_marks_at_action_start:
        Option<Vec<crate::engine::skill::buff_act::assassination::TargetMark>>,
    pub(super) assassination_rate_marks_at_action_start: Option<Vec<(i64, i32)>>,
    pub(super) injured_allies: Vec<i64>,
    pub(super) affected_targets: Vec<i64>,
    pub(super) attacked_targets: Vec<i64>,
    triggered_buff_features: Vec<BuffFeatureTriggeredEvent>,
    pub(super) buff_additions: Vec<BuffAddition>,
    pub(super) team_injury_count_round: i32,
    team_injury_count_consumed: Option<DefinitionKey>,
    pub(super) resolved_hit_additional_damage: Vec<LinkedDamagePlan>,
    pub(super) activated_additional_damage: Vec<LinkedDamagePlan>,
    pub(super) temporary_damage_buffs: Vec<(CommandOrigin, i32)>,
    pub(super) pending_additional_damage: Vec<LinkedHit>,
    pending_after_damage_ops: Vec<RuleOp>,
    pending_after_damage_frame_owner: Option<crate::engine::runtime::record::FrameOwner>,
    payment: Option<crate::engine::skill::action::ActionPayment>,
    pub(super) moxie_spent: i32,
    pub(in crate::engine::runtime) payment_critical_damage: i32,
    // The next slot to run when a phase continues after an earlier slot's changes commit.
    pub(super) resume_slot: usize,
    // The next target in a slot whose prior target must settle first.
    pub(super) resume_target: usize,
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
        if self.context.logic_target == SOURCE_TARGET_CODE
            || self.preserves_selected_frame_target(target, source_uid, pool)
        {
            return false;
        }
        self.configured_targets
            .as_ref()
            .is_some_and(|targets| !targets.is_empty() && !targets.contains(&selected))
    }

    pub(in crate::engine::runtime) fn resumes_phase(&self) -> bool {
        self.resume_slot > 0 || self.resume_target > 0
    }

    pub(in crate::engine::runtime) fn new(mut context: TargetContext) -> Self {
        context.action_start_ex_point = None;
        Self {
            modifiers: SkillModifiers::default(),
            context,
            judged_rank: None,
            primary_target_uid: None,
            configured_targets: None,
            additional_damage_targets: None,
            planned_crits: None,
            action_start_managers: None,
            opening_target_buffs: None,
            assassination_marks_at_action_start: None,
            assassination_rate_marks_at_action_start: None,
            injured_allies: Vec::new(),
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
        Self {
            modifiers,
            context,
            judged_rank: None,
            primary_target_uid: None,
            configured_targets: None,
            additional_damage_targets: None,
            planned_crits: None,
            action_start_managers: None,
            opening_target_buffs: None,
            assassination_marks_at_action_start: None,
            assassination_rate_marks_at_action_start: None,
            injured_allies: Vec::new(),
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
        Self {
            payment,
            moxie_spent: 0,
            ..Self::new(context)
        }
    }

    pub(super) fn take_payment(&mut self) -> Option<crate::engine::skill::action::ActionPayment> {
        self.payment.take()
    }

    pub(super) fn record_payment(&mut self, payment: &crate::engine::skill::action::ActionPayment) {
        self.moxie_spent = payment.spent();
    }

    pub(in crate::engine::runtime) fn prepare_direct_big(&mut self, additional_moxie: i32) {
        self.context.direct_skill_body = true;
        self.context.additional_moxie = additional_moxie;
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

    pub(in crate::engine::runtime) fn record_injuries(
        &mut self,
        targets: impl IntoIterator<Item = i64>,
    ) {
        for target_uid in targets {
            if !self.injured_allies.contains(&target_uid) {
                self.injured_allies.push(target_uid);
            }
        }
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
        event.teammate_injury_count = self.injured_allies.len() as i32;
        event.teammate_injury_count_not_reset = self.injured_allies.len() as i32;
        event.team_injury_count_round = self.team_injury_count_round;
        event.buff_additions.clone_from(&self.buff_additions);
    }

    pub(super) fn take_additional_damage(&mut self) -> Vec<LinkedHit> {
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

pub(super) fn snapshot_action_start_damage_state(
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    skill_id: i32,
    execution: &mut SkillExecution,
) -> Result<(), super::SkillOpError> {
    execution
        .assassination_marks_at_action_start
        .get_or_insert_with(|| {
            crate::engine::skill::buff_act::assassination::marked_targets(managers)
        });
    execution.assassination_rate_marks_at_action_start = Some(
        crate::engine::skill::buff_act::assassination::rate_marks_for_skill(
            execution
                .assassination_marks_at_action_start
                .as_deref()
                .unwrap_or_default(),
            catalog,
            skill_id,
        )
        .map_err(|error| {
            super::SkillOpError::UnsupportedAssassinationReactionCardinality {
                skill_id: error.skill_id,
                buff_id: error.buff_id,
                count: error.count,
            }
        })?,
    );
    Ok(())
}

pub(super) struct DamageOps {
    pub(super) buff_act_frame_owner: Option<crate::engine::runtime::record::FrameOwner>,
    pub(super) before_damage: Vec<RuleOp>,
    pub(super) damage: Vec<HpCommand>,
    pub(super) additional_damage: Vec<LinkedHit>,
    pub(super) after_damage: Vec<RuleOp>,
    pub(super) main_target: Option<i64>,
    pub(super) avoided: Vec<ActiveBuffFeature>,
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

impl LinkedDamagePlan {
    fn is_resolved_hit_derived(&self) -> bool {
        self.spec.formula == crate::engine::damage::DamageFormula::ResolvedHitProportionalAdditional
    }

    fn for_execution(
        source_uid: i64,
        managers: &BattleManagers,
        execution: &SkillExecution,
        extra_action: bool,
    ) -> Vec<Self> {
        // Damage derived from the resolved main hit stays in that hit's lane. Independently rolled
        // cast-local and pre-existing linked producers follow it in their own activation order.
        let mut planned = execution.resolved_hit_additional_damage.clone();
        planned.extend(
            execution
                .modifiers
                .additional_damage
                .iter()
                .filter_map(|modifier| {
                    crate::engine::skill::buff_act::additional_damage::configured(
                        managers.catalog(),
                        modifier.buff_id,
                        source_uid,
                        source_uid,
                    )
                    .map(|(feature, spec)| Self {
                        feature,
                        spec,
                        uses_extra_lane: spec.uses_extra_lane(managers, extra_action),
                    })
                }),
        );
        planned.extend(execution.activated_additional_damage.iter().cloned());
        planned
    }
}

fn performs_extra_action(invocation: &SkillInvocation, execution: &SkillExecution) -> bool {
    crate::engine::skill::action::performs_extra_action(
        invocation.card_index,
        invocation.mode,
        execution.context.extra_skill_kind,
    )
}

fn additional_damage_main_target(
    invocation: &SkillInvocation,
    target_order: &[i64],
) -> Option<i64> {
    match invocation.target {
        SkillTarget::Explicit(target_uid) => Some(target_uid),
        _ => target_order.first().copied(),
    }
}

impl LinkedDamagePlan {
    pub(super) fn attack_inputs(
        local: &[(crate::engine::entity::attr::AttrId, i32)],
        shared: &[(crate::engine::entity::attr::AttrId, i32)],
        caster_attack_bonus: i32,
        caster_penetration: i32,
        action_owner_uid: i64,
        caster_uid: i64,
        credited_source_uid: i64,
    ) -> (Vec<(crate::engine::entity::attr::AttrId, i32)>, i32) {
        let mut attributes: Vec<_> = local
            .iter()
            .copied()
            .filter(|(attr, _)| {
                !matches!(
                    attr,
                    crate::engine::entity::attr::AttrId::CriticalRate
                        | crate::engine::entity::attr::AttrId::CriticalDmg
                ) || credited_source_uid == action_owner_uid
            })
            .chain(shared.iter().copied())
            .filter(|(attr, _)| {
                !matches!(
                    attr,
                    crate::engine::entity::attr::AttrId::UltimateMight
                        | crate::engine::entity::attr::AttrId::IncantationMight
                        | crate::engine::entity::attr::AttrId::UltimateMightMultiplier
                        | crate::engine::entity::attr::AttrId::IncantationSkillUltMightMultiplier
                        | crate::engine::entity::attr::AttrId::IncantationMightMultiplier
                        | crate::engine::entity::attr::AttrId::UltimateIncantationMightMultiplier
                )
            })
            .collect();
        let attack_bonus = if credited_source_uid == caster_uid {
            if caster_penetration != 0 {
                attributes.push((
                    crate::engine::entity::attr::AttrId::Penetration,
                    caster_penetration,
                ));
            }
            caster_attack_bonus
        } else {
            0
        };
        (attributes, attack_bonus)
    }

    pub(super) fn activations(
        invocation: &SkillInvocation,
        managers: &BattleManagers,
        execution: &SkillExecution,
    ) -> Vec<AdditionalDamageActivation> {
        let extra_action = performs_extra_action(invocation, execution);
        crate::engine::skill::buff_act::additional_damage::active_features(
            managers,
            invocation.plan.source_uid,
        )
        .into_iter()
        .filter_map(|(feature, spec)| {
            let uses_extra_lane = spec.uses_extra_lane(managers, extra_action);
            let additional = Self {
                feature,
                spec,
                uses_extra_lane,
            };
            let origin =
                crate::engine::skill::buff_act::feature_command_origin(&additional.feature)?;
            let temporary_buff = (additional.spec.temp_buff_id > 0)
                .then_some((origin, additional.spec.temp_buff_id));
            let mut buff_act_ops = Vec::new();
            if additional.spec.source_count_cost > 0 && additional.feature.buff_uid > 0 {
                buff_act_ops.push(RuleOp::Command(
                    crate::engine::skill::rule::output::BattleCommand::Buff(
                        crate::engine::manager::buff::BuffCommand::ConsumeCount(
                            crate::engine::manager::buff::BuffConsume {
                                origin,
                                target_uid: additional.feature.owner_uid,
                                selector: crate::engine::manager::buff::BuffSelector::Uid(
                                    additional.feature.buff_uid,
                                ),
                                amount: additional.spec.source_count_cost,
                                depleted: crate::engine::manager::buff::DepletedBuff::Remove,
                            },
                        ),
                    ),
                ));
            }
            let mut skill_ops = Vec::new();
            if let Some((origin, buff_id)) = temporary_buff {
                skill_ops.push(RuleOp::Command(
                    crate::engine::skill::rule::output::BattleCommand::Buff(
                        crate::engine::manager::buff::BuffCommand::Grant(
                            crate::engine::manager::buff::BuffGrant {
                                origin,
                                source_uid: invocation.plan.source_uid,
                                target_uid: invocation.plan.source_uid,
                                buff_id,
                                amount: None,
                                occurrences: 1,
                                child_uid_reservations: 0,
                            },
                        ),
                    ),
                ));
            }
            let cost = crate::engine::skill::buff_act::additional_damage::extra_action_cost_op(
                &additional.feature,
                additional.spec,
                uses_extra_lane,
            );
            let pays_extra_action_cost = cost.is_some();
            buff_act_ops.extend(cost);
            Some(AdditionalDamageActivation {
                additional,
                buff_act_ops,
                skill_ops,
                temporary_buff,
                pays_extra_action_cost,
            })
        })
        .collect()
    }
}

pub(super) fn split_excess_crit_conversion(excess_crit: i32, conversion_rate: i32) -> (i32, i32) {
    let numerator = i64::from(excess_crit) * i64::from(conversion_rate);
    ((numerator / 1000) as i32, (numerator % 1000) as i32)
}

pub(super) fn damage_ops(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    effect_skill_id: i32,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
) -> Result<DamageOps, super::SkillOpError> {
    let source_uid = invocation.plan.source_uid;
    let skill_id = invocation.plan.skill_id;
    let skill_bloodlust = catalog.get(effect_skill_id).is_some_and(|effect| {
        effect.slots.iter().any(|slot| {
            slot.behavior.spec.kind
                == crate::engine::skill::behavior::classify::BehaviorKind::Bloodlust
        })
    });
    let riposte_damage = RiposteDamage::for_action(
        managers,
        pool,
        source_uid,
        execution.context.extra_skill_kind,
    )
    .map_err(super::SkillOpError::FoundationCounter)?;
    let skill_model_id = managers.catalog().skill_hero_id(skill_id);
    let action_owner_uid = pool
        .allies(source_uid)
        .iter()
        .find(|entity| {
            skill_model_id == Some(entity.model_id)
                || pool.skill_slot(managers, entity.uid, skill_id) >= 0
        })
        .map(|entity| entity.uid)
        .unwrap_or(source_uid);
    let rend = crate::engine::skill::buff_act::emitter_rend_target::resolve(
        managers,
        pool,
        source_uid,
        execution.context.emitter_attack_index,
        execution.context.emitter_attack_max,
    );
    let (targets, base_count, behavior_extra_count) = damage_targets(
        invocation,
        DamageTargeting {
            managers,
            pool,
            catalog,
        },
        effect_skill_id,
        determinism,
        execution,
        rend.as_ref(),
    );
    let additional_target_order = execution
        .additional_damage_targets
        .as_ref()
        .filter(|targets| !targets.is_empty())
        .cloned()
        .unwrap_or_else(|| targets.clone());
    let additional_main_target =
        additional_damage_main_target(invocation, &additional_target_order);
    execution.record_targets(targets.iter().copied());
    let passive_skills = pool
        .entity(source_uid)
        .map(|entity| entity.passive_skills.as_slice())
        .unwrap_or_default();
    let main_target = targets.first().copied();
    let extra_action = performs_extra_action(invocation, execution);
    let additional = LinkedDamagePlan::for_execution(source_uid, managers, execution, extra_action)
        .into_iter()
        .filter_map(|additional| {
            crate::engine::skill::buff_act::feature_command_origin(&additional.feature).map(
                |origin| {
                    (
                        additional.feature,
                        additional.spec,
                        additional.uses_extra_lane,
                        origin,
                    )
                },
            )
        })
        .collect::<Vec<_>>();
    let active_rate_terms =
        crate::engine::skill::buff_act::life_attack_fix_rate::active_damage_rate_terms(
            source_uid,
            &managers.buff,
            &managers.hp,
            invocation.channel_rate_buff,
        );
    let target_count_damage_bonus =
        crate::engine::skill::buff_act::attr_by_skill_target_count::owner_attribute_delta(
            managers,
            source_uid,
            execution.context.damage_target_count_kind,
            crate::engine::entity::attr::AttrId::DmgBonus,
        );
    let source_damage_type = crate::engine::skill::buff_act::emitter_damage_type::source_type(
        source_uid, pool, managers,
    );
    let is_big_skill = catalog.is_big_skill(skill_id);
    let mut damage_commands = Vec::new();
    let mut additional_damage_commands = Vec::new();
    let mut avoided = Vec::new();
    let mut crit_count = 0;
    let inherent_assassinate = execution.context.active_skill_assassinate;
    for (index, target_uid) in targets.into_iter().enumerate() {
        if !crate::engine::skill::buff_act::dodge_spec_skill::ignored(managers, source_uid)
            && let Some(feature) = crate::engine::skill::buff_act::dodge_spec_skill::avoidance(
                managers,
                target_uid,
                pool.skill_slot(managers, source_uid, skill_id),
                source_damage_type,
            )
        {
            avoided.push(feature);
            if main_target == Some(target_uid) {
                damage_commands.push(damage::resolve_avoided_attack_command(
                    source_uid,
                    target_uid,
                    CommandOrigin {
                        domain: RuleDomain::Skill,
                        key: DefinitionKey::new(skill_id, "SkillDamage"),
                    },
                ));
            }
            continue;
        }
        let mut target_modifiers = execution.modifiers.clone();
        let mut target_context = execution.context;
        target_context.hit_source_uid = source_uid;
        target_context.hit_skill_is_attack = Some(catalog.is_attack(effect_skill_id));
        target_context.hit_target_uid = target_uid;
        target_context.runtime_target_uid = target_uid;
        rate::emit_active_target_attack_attributes(
            &mut target_modifiers,
            source_uid,
            effect_skill_id,
            skill_id,
            rate::RateRuntime {
                effects: catalog,
                managers,
                pool,
                context: target_context,
            },
            determinism,
        );
        rate::emit_passive_hit_attributes(
            &mut target_modifiers,
            source_uid,
            skill_id,
            passive_skills,
            rate::RateRuntime {
                effects: catalog,
                managers,
                pool,
                context: target_context,
            },
            determinism,
            execution.opening_target_buffs.as_ref(),
        );
        // Linked hits are owned by their credited source. Keep the triggering action's shared
        // source lane, but do not leak modifiers that the target applies to that action's actor.
        let linked_modifiers = target_modifiers.clone();
        let mut linked_attack_attributes = linked_modifiers.attack_attributes.clone();
        let incoming_modifiers = rate::incoming_target_attack_modifiers(
            source_uid,
            target_uid,
            skill_id,
            rate::RateRuntime {
                effects: catalog,
                managers,
                pool,
                context: execution.context,
            },
            determinism,
        );
        // Target-owned incoming attributes describe the triggering attack. They constrain every
        // hit in that attack, including damage credited to a linked producer.
        let shared_linked_attack_attributes = incoming_modifiers.attack_attributes.clone();
        target_modifiers.merge(incoming_modifiers);
        execution.team_injury_count_consumed = execution
            .team_injury_count_consumed
            .or(target_modifiers.consume_team_injury_count_round);
        let crit_conversion_rate = target_modifiers.critical_conversion_rate()
            + crate::engine::skill::buff_act::crit_rate_alter2::owner_conversion_rate(
                source_uid,
                &managers.buff,
                &managers.hp,
            )
            + crate::engine::skill::buff_act::crit_rate_alter_by_other_buff::owner_conversion_rate(
                source_uid,
                &managers.buff,
                &managers.hp,
            );
        let mut attack_attributes = target_modifiers.primary_attack_attributes();
        if execution.payment_critical_damage != 0 {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::CriticalDmg,
                execution.payment_critical_damage.saturating_neg(),
            ));
        }
        attack_attributes.extend(
            crate::engine::skill::buff_act::ultimate_attribute::attributes(
                managers,
                source_uid,
                is_big_skill,
            ),
        );
        if target_count_damage_bonus != 0 {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::DmgBonus,
                target_count_damage_bonus,
            ));
            linked_attack_attributes.push((
                crate::engine::entity::attr::AttrId::DmgBonus,
                target_count_damage_bonus,
            ));
        }
        attack_attributes.extend(
            crate::engine::skill::buff_act::incoming_target_attack_attributes(
                managers,
                target_uid,
                source_damage_type,
                is_big_skill,
            ),
        );
        // Linked damage keeps the triggering attack's shared damage lane.
        // Inherent Assassination belongs to its attacker, while a target
        // trigger converts the whole incoming attack, including linked hits.
        let assassination = crate::engine::skill::buff_act::assassination::target_modifier(
            managers,
            source_uid,
            target_uid,
            inherent_assassinate,
            execution.assassination_marks_at_action_start.as_deref(),
            execution
                .assassination_rate_marks_at_action_start
                .as_deref(),
        );
        execution.context.active_skill_assassinate |= assassination.assassinate;
        if assassination.final_damage_bonus != 0 {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::FinalDmgBonus,
                assassination.final_damage_bonus,
            ));
        }
        for attr_id in [
            crate::engine::entity::attr::AttrId::CriticalDmg,
            crate::engine::entity::attr::AttrId::DmgBonus,
        ] {
            let delta = crate::engine::skill::buff_act::target_attack_attribute_delta(
                managers,
                target_uid,
                extra_action,
                attr_id,
            );
            if delta != 0 {
                attack_attributes.push((attr_id, delta));
                // A linked producer shares the triggering action's damage lane, while its
                // independently rolled critical hit keeps its own critical-damage lane.
                if crate::engine::skill::buff_act::shell::linked_damage_inherits_attribute(
                    execution.context.extra_skill_kind,
                    attr_id,
                ) {
                    linked_attack_attributes.push((attr_id, delta));
                }
            }
        }
        if index >= base_count + behavior_extra_count
            && execution.context.extra_damage_target_final_damage_delta != 0
        {
            attack_attributes.push((
                crate::engine::entity::attr::AttrId::FinalDmgBonus,
                execution.context.extra_damage_target_final_damage_delta,
            ));
        }
        let excess_crit =
            damage::excess_crit_rate(source_uid, target_uid, pool, managers, &attack_attributes);
        let (converted, critical_multiplier_remainder) =
            split_excess_crit_conversion(excess_crit, crit_conversion_rate);
        if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
            let crit_chance = damage::crit_chance_with_attack_attributes(
                source_uid,
                target_uid,
                pool,
                managers,
                &attack_attributes,
            );
            eprintln!(
                "crit chance skill={skill_id} source={source_uid} target={target_uid} chance={crit_chance} excess={excess_crit} conversion_rate={crit_conversion_rate} converted={converted} conversion_remainder={critical_multiplier_remainder}"
            );
        }
        if converted != 0 {
            attack_attributes.push((crate::engine::entity::attr::AttrId::CriticalDmg, converted));
        }
        let rate_terms = target_modifiers
            .rates
            .iter()
            .filter(|modifier| modifier.target_uid == 0 || modifier.target_uid == target_uid)
            .map(|modifier| DamageRateTerm {
                opcode: modifier.opcode,
                rate: modifier.amount.resolve(&managers.gauge),
                career_scaled: modifier.career_scaled,
                composition: modifier.composition,
            })
            .chain(active_rate_terms.iter().copied())
            .chain(rend.as_ref().and_then(|rend| rend.rate_term(target_uid)))
            .collect::<Vec<_>>();
        let linked_rate_terms = linked_modifiers
            .rates
            .iter()
            .filter(|modifier| modifier.target_uid == 0 || modifier.target_uid == target_uid)
            .map(|modifier| DamageRateTerm {
                opcode: modifier.opcode,
                rate: modifier.amount.resolve(&managers.gauge),
                career_scaled: modifier.career_scaled,
                composition: modifier.composition,
            })
            .chain(active_rate_terms.iter().copied())
            .chain(rend.as_ref().and_then(|rend| rend.rate_term(target_uid)))
            .filter(|term| {
                term.composition == crate::engine::damage::DamageRateComposition::ProducerMultiplier
            })
            .collect::<Vec<_>>();
        let is_crit = execution
            .planned_crits
            .as_ref()
            .and_then(|planned| {
                planned
                    .iter()
                    .find_map(|(uid, crit)| (*uid == target_uid).then_some(*crit))
            })
            .unwrap_or_else(|| {
                determinism.roll_hidden_crit(
                    skill_id,
                    source_uid,
                    target_uid,
                    planned_crit_chance(
                        source_uid,
                        target_uid,
                        managers,
                        pool,
                        execution,
                        extra_action,
                        &attack_attributes,
                    ),
                )
            });
        let main_target = main_target == Some(target_uid);
        let attack_plan = AttackPlan {
            source_uid,
            target_uid,
            skill_id,
            rate: catalog.damage_rate(effect_skill_id),
            rate_terms,
            attack_attributes: attack_attributes.clone(),
            attack_bonus: target_modifiers.caster_attack_bonus,
            career_ratio_bonus: target_modifiers.career_ratio_bonus,
            attack_career: target_modifiers.attack_career,
            additional_attack_career: target_modifiers.additional_attack_career,
            force_career_restraint: target_modifiers.force_career_restraint,
            critical_multiplier_remainder,
            is_conduit: managers.conduit.owns_skill(source_uid, skill_id),
            is_crit,
            assassinate: assassination.assassinate,
            main_target,
            extra_skill_kind: execution.context.extra_skill_kind,
            performs_extra_action: extra_action,
            additional_enabled: false,
            additional_is_crit: None,
        };
        let damage_runtime = damage::DamageRuntime {
            fight_version: managers.fight_version(),
            pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: Some((&managers.field, managers.catalog())),
            emitter: Some(&managers.emitter),
            team_inspiration: 0,
        };
        let main_origin = CommandOrigin {
            domain: RuleDomain::Skill,
            key: DefinitionKey::new(skill_id, "SkillDamage"),
        };
        let mut resolved_main_damage = None;
        if let Some(mut resolved) =
            damage::resolve_attack_command_with_precision(&attack_plan, damage_runtime, main_origin)
        {
            if let HpCommand::Damage(damage) = &mut resolved.command {
                damage.ignore_riposte = target_modifiers.ignore_riposte;
                resolved_main_damage = Some((*damage, resolved.fraction, resolved.base_rate));
                if let Some(command) = riposte_damage.as_ref().and_then(|producer| {
                    producer.hit(
                        *damage,
                        skill_id,
                        &shared_linked_attack_attributes,
                        managers,
                        damage_runtime,
                        determinism,
                    )
                }) {
                    additional_damage_commands.push(LinkedHit {
                        target_uid,
                        commands: crate::engine::skill::buff_act::absorb_hurt::route(
                            managers, pool, command,
                        ),
                    });
                }
            }
            crit_count += i32::from(is_crit);
            let hit_amount = match &resolved.command {
                HpCommand::Damage(damage) => damage.amount,
                _ => 0,
            };
            damage_commands.extend(crate::engine::skill::buff_act::absorb_hurt::route(
                managers,
                pool,
                resolved.command,
            ));
            if !skill_bloodlust {
                let attack_rate = attack_attributes
                    .iter()
                    .filter(|(attr, _)| *attr == crate::engine::entity::attr::AttrId::LeechRate)
                    .map(|(_, delta)| *delta)
                    .sum();
                let amount = damage::leech_amount(managers, source_uid, hit_amount, attack_rate);
                if amount > 0 {
                    damage_commands.push(HpCommand::Heal(crate::engine::manager::hp::HpHeal {
                        origin: main_origin,
                        source_uid,
                        target_uid: source_uid,
                        amount,
                        config_effect: 0,
                        kind: crate::engine::manager::hp::HpHealKind::Bloodlust,
                    }));
                }
            }
        }
        for (_, additional, uses_extra_lane, origin) in &additional {
            if additional.requires_assassination && !assassination.assassinate {
                continue;
            }
            let rate =
                additional.rate(additional_main_target == Some(target_uid), *uses_extra_lane);
            let command = if additional.formula
                == crate::engine::damage::DamageFormula::ResolvedHitProportionalAdditional
            {
                let additional_is_crit = determinism.roll_additional_crit(
                    skill_id,
                    source_uid,
                    additional.credited_source_uid,
                    target_uid,
                    damage::crit_chance_with_attack_attributes(
                        additional.credited_source_uid,
                        target_uid,
                        pool,
                        managers,
                        &attack_plan.attack_attributes,
                    ),
                );
                let proportional_main = if additional_is_crit == is_crit {
                    resolved_main_damage
                } else {
                    damage::resolve_attack_command_with_precision(
                        &AttackPlan {
                            is_crit: additional_is_crit,
                            ..attack_plan.clone()
                        },
                        damage_runtime,
                        main_origin,
                    )
                    .and_then(|resolved| match resolved.command {
                        HpCommand::Damage(damage) => {
                            Some((damage, resolved.fraction, resolved.base_rate))
                        }
                        _ => None,
                    })
                };
                proportional_main.and_then(|(main, main_fraction, main_rate)| {
                    damage::resolve_proportional_additional_damage_command(
                        damage::ProportionalAdditionalDamageRequest {
                            main,
                            main_fraction: Some(main_fraction),
                            rate,
                            main_rate,
                            credited_source_uid: additional.credited_source_uid,
                            force_career_restraint: target_modifiers.force_career_restraint,
                            assassinate: assassination.assassinate,
                            origin: *origin,
                        },
                        damage_runtime,
                    )
                })
            } else {
                let (mut additional_attributes, attack_bonus) = LinkedDamagePlan::attack_inputs(
                    &linked_attack_attributes,
                    &shared_linked_attack_attributes,
                    linked_modifiers.caster_attack_bonus,
                    linked_modifiers.caster_penetration,
                    action_owner_uid,
                    source_uid,
                    additional.credited_source_uid,
                );
                let additional_damage_type =
                    crate::engine::skill::buff_act::emitter_damage_type::source_type(
                        additional.credited_source_uid,
                        pool,
                        managers,
                    );
                additional_attributes.extend(
                    crate::engine::skill::buff_act::incoming_target_attack_attributes(
                        managers,
                        target_uid,
                        additional_damage_type,
                        is_big_skill,
                    ),
                );
                let additional_is_crit = determinism.roll_additional_crit(
                    skill_id,
                    source_uid,
                    additional.credited_source_uid,
                    target_uid,
                    damage::crit_chance_with_attack_attributes(
                        additional.credited_source_uid,
                        target_uid,
                        pool,
                        managers,
                        &additional_attributes,
                    ),
                );
                if assassination.triggered_by_target {
                    let linked_assassination =
                        crate::engine::skill::buff_act::assassination::target_modifier(
                            managers,
                            additional.credited_source_uid,
                            target_uid,
                            false,
                            execution.assassination_marks_at_action_start.as_deref(),
                            execution
                                .assassination_rate_marks_at_action_start
                                .as_deref(),
                        );
                    if linked_assassination.final_damage_bonus != 0 {
                        additional_attributes.push((
                            crate::engine::entity::attr::AttrId::FinalDmgBonus,
                            linked_assassination.final_damage_bonus,
                        ));
                    }
                }
                let linked_crit_conversion_rate = linked_modifiers.critical_conversion_rate()
                    + crate::engine::skill::buff_act::crit_rate_alter2::owner_conversion_rate(
                        additional.credited_source_uid,
                        &managers.buff,
                        &managers.hp,
                    )
                    + crate::engine::skill::buff_act::crit_rate_alter_by_other_buff::owner_conversion_rate(
                        additional.credited_source_uid,
                        &managers.buff,
                        &managers.hp,
                    );
                let linked_excess_crit = damage::excess_crit_rate(
                    additional.credited_source_uid,
                    target_uid,
                    pool,
                    managers,
                    &additional_attributes,
                );
                let (linked_converted, linked_critical_multiplier_remainder) =
                    split_excess_crit_conversion(linked_excess_crit, linked_crit_conversion_rate);
                if linked_converted != 0 {
                    additional_attributes.push((
                        crate::engine::entity::attr::AttrId::CriticalDmg,
                        linked_converted,
                    ));
                }
                damage::resolve_additional_damage_command(
                    damage::DamageRequest {
                        source_uid: additional.credited_source_uid,
                        action_owner_uid,
                        target_uid,
                        skill_id,
                        rate,
                        rate_terms: &linked_rate_terms,
                        // The credited source owns base ATK/crit and persistent buffs. The linked
                        // hit inherits the triggering attack's regular damage lane, but not its
                        // incantation/ultimate-specific might lane.
                        attack_attributes: &additional_attributes,
                        attack_bonus,
                        career_ratio_bonus: linked_modifiers.career_ratio_bonus,
                        attack_career: linked_modifiers.attack_career,
                        additional_attack_career: linked_modifiers.additional_attack_career,
                        force_career_restraint: linked_modifiers.force_career_restraint,
                        critical_multiplier_remainder: linked_critical_multiplier_remainder,
                        is_conduit: false,
                        is_crit: additional_is_crit,
                        extra_skill_kind: execution.context.extra_skill_kind,
                        performs_extra_action: extra_action,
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
                    additional.formula,
                    additional.attack_replacement(managers),
                    additional.credited_source_uid,
                    assassination.triggered_by_target,
                    *origin,
                )
            };
            if let Some(mut command) = command {
                if let HpCommand::Damage(damage) = &mut command {
                    damage.ignore_riposte = target_modifiers.ignore_riposte;
                }
                additional_damage_commands.push(LinkedHit {
                    target_uid,
                    commands: crate::engine::skill::buff_act::absorb_hurt::route(
                        managers, pool, command,
                    ),
                });
            }
        }
    }
    let mut ordered_additional_damage = Vec::new();
    for target_uid in additional_target_order {
        while let Some(index) = additional_damage_commands
            .iter()
            .position(|hit| hit.target_uid == target_uid)
        {
            ordered_additional_damage.push(additional_damage_commands.remove(index));
        }
    }
    if execution.planned_crits.is_none() {
        execution.record_crits(crit_count);
    }
    let after_damage = rend
        .as_ref()
        .map(|rend| rend.after_damage_rule_ops())
        .unwrap_or_default();
    Ok(DamageOps {
        buff_act_frame_owner: rend.as_ref().and_then(|rend| rend.frame_owner()),
        before_damage: rend
            .as_ref()
            .map(|rend| rend.before_damage_rule_ops())
            .unwrap_or_default(),
        damage: damage_commands,
        additional_damage: ordered_additional_damage,
        after_damage,
        main_target,
        avoided,
    })
}

struct DamageTargeting<'a> {
    managers: &'a BattleManagers,
    pool: &'a TargetPool,
    catalog: &'a SkillEffectCatalog,
}

fn damage_targets(
    invocation: &SkillInvocation,
    battle: DamageTargeting<'_>,

    effect_skill_id: i32,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
    rend: Option<&crate::engine::skill::buff_act::emitter_rend_target::EmitterRendPlan>,
) -> (Vec<i64>, usize, usize) {
    let DamageTargeting {
        managers,
        pool,
        catalog,
    } = battle;
    let source_uid = invocation.plan.source_uid;
    let skill_id = invocation.plan.skill_id;
    let request = catalog.logic_request(effect_skill_id);
    if let Some(rend) = rend {
        let targets = rend.targets();
        let base_count = targets.len();
        execution.configured_targets = Some(targets.clone());
        return (targets, base_count, 0);
    }
    let mut targets = if execution.modifiers.redirected_damage_targets.is_empty() {
        execution.configured_targets.clone().unwrap_or_else(|| {
            TargetResolver::resolve_action_targets(
                request,
                skill_id,
                source_uid,
                pool,
                determinism,
                Some(managers),
                execution.context,
            )
        })
    } else {
        execution.modifiers.redirected_damage_targets.clone()
    };
    let base_count = catalog
        .target_limit(effect_skill_id)
        .max(managers.catalog().target_count(request.code).max(0) as usize)
        .max(1);
    let behavior_extra_count = execution.context.additional_skill_target_count.max(0) as usize;
    let extra_count =
        behavior_extra_count + execution.context.extra_damage_target_count.max(0) as usize;
    if extra_count > 0 {
        let total = base_count + extra_count;
        let extras = pool
            .enemies(source_uid, false)
            .iter()
            .map(|target| target.uid)
            .filter(|uid| !targets.contains(uid))
            .take(total.saturating_sub(targets.len()))
            .collect::<Vec<_>>();
        targets.extend(extras);
        targets.truncate(total);
    }
    execution.configured_targets = Some(targets.clone());
    (targets, base_count, behavior_extra_count)
}

pub(super) fn plan_crits(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    effect_skill_id: i32,
    determinism: &mut RoundDeterminism,
    execution: &mut SkillExecution,
) {
    let source_uid = invocation.plan.source_uid;
    let skill_id = invocation.plan.skill_id;
    let rend = crate::engine::skill::buff_act::emitter_rend_target::resolve(
        managers,
        pool,
        source_uid,
        execution.context.emitter_attack_index,
        execution.context.emitter_attack_max,
    );
    let (targets, _, _) = damage_targets(
        invocation,
        DamageTargeting {
            managers,
            pool,
            catalog,
        },
        effect_skill_id,
        determinism,
        execution,
        rend.as_ref(),
    );
    let extra_action = performs_extra_action(invocation, execution);
    let source_damage_type = crate::engine::skill::buff_act::emitter_damage_type::source_type(
        source_uid, pool, managers,
    );
    let is_big_skill = catalog.is_big_skill(skill_id);
    let planned = targets
        .into_iter()
        .map(|target_uid| {
            let mut attack_attributes = execution.modifiers.attack_attributes.clone();
            attack_attributes.extend(
                crate::engine::skill::buff_act::ultimate_attribute::attributes(
                    managers,
                    source_uid,
                    is_big_skill,
                ),
            );
            attack_attributes.extend(
                crate::engine::skill::buff_act::incoming_target_attack_attributes(
                    managers,
                    target_uid,
                    source_damage_type,
                    is_big_skill,
                ),
            );
            let is_crit = determinism.roll_hidden_crit(
                skill_id,
                source_uid,
                target_uid,
                planned_crit_chance(
                    source_uid,
                    target_uid,
                    managers,
                    pool,
                    execution,
                    extra_action,
                    &attack_attributes,
                ),
            );
            (target_uid, is_crit)
        })
        .collect::<Vec<_>>();
    execution.record_crits(planned.iter().filter(|(_, is_crit)| *is_crit).count() as i32);
    execution.planned_crits = Some(planned);
}

pub(super) fn forces_critical(
    invocation: &SkillInvocation,
    managers: &BattleManagers,
    execution: &SkillExecution,
) -> bool {
    crate::engine::skill::buff_act::must_crit_and_fix_temp_attr::active_forces_critical(
        invocation.plan.source_uid,
        managers,
        performs_extra_action(invocation, execution),
    )
}

fn planned_crit_chance(
    source_uid: i64,
    target_uid: i64,
    managers: &BattleManagers,
    pool: &TargetPool,
    execution: &SkillExecution,
    extra_action: bool,
    attack_attributes: &[(crate::engine::entity::attr::AttrId, i32)],
) -> i32 {
    if execution.modifiers.force_critical
        || crate::engine::skill::buff_act::must_crit_and_fix_temp_attr::active_forces_critical(
            source_uid,
            managers,
            extra_action,
        )
    {
        return 1000;
    }
    damage::crit_chance_with_attack_attributes(
        source_uid,
        target_uid,
        pool,
        managers,
        attack_attributes,
    )
}
