use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::{
            BuffChanges, BuffCommand, BuffCommandError, BuffGrant, BuffManager, BuffMarkerResult,
            BuffPlan, BuffPolicy, BuffRefreshDuration, BuffRemove, BuffRemoveSelector,
            BuffSetState, BuffShieldRemoveResult,
        },
        hp::{
            HpChange, HpChanges, HpCommand, HpCommandError, ShieldChange, ShieldGrant,
            TeamSharedShieldGain,
        },
    },
    skill::buff_act::registry::BuffActKind,
    skill::rule::CommandOrigin,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldScope {
    Entity,
    TeamShared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldCarrierUid {
    Definition,
    Child,
    SharedChild,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldCarrierDuration {
    AuthoredGrant,
    Refresh,
    Preserve,
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldCap {
    Attribute { attr: AttrId, rate: i32 },
    Original { rate: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldAttributeOwner {
    Source,
    Recipient,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldCommand {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub buff_id: i32,
    pub attribute_owner: ShieldAttributeOwner,
    pub amount_attr: crate::engine::entity::attr::AttrId,
    pub amount_rate: i32,
    pub multiplier_bonus: Option<(crate::engine::entity::attr::AttrId, i32)>,
    pub cap: ShieldCap,
    pub scope: ShieldScope,
    pub carrier_uid: ShieldCarrierUid,
    pub carrier_duration: ShieldCarrierDuration,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ShieldChanges {
    command: ShieldCommand,
    pub(crate) retired: Option<BuffShieldRemoveResult>,
    pub buff: Option<BuffChanges>,
    pub hp: Option<HpChanges>,
    pub team_shared: Option<TeamSharedShieldGain>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShieldCommandError {
    Buff(BuffCommandError),
    Hp(HpCommandError),
    MissingOriginalCap {
        target_uid: i64,
        carrier_uid: Option<i64>,
    },
}

impl From<BuffCommandError> for ShieldCommandError {
    fn from(value: BuffCommandError) -> Self {
        Self::Buff(value)
    }
}

impl From<HpCommandError> for ShieldCommandError {
    fn from(value: HpCommandError) -> Self {
        Self::Hp(value)
    }
}

struct PlannedBuff {
    plan: BuffPlan,
    expose: bool,
}

struct ShieldPlan {
    command: ShieldCommand,
    retired: Option<BuffShieldRemoveResult>,
    buff: Option<PlannedBuff>,
    hp: Option<HpCommand>,
    team_shared: Option<TeamSharedShieldGain>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ShieldBreak {
    pub(crate) absorption: ShieldChange,
    pub(crate) carrier: BuffChanges,
}

pub(crate) fn execute(
    managers: &mut BattleManagers,
    command: ShieldCommand,
) -> Result<ShieldChanges, ShieldCommandError> {
    let plan = plan(managers, command)?;
    Ok(commit(managers, plan))
}

pub(super) fn plan_break(
    managers: &BattleManagers,
    changes: &HpChanges,
) -> Result<Option<BuffPlan>, HpCommandError> {
    let Some(absorption) = changes.shield_absorbed.filter(|shield| shield.after == 0) else {
        return Ok(None);
    };
    if !changes.hp.as_ref().is_some_and(HpChange::is_loss) {
        return Ok(None);
    }
    managers
        .buff
        .shield_carrier_uid(absorption.target_uid)
        .map(|buff_uid| {
            managers.plan_buff(
                BuffCommand::BreakShield(BuffRemove {
                    origin: changes.origin,
                    target_uid: absorption.target_uid,
                    selector: BuffRemoveSelector::Uid(buff_uid),
                }),
                None,
            )
        })
        .transpose()
        .map_err(|_| HpCommandError::InvalidPersonalShieldState)
}

pub(super) fn commit_break(
    managers: &mut BattleManagers,
    plan: BuffPlan,
    absorption: ShieldChange,
) -> Option<Box<ShieldBreak>> {
    let carrier = managers.commit_buff(plan);
    let removed = carrier.change.removed.iter().any(|removed| {
        removed.target_uid == absorption.target_uid && removed.buff.uid == Some(absorption.buff_uid)
    });
    removed.then(|| {
        Box::new(ShieldBreak {
            absorption,
            carrier,
        })
    })
}

fn plan(
    managers: &BattleManagers,
    command: ShieldCommand,
) -> Result<ShieldPlan, ShieldCommandError> {
    let carrier_uid = managers
        .buff
        .buff_family_carrier_uid(command.target_uid, command.buff_id);
    let (amount_attr, amount_rate) =
        if carrier_uid.is_none() && command.scope == ShieldScope::Entity {
            crate::engine::skill::buff_act::shield::cumulative_attr_rate(
                command.buff_id,
                &managers.buff,
            )
            .unwrap_or((command.amount_attr, command.amount_rate))
        } else {
            (command.amount_attr, command.amount_rate)
        };
    let attribute_uid = match command.attribute_owner {
        ShieldAttributeOwner::Source => command.source_uid,
        ShieldAttributeOwner::Recipient => command.target_uid,
    };
    let basis = managers.origin_attribute(attribute_uid, amount_attr);
    let multiplier_bonus = command
        .multiplier_bonus
        .map(|(attr, rate)| (managers.origin_attribute(attribute_uid, attr), rate));
    let amount = shield_amount(basis, amount_rate, multiplier_bonus);
    if amount == 0
        && amount_rate > 0
        && command.attribute_owner == ShieldAttributeOwner::Recipient
        && command.target_uid != 0
        && managers.hp.max(command.target_uid) > 0
    {
        return Ok(ShieldPlan {
            command,
            retired: None,
            buff: None,
            hp: None,
            team_shared: None,
        });
    }
    let max = match command.cap {
        ShieldCap::Attribute { attr, rate } => {
            managers
                .origin_attribute(attribute_uid, attr)
                .saturating_mul(rate)
                / 1000
        }
        ShieldCap::Original { rate } => {
            let current = managers.hp.shield(command.target_uid);
            match carrier_uid {
                None if current == 0 => amount,
                _ => {
                    let original = carrier_uid
                        .and_then(|uid| managers.hp.original_shield_cap(command.target_uid, uid))
                        .ok_or(ShieldCommandError::MissingOriginalCap {
                            target_uid: command.target_uid,
                            carrier_uid,
                        })?;
                    shield_amount(original, rate, None).max(current)
                }
            }
        }
    };

    match command.scope {
        ShieldScope::Entity => {
            let replace = command.carrier_duration == ShieldCarrierDuration::Replace
                || (command.carrier_duration == ShieldCarrierDuration::AuthoredGrant
                    && managers.hp.shield(command.target_uid) <= max
                    && carrier_uid.is_some_and(|carrier_uid| {
                        managers.buff.is_own_authored_shield(
                            command.target_uid,
                            command.source_uid,
                            carrier_uid,
                            command.buff_id,
                        )
                    }));
            let mut discarded_weaker = false;
            let buff = match (carrier_uid, command.carrier_duration) {
                (uid, _) if replace || uid.is_none() => Some(PlannedBuff {
                    plan: plan_carrier(managers, command)?,
                    expose: true,
                }),
                (
                    Some(buff_uid),
                    ShieldCarrierDuration::AuthoredGrant | ShieldCarrierDuration::Refresh,
                ) => {
                    let carrier = managers.buff.snapshot(command.target_uid, buff_uid).ok_or(
                        ShieldCommandError::Buff(BuffCommandError::InvalidDurationChange),
                    )?;
                    let current_duration = carrier.duration.ok_or(ShieldCommandError::Buff(
                        BuffCommandError::InvalidDurationChange,
                    ))?;
                    let configured_duration = BuffPolicy::try_for_buff_id(command.buff_id)
                        .map_err(BuffCommandError::InvalidPolicy)?
                        .lifetime
                        .duration;
                    if carrier.buff_id == Some(command.buff_id)
                        && current_duration > 0
                        && configured_duration > 0
                    {
                        Some(PlannedBuff {
                            plan: managers.plan_buff(
                                BuffCommand::RefreshDuration(BuffRefreshDuration {
                                    origin: command.origin,
                                    target_uid: command.target_uid,
                                    buff_uid,
                                    minimum_duration: configured_duration,
                                }),
                                None,
                            )?,
                            expose: true,
                        })
                    } else if command.carrier_duration == ShieldCarrierDuration::AuthoredGrant
                        && carrier.buff_id != Some(command.buff_id)
                        && amount > 0
                        && max > 0
                        && managers.hp.shield(command.target_uid) > max
                    {
                        discarded_weaker = true;
                        Some(PlannedBuff {
                            plan: managers.plan_buff(
                                BuffCommand::DiscardWeaker(BuffGrant {
                                    origin: command.origin,
                                    source_uid: command.source_uid,
                                    target_uid: command.target_uid,
                                    buff_id: command.buff_id,
                                    amount: None,
                                    occurrences: 1,
                                    child_uid_reservations: 0,
                                }),
                                None,
                            )?,
                            expose: false,
                        })
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let new_carrier_uid = buff
                .as_ref()
                .filter(|planned| planned.expose)
                .and_then(|planned| planned.plan.added_buff_uid());
            let accepted = !discarded_weaker
                && (new_carrier_uid.is_some() || (!replace && carrier_uid.is_some()));
            let hp = accepted.then_some(HpCommand::GrantShield(ShieldGrant {
                origin: command.origin,
                source_uid: command.source_uid,
                target_uid: command.target_uid,
                amount,
                max,
                new_carrier_uid,
            }));
            if let Some(hp) = hp {
                managers.hp.validate_command(hp)?;
            }
            let retired = if replace && new_carrier_uid.is_some() {
                buff.as_ref()
                    .and_then(|buff| planned_retirement(managers, command.target_uid, &buff.plan))
            } else {
                None
            };
            Ok(ShieldPlan {
                command,
                retired,
                buff,
                hp,
                team_shared: None,
            })
        }
        ShieldScope::TeamShared => {
            let act_id = configured_act_id(
                &managers.buff,
                command.buff_id,
                BuffActKind::TeamShareShield,
            )
            .ok_or(ShieldCommandError::Buff(BuffCommandError::InvalidSetState))?;
            let max = max.max(0);
            let before = carrier_uid
                .and_then(|buff_uid| managers.buff.snapshot(command.target_uid, buff_uid))
                .and_then(|buff| {
                    buff.act_info
                        .iter()
                        .find(|info| info.act_id == Some(act_id))
                        .and_then(|info| info.param.first())
                        .copied()
                })
                .unwrap_or_default();
            let after = before.saturating_add(amount.max(0)).min(max);
            let (buff, buff_uid) = if let Some(buff_uid) = carrier_uid {
                let mut snapshot = managers
                    .buff
                    .snapshot(command.target_uid, buff_uid)
                    .ok_or(ShieldCommandError::Buff(BuffCommandError::InvalidSetState))?;
                upsert_act_info(&mut snapshot.act_info, act_id, after);
                sort_act_info(&managers.buff, command.buff_id, &mut snapshot.act_info);
                (
                    Some(PlannedBuff {
                        plan: managers.plan_buff(
                            BuffCommand::SetInternalState(BuffSetState {
                                origin: command.origin,
                                target_uid: command.target_uid,
                                buff_uid,
                                ex_info: None,
                                params: None,
                                act_info: Some(snapshot.act_info),
                            }),
                            None,
                        )?,
                        expose: false,
                    }),
                    Some(buff_uid),
                )
            } else {
                let mut plan = plan_carrier(managers, command)?;
                let team_type = managers
                    .buff
                    .team_type(command.target_uid)
                    .ok_or(ShieldCommandError::Buff(BuffCommandError::InvalidSetState))?;
                let buff_uid = plan.initialize_added_act_value(
                    act_id,
                    after,
                    team_type,
                    managers.hp.current(command.target_uid),
                );
                (Some(PlannedBuff { plan, expose: true }), buff_uid)
            };
            let team_shared = buff_uid.map(|buff_uid| TeamSharedShieldGain {
                buff_uid,
                owner_uid: command.target_uid,
                buff_act_id: act_id,
                before,
                added: after - before,
                after,
                max,
            });
            Ok(ShieldPlan {
                command,
                retired: None,
                buff,
                hp: None,
                team_shared,
            })
        }
    }
}

fn shield_amount(basis: i32, rate: i32, multiplier_bonus: Option<(i32, i32)>) -> i32 {
    let rate = i128::from(rate) * 1_000
        + multiplier_bonus.map_or(0, |(multiplier, bonus_rate)| {
            i128::from(multiplier) * i128::from(bonus_rate)
        });
    let amount = i128::from(basis) * rate / 1_000_000;
    amount.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
}

fn plan_carrier(
    managers: &BattleManagers,
    command: ShieldCommand,
) -> Result<BuffPlan, ShieldCommandError> {
    let grant = BuffGrant {
        origin: command.origin,
        source_uid: command.source_uid,
        target_uid: command.target_uid,
        buff_id: command.buff_id,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    };
    Ok(managers.plan_buff(
        match command.carrier_uid {
            ShieldCarrierUid::Child => BuffCommand::GrantUsingChildUid(grant),
            ShieldCarrierUid::SharedChild if managers.buff.uses_shared_uid_lane() => {
                BuffCommand::GrantUsingChildUid(grant)
            }
            ShieldCarrierUid::Definition | ShieldCarrierUid::SharedChild => {
                BuffCommand::Grant(grant)
            }
        },
        None,
    )?)
}

fn commit(managers: &mut BattleManagers, plan: ShieldPlan) -> ShieldChanges {
    if let Some(retired) = &plan.retired {
        managers.hp.set_shield(retired.target_uid, 0);
    }
    let mut buff = plan.buff.and_then(|planned| {
        let changes = managers.commit_buff(planned.plan);
        planned.expose.then_some(changes)
    });
    let hp = plan.hp.map(|command| {
        managers
            .hp
            .commit_validated_command(command, Default::default())
    });
    if let Some(gain) = plan.team_shared
        && let Some(added) = buff
            .as_mut()
            .and_then(|changes| changes.change.added.as_mut())
    {
        added.markers.insert(
            0,
            BuffMarkerResult::new(
                gain.owner_uid,
                sonettobuf::effect_type_enum::EffectType::None as i32,
                gain.after,
                0,
            ),
        );
    }
    ShieldChanges {
        command: plan.command,
        retired: plan.retired,
        buff,
        hp,
        team_shared: plan.team_shared,
    }
}

fn planned_retirement(
    managers: &BattleManagers,
    target_uid: i64,
    buff: &BuffPlan,
) -> Option<BuffShieldRemoveResult> {
    let buff_uid = managers.buff.shield_carrier_uid(target_uid)?;
    let value = managers.hp.shield(target_uid);
    (value > 0 && buff.removes_on_grant(buff_uid)).then_some(BuffShieldRemoveResult {
        target_uid,
        buff_uid,
        value,
    })
}

fn configured_act_id(buffs: &BuffManager, buff_id: i32, kind: BuffActKind) -> Option<i32> {
    buffs
        .definition_features(buff_id)
        .into_iter()
        .find_map(|feature| {
            let act_id = feature.act_id()?;
            crate::engine::skill::buff_act::registry::find(act_id, &feature.act_type)
                .filter(|definition| definition.kind == kind)
                .map(|_| act_id)
        })
}

fn upsert_act_info(act_info: &mut Vec<sonettobuf::BuffActInfo>, act_id: i32, value: i32) {
    if let Some(info) = act_info.iter_mut().find(|info| info.act_id == Some(act_id)) {
        info.param = vec![value];
        info.str_param = Some(String::new());
    } else {
        act_info.push(sonettobuf::BuffActInfo {
            act_id: Some(act_id),
            param: vec![value],
            str_param: Some(String::new()),
        });
    }
}

fn sort_act_info(buffs: &BuffManager, buff_id: i32, act_info: &mut [sonettobuf::BuffActInfo]) {
    let order = buffs
        .definition_features(buff_id)
        .into_iter()
        .filter_map(|feature| feature.act_id())
        .collect::<Vec<_>>();
    act_info.sort_by_key(|info| {
        order
            .iter()
            .position(|act_id| Some(*act_id) == info.act_id)
            .unwrap_or(usize::MAX)
    });
}

#[cfg(test)]
mod tests;
