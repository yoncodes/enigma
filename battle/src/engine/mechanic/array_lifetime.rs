use crate::catalog::BattleCatalog;
use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffRemove, BuffRemoveSelector, array::ArrayBuffOwner},
        eureka::{EurekaChange, EurekaCommand},
        field::{FieldCommand, FieldOperation, FieldState},
    },
    skill::{
        action::{SkillInvocation, SkillRequest},
        behavior::{classify::BehaviorKind, registry},
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(crate) mod entry;

const ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "ArrayDuration"),
};

const POWER_MAINTENANCE: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "ArrayPowerMaintenance"),
};

const CASTER_DEFEAT: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Lifecycle,
    key: DefinitionKey::new(0, "ArrayCasterDefeat"),
};

#[derive(Clone, Copy)]
enum Exit {
    Expiry,
    Replacement,
    Withdrawal,
}

pub(crate) struct Advance {
    pub commands: Vec<RuleOp>,
    pub casts: Vec<SkillInvocation>,
}

pub(crate) fn is_timed(field: FieldState, catalog: BattleCatalog) -> bool {
    let key = field.origin.key;
    field.definition.duration > 0
        && field.origin.domain == RuleDomain::Behavior
        && registry::find_key(key.opcode, key.type_name)
            .is_some_and(|definition| definition.kind == BehaviorKind::AddMagicCircle)
        && catalog.uses_array_duration(field.definition.field_id)
}

pub(crate) fn power_maintenance(field: FieldState, catalog: BattleCatalog) -> Option<(i32, i32)> {
    let key = field.origin.key;
    if field.definition.duration >= 0
        || field.origin.domain != RuleDomain::Behavior
        || !registry::find_key(key.opcode, key.type_name)
            .is_some_and(|definition| definition.kind == BehaviorKind::AddMagicCircle)
    {
        return None;
    }
    catalog
        .magic_circle(field.definition.field_id)?
        .power_maintenance
}

pub(crate) fn is_managed(field: FieldState, catalog: BattleCatalog) -> bool {
    is_timed(field, catalog) || power_maintenance(field, catalog).is_some()
}

pub(crate) fn advance(managers: &BattleManagers, team: i32) -> Option<Advance> {
    let field = managers.field.get(team)?;
    if let Some((power_id, amount)) = power_maintenance(field, managers.catalog()) {
        if managers.eureka.get(field.owner_uid, power_id).current >= amount {
            return Some(Advance {
                commands: vec![
                    RuleOp::Command(BattleCommand::Eureka(EurekaCommand::Change(EurekaChange {
                        origin: POWER_MAINTENANCE,
                        source_uid: field.owner_uid,
                        target_uid: field.owner_uid,
                        power_id,
                        delta: -amount,
                        effect_type: sonettobuf::effect_type_enum::EffectType::Powerchange as i32,
                    }))),
                    RuleOp::Command(BattleCommand::Field(FieldCommand {
                        origin: POWER_MAINTENANCE,
                        team,
                        operation: FieldOperation::Maintain,
                    })),
                ],
                casts: Vec::new(),
            });
        }
        return Some(Advance {
            commands: exit(managers, field, POWER_MAINTENANCE, Exit::Expiry),
            casts: end_skills(managers, field).collect(),
        });
    }
    if !is_timed(field, managers.catalog()) {
        return None;
    }
    if field.definition.duration > 1 {
        return Some(Advance {
            commands: vec![RuleOp::Command(BattleCommand::Field(FieldCommand {
                origin: ORIGIN,
                team,
                operation: FieldOperation::ChangeDuration { delta: -1 },
            }))],
            casts: Vec::new(),
        });
    }
    Some(Advance {
        commands: exit(managers, field, ORIGIN, Exit::Expiry),
        casts: end_skills(managers, field).collect(),
    })
}

fn grants_to_remove(
    managers: &BattleManagers,
    field: FieldState,
    origin: CommandOrigin,
) -> impl Iterator<Item = BuffRemove> + '_ {
    let owner = ArrayBuffOwner {
        team: field.team,
        field_id: field.definition.field_id,
        caster_uid: field.owner_uid,
    };
    let entity_order: Vec<i64> = managers.entity.ordered_uids().collect();
    let mut owned: Vec<(i64, i64)> = managers.buff.array_buff_uids(owner).collect();
    owned.sort_by_key(|(target_uid, _)| {
        entity_order
            .iter()
            .position(|uid| uid == target_uid)
            .unwrap_or(usize::MAX)
    });
    owned
        .into_iter()
        .map(move |(target_uid, buff_uid)| BuffRemove {
            origin,
            target_uid,
            selector: BuffRemoveSelector::Uid(buff_uid),
        })
}

pub(crate) fn withdraw(
    managers: &BattleManagers,
    field: FieldState,
    origin: CommandOrigin,
) -> Vec<RuleOp> {
    exit(managers, field, origin, Exit::Withdrawal)
}

pub(crate) fn replace(
    managers: &BattleManagers,
    field: FieldState,
    origin: CommandOrigin,
) -> Vec<RuleOp> {
    exit(managers, field, origin, Exit::Replacement)
}

fn exit(
    managers: &BattleManagers,
    field: FieldState,
    origin: CommandOrigin,
    exit: Exit,
) -> Vec<RuleOp> {
    let mut ops = grants_to_remove(managers, field, origin)
        .map(|remove| {
            let command = match exit {
                Exit::Expiry => BuffCommand::ExpireArrayBuff(remove),
                Exit::Replacement | Exit::Withdrawal => BuffCommand::RemoveAfterTrigger(remove),
            };
            RuleOp::Command(BattleCommand::Buff(command))
        })
        .collect::<Vec<_>>();
    if matches!(exit, Exit::Replacement) {
        let field_id = field.definition.field_id;
        let replacement = |operation| {
            RuleOp::Command(BattleCommand::Field(FieldCommand {
                origin,
                team: field.team,
                operation,
            }))
        };
        ops.push(replacement(FieldOperation::PrepareReplacement { field_id }));
        ops.extend(end_skills(managers, field).map(RuleOp::Skill));
        ops.push(replacement(FieldOperation::RetireReplaced { field_id }));
    } else {
        ops.push(remove_field(field.team, origin));
    }
    ops
}

fn end_skills(
    managers: &BattleManagers,
    field: FieldState,
) -> impl Iterator<Item = SkillInvocation> {
    managers
        .catalog()
        .magic_circle(field.definition.field_id)
        .into_iter()
        .flat_map(|definition| definition.end_skills)
        .map(move |skill_id| SkillRequest {
            source_uid: field.owner_uid,
            skill_id,
        })
        .map(Into::into)
}

pub(crate) fn caster_defeated(managers: &BattleManagers, caster_uid: i64) -> Vec<RuleOp> {
    managers
        .field
        .states()
        .find(|field| {
            field.owner_uid == caster_uid
                && !managers.field.is_replacing(field.team)
                && is_managed(*field, managers.catalog())
        })
        .map_or_else(Vec::new, |field| withdraw(managers, field, CASTER_DEFEAT))
}

fn remove_field(team: i32, origin: CommandOrigin) -> RuleOp {
    RuleOp::Command(BattleCommand::Field(FieldCommand {
        origin,
        team,
        operation: FieldOperation::Remove,
    }))
}
