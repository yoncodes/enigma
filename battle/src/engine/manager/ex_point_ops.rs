use super::*;

impl BattleManagers {
    pub(crate) fn execute_ex_point_rolled(
        &mut self,
        command: ex_point::ExPointCommand,
        determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    ) -> Result<ex_point::ExPointChanges, ex_point::ExPointCommandError> {
        let reduction_allowed = match command {
            ex_point::ExPointCommand::Reduce(change) => self
                .holds_common_ex_point(change.target_uid)
                && !self.buff.has_buff_act_kind(
                    change.target_uid,
                    crate::engine::skill::buff_act::registry::BuffActKind::MoxieReductionImmunity,
                ),
            _ => true,
        };
        let resisted = match command {
            ex_point::ExPointCommand::Reduce(change) if reduction_allowed => {
                let resistance_id = crate::engine::entity::attr::AttrId::MoxieDownResistance;
                let base = self
                    .entity
                    .model_id(change.target_uid)
                    .and_then(|model_id| self.catalog().monster_resistances(model_id))
                    .map(|resistance| resistance.del_ex_point)
                    .unwrap_or_default();
                let chance = base.saturating_add(
                    self.persistent_attribute_delta(change.target_uid, resistance_id),
                );
                chance >= 1000
                    || (chance > 0
                        && determinism.roll_moxie_reduction_resistance(
                            change.origin.key.opcode,
                            change.source_uid,
                            change.target_uid,
                            chance,
                        ))
            }
            _ => false,
        };
        self.execute_ex_point(command, resisted)
    }

    pub(crate) fn execute_lowest_ex_point(
        &mut self,
        command: ex_point::LowestExPointChange,
    ) -> Result<Option<ex_point::ExPointChanges>, ex_point::ExPointCommandError> {
        if command.source_uid == 0 || command.delta <= 0 {
            return Err(ex_point::ExPointCommandError::InvalidCommand);
        }
        let Some(target_uid) = command
            .candidates
            .iter()
            .copied()
            .filter(|(uid, _)| {
                self.hp.current(*uid) > 0
                    && ex_point::ExPointKind::from_wire(self.ex_point.kind(*uid))
                        == ex_point::ExPointKind::Common
            })
            .min_by_key(|(uid, position)| (self.ex_point.get(*uid), *position, *uid))
            .map(|(uid, _)| uid)
        else {
            return Ok(None);
        };
        self.execute_ex_point(
            ex_point::ExPointCommand::Change(ex_point::ExPointChange {
                origin: command.origin,
                source_uid: command.source_uid,
                target_uid,
                delta: command.delta,
                config_effect: command.config_effect,
                effect_type: command.effect_type,
            }),
            false,
        )
        .map(Some)
    }

