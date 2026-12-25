use super::*;

pub(super) fn spread_buff_ops(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let [buff_id, rate] = behavior.args.as_slice() else {
        return None;
    };
    let amount = context
        .managers
        .buff
        .buff_id_or_type_amount(context.target_uid, *buff_id)
        .saturating_mul(*rate)
        / 1000;
    if *buff_id <= 0 || *rate <= 0 || amount <= 0 {
        return Some(Vec::new());
    }
    let origin = super::command_origin(behavior)?;
    Some(
        context
            .pool
            .enemies(context.source_uid, true)
            .iter()
            .filter(|target| {
                target.uid != context.target_uid && context.managers.hp.current(target.uid) > 0
            })
            .map(|target| {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: context.source_uid,
                    target_uid: target.uid,
                    buff_id: *buff_id,
                    amount: Some(amount),
                    occurrences: 1,
                    child_uid_reservations: 0,
                })))
            })
            .collect(),
    )
}

pub(super) fn sort_buff_by_hp_ops(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let buff_id = behavior.arg(0)?;
    let stack_limit = context.managers.buff.stack_limit(buff_id);
    if buff_id <= 0 || stack_limit <= 0 {
        return Some(Vec::new());
    }

    let mut enemies = context
        .pool
        .enemies(context.source_uid, true)
        .iter()
        .filter_map(|enemy| {
            let current_hp = context.managers.hp.current(enemy.uid);
            (current_hp > 0).then_some((enemy.uid, enemy.position, current_hp))
        })
        .collect::<Vec<_>>();
    let total_layers = enemies
        .iter()
        .map(|(uid, _, _)| context.managers.buff.buff_id_amount(*uid, buff_id))
        .sum::<i32>();
    let total_hp = enemies
        .iter()
        .map(|(_, _, current_hp)| i128::from(*current_hp))
        .sum::<i128>();
    if total_layers <= 0 || total_hp <= 0 {
        return Some(Vec::new());
    }

    let origin = super::command_origin(behavior)?;
    let mut ops = Vec::new();
    for (target_uid, _, _) in &enemies {
        if let Some(buff_uid) = context
            .managers
            .buff
            .active_for(*target_uid)
            .find(|buff| buff.buff_id == Some(buff_id))
            .and_then(|buff| buff.uid)
        {
            ops.push(RuleOp::Command(BattleCommand::Buff(
                BuffCommand::RemoveAfterTrigger(BuffRemove {
                    origin,
                    target_uid: *target_uid,
                    selector: BuffRemoveSelector::Uid(buff_uid),
                }),
            )));
        }
    }

    enemies.sort_by_key(|(uid, position, current_hp)| {
        (std::cmp::Reverse(*current_hp), *position, *uid)
    });
    let mut remaining_layers = total_layers;
    let mut remaining_hp = total_hp;
    for (target_uid, _, current_hp) in enemies {
        let share = if remaining_layers <= 0 || remaining_hp <= 0 {
            1
        } else {
            (i128::from(remaining_layers) * i128::from(current_hp) / remaining_hp)
                .clamp(1, i128::from(stack_limit)) as i32
        };
        remaining_layers = (remaining_layers - share).max(0);
        remaining_hp -= i128::from(current_hp);
        ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            BuffGrant {
                origin,
                source_uid: context.source_uid,
                target_uid,
                buff_id,
                amount: Some(share),
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))));
    }
    Some(ops)
}

pub(super) fn damage_window_remove_ops(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let origin = super::command_origin(behavior)?;
    let owner_defeated = matches!(
        context.event,
        Some(crate::engine::event::payload::BattleEvent::EntityDied(death))
            if death.target_uid == context.source_uid
    );
    Some(
        force_dispel_ids(behavior)?
            .into_iter()
            .map(|buff_id| {
                if !owner_defeated
                    && let Some(spec) = crate::engine::skill::buff_act::shell::resolve_process_spec(
                        context.managers.catalog(),
                        buff_id,
                    )
                    .filter(|spec| {
                        spec.deployed_buff_id == buff_id
                            && context
                                .managers
                                .buff
                                .buff_id_amount(context.target_uid, buff_id)
                                > 0
                    })
                {
                    return RuleOp::Command(BattleCommand::Shell(
                        crate::engine::mechanic::shell::ShellCommand::Retrieve {
                            origin,
                            source_uid: context.source_uid,
                            target_uid: context.target_uid,
                            stock_buff_id: spec.stock_buff_id,
                            amount: -1,
                        },
                    ));
                }
                RuleOp::Command(BattleCommand::Buff(BuffCommand::ForceExpire(BuffRemove {
                    origin,
                    target_uid: context.target_uid,
                    selector: BuffRemoveSelector::IdOrType(buff_id),
                })))
            })
            .collect(),
    )
}

