use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType};

use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        buff::{BuffCommand, BuffConsume, BuffMarkerResult, BuffSelector, DepletedBuff},
        qte::QteCommand,
    },
    packet::{effect::EffectPacket, step::StepPacket},
    round::{
        outcome::{battle_ended, defenders_defeated},
        state::continuation_round_shell,
    },
    skill::{
        action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillTarget},
        behavior, buff_act,
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        target::{TargetContext, TargetPool},
    },
};

use super::{BattleRuntime, change, drain, project_result, record};

const QTE_RUNTIME_KEY: DefinitionKey = DefinitionKey::new(0, "QteRound");

fn runtime_origin() -> CommandOrigin {
    CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: QTE_RUNTIME_KEY,
    }
}

fn push_qte_steps(steps: &mut Vec<FightStep>, change: &crate::engine::manager::qte::QteChange) {
    for effect in EffectPacket::qte_effect(change) {
        steps.push(StepPacket::qte_round_change(effect));
    }
}

fn sum_defender_damage(frames: &[record::SemanticFrame], pool: &TargetPool) -> i32 {
    let mut total = 0_i32;
    for frame in frames {
        for item in &frame.items {
            match item {
                record::FrameItem::Change(change) => {
                    if let change::BattleChange::Hp(hp) = change.as_ref()
                        && pool.team_type(hp.target_uid) == Some(2)
                        && let Some(damage) = &hp.damage
                    {
                        total = total.saturating_add(damage.amount.max(0));
                    }
                }
                record::FrameItem::Child(child) => {
                    total = total
                        .saturating_add(sum_defender_damage(std::slice::from_ref(child), pool));
                }
                record::FrameItem::Cue(_) => {}
            }
        }
    }
    total
}

impl BattleRuntime {
    pub fn enter_qte_round(&mut self) -> Result<FightRound, String> {
        let mut next = self.clone();
        let round = next.enter_qte_round_inner()?;
        *self = next;
        Ok(round)
    }

    pub fn use_qte_skill(&mut self, from_id: i64, to_id: i64) -> Result<FightRound, String> {
        let mut next = self.clone();
        let round = next.use_qte_skill_inner(from_id, to_id)?;
        *self = next;
        Ok(round)
    }

    fn enter_qte_round_inner(&mut self) -> Result<FightRound, String> {
        let catalog_data = self
            .catalog_data
            .ok_or_else(|| "battle runtime was not constructed with a catalog".to_owned())?;
        if self.round_state.is_finish {
            return Err("battle has already finished".to_owned());
        }
        if !self.managers.qte.can_enter_round(1) {
            return Err("attacker QTE threshold has not been reached".to_owned());
        }

        let enter_change = self
            .managers
            .qte
            .execute(QteCommand::EnterRound {
                origin: runtime_origin(),
                team_type: 1,
            })
            .map_err(|error| format!("enter QTE round failed: {error:?}"))?;

        let pool = TargetPool::from_fight_with_catalog(catalog_data, &self.fight)
            .runtime_view(&self.managers);
        let event_result = drain::run_event(
            &mut self.managers,
            &pool,
            &self.catalog,
            &mut self.determinism,
            TargetContext {
                battle_id: self.fight.battle_id.unwrap_or_default(),
                current_round: self.round_state.cur_round,
                ..Default::default()
            },
            BattleEvent::QteRoundEnter { team_type: 1 },
        )
        .map_err(|error| format!("QTE enter event drain failed: {error:?}"))?;
        let mut steps = project_result(event_result, self.wire)?;
        if let Some(change) = enter_change.as_ref() {
            push_qte_steps(&mut steps, change);
        }

        Ok(self.finalize_qte_round(steps, false))
    }

