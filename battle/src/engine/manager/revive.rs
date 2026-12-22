use crate::engine::{
    manager::{
        BattleManagers,
        buff::{
            BuffChanges, BuffCommand, BuffCommandError, BuffConsume, BuffDispel, BuffMarkerResult,
            BuffSelector, BuffStatus, DepletedBuff, DispelOrder,
        },
        hp::{HpChanges, HpCommand, HpCommandError, HpHeal, HpHealKind},
    },
    skill::rule::{CommandOrigin, DefinitionKey},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviveCommand {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub amount: i32,
    pub buff_uid: i64,
    pub dispel_statuses: Vec<BuffStatus>,
    pub activation_buff_id: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReviveBuffFrame {
    pub owner_uid: i64,
    pub source_uid: i64,
    pub buff_uid: i64,
    pub buff_id: i32,
    pub key: DefinitionKey,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReviveChanges {
    pub activation: Option<BuffMarkerResult>,
    pub hp: Option<Box<HpChanges>>,
    pub buffs: Vec<BuffChanges>,
    pub buff_frame: Option<ReviveBuffFrame>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviveError {
    Hp(HpCommandError),
    Buff(BuffCommandError),
}

pub fn execute(
    managers: &mut BattleManagers,
    command: ReviveCommand,
) -> Result<ReviveChanges, ReviveError> {
    if command.amount <= 0 || managers.hp.current(command.target_uid) > 0 {
        return Ok(ReviveChanges::default());
    }
    let (config_effect, kind) = if command.activation_buff_id.is_some() {
        (0, HpHealKind::Normal)
    } else {
        (command.origin.key.opcode, HpHealKind::Revive)
    };
    let hp = managers
        .execute_hp(HpCommand::Heal(HpHeal {
            origin: command.origin,
            source_uid: command.source_uid,
            target_uid: command.target_uid,
            amount: command.amount,
            config_effect,
            kind,
        }))
        .map_err(ReviveError::Hp)?;
    if hp.hp.is_none_or(|change| change.delta <= 0) {
        return Ok(ReviveChanges::default());
    }
    let mut buffs = Vec::new();
    if !command.dispel_statuses.is_empty() {
        buffs.push(
            managers
                .execute_buff(BuffCommand::Dispel(BuffDispel {
                    origin: command.origin,
                    target_uid: command.target_uid,
                    statuses: command.dispel_statuses,
                    order: DispelOrder::Active,
                    excluded_ids_or_types: Vec::new(),
                    count: 0,
                    force: false,
                }))
                .map_err(ReviveError::Buff)?,
        );
    }
    buffs.push(
        managers
            .execute_buff(BuffCommand::Consume(BuffConsume {
                origin: command.origin,
                target_uid: command.target_uid,
                selector: BuffSelector::Uid(command.buff_uid),
                amount: 1,
                depleted: DepletedBuff::Remove,
            }))
            .map_err(ReviveError::Buff)?,
    );
    let activation = command.activation_buff_id.map(|buff_id| {
        BuffMarkerResult::new(
            command.target_uid,
            sonettobuf::effect_type_enum::EffectType::Cure as i32,
            buff_id,
            command.origin.key.opcode,
        )
    });
    let buff_frame = command.activation_buff_id.map(|buff_id| ReviveBuffFrame {
        owner_uid: command.target_uid,
        source_uid: command.target_uid,
        buff_uid: command.buff_uid,
        buff_id,
        key: command.origin.key,
    });
    Ok(ReviveChanges {
        activation,
        hp: Some(Box::new(hp)),
        buffs,
        buff_frame,
    })
}

#[cfg(test)]
mod tests;
