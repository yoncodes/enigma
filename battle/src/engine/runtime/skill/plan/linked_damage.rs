use super::*;

pub(super) fn performs_extra_action(
    invocation: &SkillInvocation,
    execution: &SkillExecution,
) -> bool {
    crate::engine::skill::action::performs_extra_action(
        invocation.card_index,
        invocation.mode,
        execution.context.extra_skill_kind,
    )
}

pub(super) fn additional_damage_main_target(
    invocation: &SkillInvocation,
    target_order: &[i64],
) -> Option<i64> {
    match invocation.target {
        SkillTarget::Explicit(target_uid) => Some(target_uid),
        _ => target_order.first().copied(),
    }
}

impl LinkedDamagePlan {
    pub(super) fn is_resolved_hit_derived(&self) -> bool {
        self.spec.formula == crate::engine::damage::DamageFormula::ResolvedHitProportionalAdditional
    }

    pub(super) fn for_execution(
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
                    .map(|(feature, mut spec)| {
                        if !modifier.bound_buff {
                            spec.remove_buff_id = 0;
                        }
                        Self {
                            feature,
                            spec,
                            uses_extra_lane: spec.uses_extra_lane(managers, extra_action),
                        }
                    })
                }),
        );
        planned.extend(execution.activated_additional_damage.iter().cloned());
        planned
    }
}

impl LinkedDamagePlan {
    pub(in super::super) fn attack_inputs(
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

    pub(in super::super) fn activations(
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