    fn use_qte_skill_inner(&mut self, from_id: i64, to_id: i64) -> Result<FightRound, String> {
        let catalog_data = self
            .catalog_data
            .ok_or_else(|| "battle runtime was not constructed with a catalog".to_owned())?;
        if self.round_state.is_finish {
            return Err("battle has already finished".to_owned());
        }
        let status = self.managers.qte.status(1);
        if status != 1 && status != 2 {
            return Err(format!("QTE round is not active (status={status})"));
        }
        if !self
            .managers
            .entity
            .alive_combatants(1, &self.managers.hp)
            .contains(&from_id)
        {
            return Err(format!("attacker {from_id} is not an alive combatant"));
        }
        let group_id = self
            .managers
            .entity
            .qte_skill_group(from_id)
            .ok_or_else(|| format!("entity {from_id} has no QTE skill group"))?;
        let group = catalog_data
            .qte_skill_group(group_id)
            .ok_or_else(|| format!("missing fight_qte_skillgroup {group_id}"))?;

        let base_skill_id = if status == 1 {
            group.active_id
        } else {
            group.end_id
        };
        if base_skill_id <= 0 {
            return Err(format!(
                "entity {from_id} has no QTE skill for status {status}"
            ));
        }

        let pool = TargetPool::from_fight_with_catalog(catalog_data, &self.fight)
            .runtime_view(&self.managers);
        let battle_id = self.fight.battle_id.unwrap_or_default();
        let current_round = self.round_state.cur_round;
        let skill_id = if status == 1 {
            behavior::qte::resolve_replaced_skill(
                &self.managers,
                &pool,
                &self.catalog,
                from_id,
                base_skill_id,
                TargetContext {
                    battle_id,
                    current_round,
                    runtime_target_uid: from_id,
                    ..Default::default()
                },
            )
        } else {
            base_skill_id
        };

        let mut steps = Vec::new();
        if status == 1
            && let Some((energy_type, count)) = catalog_data.qte_power_cost(skill_id)
        {
            if let Some(free) = buff_act::qte_cost_modify::free_cast_buff(&self.managers, from_id) {
                let consume_result = drain::run(
                    &mut self.managers,
                    &pool,
                    &self.catalog,
                    &mut self.determinism,
                    TargetContext {
                        battle_id,
                        current_round,
                        runtime_target_uid: from_id,
                        ..Default::default()
                    },
                    [
                        RuleOp::BuffFeatureMarker(BuffMarkerResult::new(
                            from_id,
                            EffectType::None as i32,
                            free.buff_id,
                            1176,
                        )),
                        RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
                            origin: free.origin,
                            target_uid: from_id,
                            selector: BuffSelector::Uid(free.buff_uid),
                            amount: 1,
                            depleted: DepletedBuff::Remove,
                        }))),
                    ],
                )
                .map_err(|error| format!("QTE free-cast consume failed: {error:?}"))?;
                steps.extend(project_result(consume_result, self.wire)?);
            } else {
                let spend_change = self
                    .managers
                    .qte
                    .execute(QteCommand::SpendEnergy {
                        origin: runtime_origin(),
                        team_type: 1,
                        energy_type,
                        count,
                    })
                    .map_err(|error| format!("QTE spend energy failed: {error:?}"))?;
                if let Some(change) = spend_change.as_ref() {
                    push_qte_steps(&mut steps, change);
                }
            }
        }

        let explicit_target =
            (to_id != 0 && pool.entity(to_id).is_some() && self.managers.hp.current(to_id) > 0)
                .then_some(to_id);
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: from_id,
            skill_id,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = match explicit_target {
            Some(uid) => SkillTarget::Explicit(uid),
            None => SkillTarget::default(),
        };

        let skill_pool = TargetPool::from_fight_with_catalog(catalog_data, &self.fight)
            .runtime_view(&self.managers);
        let skill_result = drain::run_skill(
            &mut self.managers,
            &skill_pool,
            &self.catalog,
            &mut self.determinism,
            TargetContext {
                battle_id,
                current_round,
                runtime_target_uid: explicit_target.unwrap_or(from_id),
                ..Default::default()
            },
            invocation,
            Default::default(),
        )
        .map_err(|error| format!("QTE skill execution failed: {error:?}"))?;

        let dealt_damage = sum_defender_damage(&skill_result.frames, &skill_pool);
        steps.extend(project_result(skill_result, self.wire)?);

        if status == 1 {
            self.managers.qte.increment_action_count(1);
        }
        self.managers.entity.increment_qte_skill_use_count(from_id);

        if dealt_damage > 0
            && let Some(hurt_change) = self
                .managers
                .qte
                .execute(QteCommand::RecordDamage {
                    origin: runtime_origin(),
                    team_type: 1,
                    delta: dealt_damage,
                })
                .map_err(|error| format!("QTE record damage failed: {error:?}"))?
        {
            push_qte_steps(&mut steps, &hurt_change);
        }

        let preserve_total_hurt = true;
        let post_pool = TargetPool::from_fight_with_catalog(catalog_data, &self.fight)
            .runtime_view(&self.managers);
        let defenders_wiped = defenders_defeated(&post_pool, &self.managers);
        if defenders_wiped && battle_ended(&self.fight, &post_pool, &self.managers) {
            self.round_state.is_finish = true;
        }

        let any_active_affordable = status == 1
            && !defenders_wiped
            && self.any_ally_can_cast_active(catalog_data, &post_pool, battle_id, current_round);
        let any_end = !defenders_wiped && self.any_ally_has_end(catalog_data);

        if status == 2 || defenders_wiped || (!any_active_affordable && !any_end) {
            let exit_result = drain::run_event(
                &mut self.managers,
                &post_pool,
                &self.catalog,
                &mut self.determinism,
                TargetContext {
                    battle_id,
                    current_round,
                    ..Default::default()
                },
                BattleEvent::QteRoundExit { team_type: 1 },
            )
            .map_err(|error| format!("QTE exit event drain failed: {error:?}"))?;
            steps.extend(project_result(exit_result, self.wire)?);

            let total_before_exit = self.managers.qte.total_hurt(1);
            if let Some(exit_change) = self
                .managers
                .qte
                .execute(QteCommand::ExitRound {
                    origin: runtime_origin(),
                    team_type: 1,
                })
                .map_err(|error| format!("QTE exit failed: {error:?}"))?
            {
                push_qte_steps(&mut steps, &exit_change);
            }
            let mut round = self.finalize_qte_round(steps, false);
            if preserve_total_hurt {
                round.qte_total_hurt = Some(total_before_exit);
            }
            self.round = Some(round.clone());
            return Ok(round);
        }

        if status == 1
            && !any_active_affordable
            && any_end
            && let Some(finisher_change) = self
                .managers
                .qte
                .execute(QteCommand::EnterFinisher {
                    origin: runtime_origin(),
                    team_type: 1,
                })
                .map_err(|error| format!("QTE finisher transition failed: {error:?}"))?
        {
            push_qte_steps(&mut steps, &finisher_change);
        }

        Ok(self.finalize_qte_round(steps, true))
    }

    fn any_ally_can_cast_active(
        &self,
        catalog_data: crate::catalog::BattleCatalog,
        pool: &TargetPool,
        battle_id: i32,
        current_round: i32,
    ) -> bool {
        self.managers
            .entity
            .alive_combatants(1, &self.managers.hp)
            .into_iter()
            .any(|uid| {
                let Some(group_id) = self.managers.entity.qte_skill_group(uid) else {
                    return false;
                };
                let Some(group) = catalog_data.qte_skill_group(group_id) else {
                    return false;
                };
                if group.active_id <= 0 {
                    return false;
                }
                let skill_id = behavior::qte::resolve_replaced_skill(
                    &self.managers,
                    pool,
                    &self.catalog,
                    uid,
                    group.active_id,
                    TargetContext {
                        battle_id,
                        current_round,
                        runtime_target_uid: uid,
                        ..Default::default()
                    },
                );
                let Some((energy_type, count)) = catalog_data.qte_power_cost(skill_id) else {
                    return true;
                };
                self.managers.qte.has_pips(1, energy_type, count as usize)
                    || buff_act::qte_cost_modify::free_cast_buff(&self.managers, uid).is_some()
            })
    }

    fn any_ally_has_end(&self, catalog_data: crate::catalog::BattleCatalog) -> bool {
        self.managers
            .entity
            .alive_combatants(1, &self.managers.hp)
            .into_iter()
            .any(|uid| {
                self.managers
                    .entity
                    .qte_skill_group(uid)
                    .and_then(|group_id| catalog_data.qte_skill_group(group_id))
                    .is_some_and(|group| group.end_id > 0)
            })
    }

    fn finalize_qte_round(&mut self, steps: Vec<FightStep>, include_qte_hurt: bool) -> FightRound {
        self.managers.sync_entities(&mut self.fight);
        let mut round = continuation_round_shell(
            &self.fight,
            &self.round_state,
            self.managers.card.ai_queue(),
            self.managers.player.power(),
        );
        round.ex_point_info = self.managers.ex_point_info(&self.fight);
        let hero_sp_attributes = self
            .managers
            .hero_sp_attributes(&self.fight, self.wire.schema);
        if hero_sp_attributes != self.round_state.hero_sp_attributes {
            self.round_state.hero_sp_attributes = hero_sp_attributes.clone();
            round.hero_sp_attributes = hero_sp_attributes;
        } else {
            round.hero_sp_attributes.clear();
        }
        round.fight_step = steps;
        round.qte_total_hurt = Some(if include_qte_hurt {
            self.managers.qte.total_hurt(1)
        } else {
            0
        });
        if self.round_state.is_finish {
            round.is_finish = Some(true);
        }
        self.round = Some(round.clone());
        round
    }
}

#[cfg(test)]
mod tests;