pub(super) fn remove_each_buff_family_ops(
    target_uid: i64,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let origin = super::command_origin(behavior)?;
    Some(
        behavior
            .args
            .iter()
            .copied()
            .map(|buff_id| {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(BuffRemove {
                    origin,
                    target_uid,
                    selector: BuffRemoveSelector::IdOrType(buff_id),
                })))
            })
            .collect(),
    )
}

pub(in crate::engine::skill::behavior) fn supports_disperse_force(
    behavior: &ParsedBehavior,
) -> bool {
    force_dispel_ids(behavior).is_some()
}

fn force_dispel_ids(behavior: &ParsedBehavior) -> Option<Vec<i32>> {
    let ids = match behavior.raw_args.as_slice() {
        [] => behavior.args.clone(),
        raw if raw.len() != behavior.raw_arity => return None,
        [list] => list
            .split(',')
            .map(|id| id.trim().parse())
            .collect::<Result<Vec<_>, _>>()
            .ok()?,
        raw => raw
            .iter()
            .map(|id| id.parse())
            .collect::<Result<Vec<_>, _>>()
            .ok()?,
    };
    (!ids.is_empty() && ids.iter().all(|id| *id > 0)).then_some(ids)
}

pub(in crate::engine::skill::behavior) fn supports_disperse_force3(
    behavior: &ParsedBehavior,
) -> bool {
    if !behavior.raw_args.is_empty() {
        let [first, second, third] = behavior.raw_args.as_slice() else {
            return false;
        };
        return [first, second, third]
            .into_iter()
            .all(|raw| raw.parse::<i32>().is_ok_and(|buff_id| buff_id > 0));
    }

    matches!(behavior.args.as_slice(), [first, second, third] if *first > 0 && *second > 0 && *third > 0)
}

pub(in crate::engine::skill::behavior) fn supports_exact_buff_dispel(
    behavior: &ParsedBehavior,
) -> bool {
    if !behavior.raw_args.is_empty() {
        return behavior
            .raw_args
            .iter()
            .all(|raw| raw.parse::<i32>().is_ok_and(|buff_id| buff_id > 0));
    }

    !behavior.args.is_empty() && behavior.args.iter().all(|buff_id| *buff_id > 0)
}

pub(in crate::engine::skill::behavior) fn supports_type_family_dispel(
    behavior: &ParsedBehavior,
) -> bool {
    if !behavior.raw_args.is_empty() {
        let [raw] = behavior.raw_args.as_slice() else {
            return false;
        };
        return raw.parse::<i32>().is_ok_and(|type_id| type_id > 0);
    }

    matches!(behavior.args.as_slice(), [type_id] if *type_id > 0)
}