    pub(crate) fn execute_ex_point(
        &mut self,
        command: ex_point::ExPointCommand,
        resisted: bool,
    ) -> Result<ex_point::ExPointChanges, ex_point::ExPointCommandError> {
        if let ex_point::ExPointCommand::Reduce(change) = command
            && (change.target_uid == 0 || change.delta >= 0)
        {
            return Err(ex_point::ExPointCommandError::InvalidCommand);
        }
        if let ex_point::ExPointCommand::Reduce(change) = command
            && resisted
        {
            return Ok(ex_point::ExPointChanges::Resisted {
                target_uid: change.target_uid,
                resistance_id: crate::engine::entity::attr::AttrId::MoxieDownResistance.id(),
            });
        }
        // Hostile Moxie reduction and theft only reach Common Moxie holders.
        let reduction_needs_common = matches!(
            command,
            ex_point::ExPointCommand::Reduce(_) | ex_point::ExPointCommand::Transfer(_)
        );
        let command = match command {
            ex_point::ExPointCommand::Change(mut change) if change.delta > 0 => {
                if let Some(source_uid) = self.buff.buff_act_source_uid(
                    change.target_uid,
                    crate::engine::skill::buff_act::registry::BuffActKind::TransferAddExPoint,
                ) {
                    change.target_uid = source_uid;
                }
                ex_point::ExPointCommand::Change(change)
            }
            ex_point::ExPointCommand::Transfer(mut transfer) => {
                if let Some(target_uid) = self.buff.buff_act_source_uid(
                    transfer.to_uid,
                    crate::engine::skill::buff_act::registry::BuffActKind::TransferAddExPoint,
                ) {
                    transfer.to_uid = target_uid;
                }
                ex_point::ExPointCommand::Transfer(transfer)
            }
            ex_point::ExPointCommand::Reduce(change) => ex_point::ExPointCommand::Change(change),
            command => command,
        };
        let (gain_target_uid, reduction_target_uid) = match command {
            ex_point::ExPointCommand::Change(change) if change.delta > 0 => {
                (Some(change.target_uid), None)
            }
            ex_point::ExPointCommand::Change(change) => (None, Some(change.target_uid)),
            ex_point::ExPointCommand::Reduce(change) => (None, Some(change.target_uid)),
            ex_point::ExPointCommand::Spend(_) => (None, None),
            ex_point::ExPointCommand::Set(change) => {
                (Some(change.target_uid), Some(change.target_uid))
            }
            ex_point::ExPointCommand::Transfer(transfer) => {
                (Some(transfer.to_uid), Some(transfer.from_uid))
            }
            ex_point::ExPointCommand::ChangeMax(_)
            | ex_point::ExPointCommand::ConfigureSynchronization(_)
            | ex_point::ExPointCommand::RestartSynchronization(_)
            | ex_point::ExPointCommand::CompleteSynchronization(_)
            | ex_point::ExPointCommand::RecordSynchronizationAction(_)
            | ex_point::ExPointCommand::RecordSynchronizationDamage(_)
            | ex_point::ExPointCommand::PublishSynchronizationHit(_) => (None, None),
        };
        let gain_allowed =
            gain_target_uid.is_none_or(|target_uid| !self.moxie_gain_blocked(target_uid));
        let reduction_allowed = reduction_target_uid.is_none_or(|target_uid| {
            (!reduction_needs_common || self.holds_common_ex_point(target_uid))
                && !self.buff.has_buff_act_kind(
                    target_uid,
                    crate::engine::skill::buff_act::registry::BuffActKind::MoxieReductionImmunity,
                )
        });
        self.ex_point
            .execute_command(command, gain_allowed, reduction_allowed)
    }

    fn holds_common_ex_point(&self, uid: i64) -> bool {
        ex_point::ExPointKind::from_wire(self.ex_point.kind(uid)) == ex_point::ExPointKind::Common
    }

    pub(crate) fn moxie_gain_blocked(&self, target_uid: i64) -> bool {
        self.ex_point.kind(target_uid) != ex_point::ExPointKind::DevicePower.as_wire()
            && self.buff.has_buff_act_kind(
                target_uid,
                crate::engine::skill::buff_act::registry::BuffActKind::ExPointCantAdd,
            )
    }

    pub(crate) fn execute_eureka(
        &mut self,
        command: EurekaCommand,
    ) -> Result<eureka::EurekaChanges, eureka::EurekaCommandError> {
        let change = match command {
            EurekaCommand::Change(change) => change,
            EurekaCommand::ChangeByProgress {
                mut change,
                progress,
            } => {
                let repeats = self.advance_rule_progress(
                    progress.owner_uid,
                    0,
                    progress.key,
                    progress.threshold,
                    progress.amount,
                );
                if repeats == 0 {
                    return Ok(eureka::EurekaChanges::Unchanged {
                        origin: change.origin,
                    });
                }
                change.delta = change.delta.saturating_mul(repeats);
                change
            }
            command => return self.eureka.execute_command(command),
        };
        if change.delta > 0
            && self
                .buff
                .blocks_power_gain(change.target_uid, change.power_id)
        {
            return Ok(eureka::EurekaChanges::Unchanged {
                origin: change.origin,
            });
        }
        if change.power_id == eureka::EUREKA_RESOURCE_ID
            && change.delta < 0
            && self.buff.has_buff_act_kind(
                change.target_uid,
                crate::engine::skill::buff_act::registry::BuffActKind::PowerCantDecr,
            )
        {
            return Ok(eureka::EurekaChanges::Unchanged {
                origin: change.origin,
            });
        }
        self.eureka.execute_command(EurekaCommand::Change(change))
    }
}