pub(super) fn purify_x_commands(
    context: &mut BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<BuffCommand>> {
    let mut commands = dispel_commands(context.target_uid, behavior)?;
    let [BuffCommand::Dispel(dispel)] = commands.as_mut_slice() else {
        return Some(commands);
    };
    let Ok(limit) = usize::try_from(dispel.count) else {
        return Some(commands);
    };
    if limit == 0 {
        return Some(commands);
    }
    let eligible = context.managers.buff.dispellable_type_ids(
        context.target_uid,
        &dispel.statuses,
        &dispel.excluded_ids_or_types,
    );
    let select_count = limit.min(eligible.len());
    if select_count == 0 {
        return Some(commands);
    }
    let rule = crate::engine::skill::rule::ConfiguredRuleKey::new(
        behavior.effect_id,
        behavior.slot,
        dispel.origin.key,
    );
    let observed = context.determinism.take_random_buff_pool(
        rule,
        context.source_uid,
        context.target_uid,
        select_count,
        &eligible,
    );
    if eligible.len() <= limit {
        return Some(commands);
    }
    let selected = if let Some(observed) = observed {
        observed
    } else {
        let mut remaining = eligible.clone();
        let mut chosen = Vec::with_capacity(select_count);
        for _ in 0..select_count {
            let index = context
                .determinism
                .lua_random_index(remaining.len())
                .unwrap_or(0);
            chosen.push(remaining.remove(index));
        }
        chosen
    };
    dispel.excluded_ids_or_types.extend(
        eligible
            .into_iter()
            .filter(|type_id| !selected.contains(type_id)),
    );
    Some(commands)
}

pub(super) fn dispel_commands(
    target_uid: i64,
    behavior: &ParsedBehavior,
) -> Option<Vec<BuffCommand>> {
    let (count, first_status) = if behavior.spec.kind == BehaviorKind::PurifyX {
        (behavior.arg(0)?, 1)
    } else {
        (0, 0)
    };
    let status_args = (first_status..behavior.raw_args.len().max(behavior.args.len()))
        .map(|index| behavior.arg_list(index))
        .collect::<Option<Vec<_>>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let statuses = status_args
        .iter()
        .copied()
        .map(BuffStatus::from_id)
        .filter(|status| *status != BuffStatus::Unknown)
        .collect::<Vec<_>>();
    if !statuses.is_empty() && statuses.len() == status_args.len() {
        return Some(vec![BuffCommand::Dispel(BuffDispel {
            origin: super::command_origin(behavior).expect("registered dispel behavior"),
            target_uid,
            statuses,
            order: if matches!(
                behavior.spec.kind,
                BehaviorKind::OrderedStatusDispel
                    | BehaviorKind::Purify1
                    | BehaviorKind::DisperseForce1
            ) {
                DispelOrder::ConfiguredStatus
            } else {
                DispelOrder::Active
            },
            excluded_ids_or_types: Vec::new(),
            count,
            force: behavior.spec.kind == BehaviorKind::DisperseForce1,
        })]);
    }
    if matches!(
        behavior.spec.kind,
        BehaviorKind::Purify1 | BehaviorKind::PurifyX
    ) {
        return None;
    }
    let origin = super::command_origin(behavior)?;
    let commands = status_args
        .iter()
        .copied()
        .filter(|buff_id| *buff_id > 0)
        .map(|buff_id| {
            BuffCommand::Remove(BuffRemove {
                origin,
                target_uid,
                selector: BuffRemoveSelector::IdOrType(buff_id),
            })
        })
        .collect::<Vec<_>>();
    (!commands.is_empty()).then_some(commands)
}

pub(super) fn excluded_dispel_command(
    target_uid: i64,
    behavior: &ParsedBehavior,
) -> Option<BuffCommand> {
    let excluded_ids_or_types = behavior.arg_list(0)?;
    let status_ids = behavior.arg_list(1)?;
    let statuses = status_ids
        .iter()
        .copied()
        .map(BuffStatus::from_id)
        .collect::<Vec<_>>();
    if excluded_ids_or_types.is_empty()
        || excluded_ids_or_types.iter().any(|id| *id <= 0)
        || statuses.is_empty()
        || statuses.contains(&BuffStatus::Unknown)
    {
        return None;
    }
    Some(BuffCommand::Dispel(BuffDispel {
        origin: super::command_origin(behavior)?,
        target_uid,
        statuses,
        order: DispelOrder::Active,
        excluded_ids_or_types,
        count: 0,
        force: false,
    }))
}

pub(in crate::engine::skill::behavior) fn supports_dispel(behavior: &ParsedBehavior) -> bool {
    dispel_commands(0, behavior).is_some()
}

pub(in crate::engine::skill::behavior) fn supports_excluded_dispel(
    behavior: &ParsedBehavior,
) -> bool {
    excluded_dispel_command(1, behavior).is_some()
}

pub(in crate::engine::skill::behavior) fn supports_ordered_status_dispel(
    behavior: &ParsedBehavior,
) -> bool {
    behavior.raw_args.len().max(behavior.args.len()) == 3
        && [
            BuffStatus::StatsDown,
            BuffStatus::Control,
            BuffStatus::NegativeStatus,
        ]
        .into_iter()
        .enumerate()
        .all(|(index, status)| behavior.arg(index) == Some(status as i32))
}

pub(in crate::engine::skill::behavior) fn supports_status_dispel(
    behavior: &ParsedBehavior,
) -> bool {
    let count = behavior.raw_args.len().max(behavior.args.len());
    count > 0
        && (0..count).all(|index| {
            behavior.arg_list(index).is_some_and(|statuses| {
                !statuses.is_empty()
                    && statuses
                        .into_iter()
                        .all(|status| BuffStatus::from_id(status) != BuffStatus::Unknown)
            })
        })
}
