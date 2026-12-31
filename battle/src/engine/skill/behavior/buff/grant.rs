use super::*;

pub(super) fn snapshot_shared_attribute(
    managers: &BattleManagers,
    command: BattleCommand,
) -> BattleCommand {
    let BattleCommand::Buff(BuffCommand::Grant(grant)) = command else {
        return command;
    };
    let buff_command =
        crate::engine::skill::buff_act::each_change_attr::shared_critical_grant(managers, grant)
            .map_or(BuffCommand::Grant(grant), BuffCommand::GrantSharedAttribute);
    BattleCommand::Buff(buff_command)
}

pub(super) fn grant_command(
    source_uid: i64,
    target_uid: i64,
    occurrences: u32,
    event: Option<&crate::engine::event::payload::BattleEvent>,
    behavior: &ParsedBehavior,
) -> Option<BuffCommand> {
    grant_command_with_reservations(source_uid, target_uid, occurrences, 0, event, behavior)
}

pub(super) fn grant_command_with_reservations(
    source_uid: i64,
    target_uid: i64,
    occurrences: u32,
    child_uid_reservations: u32,
    event: Option<&crate::engine::event::payload::BattleEvent>,
    behavior: &ParsedBehavior,
) -> Option<BuffCommand> {
    let definition = super::registry::find(behavior)?;
    let buff_id = behavior.arg(0)?;
    matches!(
        definition.kind,
        BehaviorKind::AddBuff
            | BehaviorKind::AddBuffPowerUse
            | BehaviorKind::AddBuffRound
            | BehaviorKind::AddBuffBySkillBuffAdditions
    )
    .then(|| BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: definition.key,
        },
        source_uid,
        target_uid,
        buff_id,
        amount: behavior.arg(1),
        occurrences,
        child_uid_reservations,
    })
    .map(|grant| {
        if matches!(
            event,
            Some(crate::engine::event::payload::BattleEvent::EntityDied(_))
        ) {
            BuffCommand::GrantOnDeath(grant)
        } else {
            BuffCommand::Grant(grant)
        }
    })
}

pub(super) fn stacks_as_copies(command: BuffCommand) -> BattleCommand {
    let (BuffCommand::Grant(grant) | BuffCommand::GrantOnDeath(grant)) = command else {
        return BattleCommand::Buff(command);
    };
    let Some(stacks) = grant.amount.filter(|stacks| *stacks > 1) else {
        return BattleCommand::Buff(command);
    };
    if !crate::engine::manager::buff::grants_stacks_as_copies(grant.buff_id) {
        return BattleCommand::Buff(command);
    }
    let single = BuffGrant {
        amount: None,
        ..grant
    };
    let first = match command {
        BuffCommand::GrantOnDeath(_) => BuffCommand::GrantOnDeath(single),
        _ => BuffCommand::Grant(single),
    };
    BattleCommand::BuffBatch(
        std::iter::once(first)
            .chain((1..stacks).map(|_| BuffCommand::GrantUsingChildUid(single)))
            .collect(),
    )
}

pub(super) fn expand_repeated_replace_grants(command: BuffCommand) -> Vec<BuffCommand> {
    let (BuffCommand::Grant(grant) | BuffCommand::GrantOnDeath(grant)) = command else {
        return vec![command];
    };
    if grant.occurrences <= 1
        || grant.amount.is_some()
        || !crate::engine::manager::buff::repeats_as_individual_grants(grant.buff_id)
    {
        return vec![command];
    }
    let single = BuffGrant {
        occurrences: 1,
        ..grant
    };
    let first = match command {
        BuffCommand::GrantOnDeath(_) => BuffCommand::GrantOnDeath(single),
        _ => BuffCommand::Grant(single),
    };
    std::iter::once(first)
        .chain((1..grant.occurrences).map(|_| BuffCommand::GrantUsingChildUid(single)))
        .collect()
}

#[derive(Clone, Copy)]
pub(super) struct PoolEntry {
    pub(super) id: i32,
    pub(super) stacks: u32,
}

enum RandomPool {
    Ordinary(Vec<PoolEntry>),
    Arsenal(Vec<super::arsenal::Bullet>),
}

fn pool_entries(catalog: crate::catalog::BattleCatalog, raw: &str) -> Option<Vec<PoolEntry>> {
    raw.split('#')
        .map(|entry| {
            let (id, stacks) = entry.split_once(',').unwrap_or((entry, "1"));
            let id = id.trim().parse().ok().filter(|id| *id > 0)?;
            catalog.game_data().skill_buff.get(id)?;
            let stacks = stacks.trim().parse().ok().filter(|stacks| *stacks > 0)?;
            Some(PoolEntry { id, stacks })
        })
        .collect()
}

fn random_pool(
    catalog: crate::catalog::BattleCatalog,
    behavior: &ParsedBehavior,
) -> Option<(usize, RandomPool)> {
    let [pool_id, count] = behavior.args.as_slice() else {
        return None;
    };
    let count = usize::try_from(*count).ok().filter(|count| *count > 0)?;
    let rows = catalog.buff_feature_rows(*pool_id);
    let [raw] = rows.as_slice() else {
        return None;
    };
    let entries = pool_entries(catalog, raw)?;
    let count_from_pool = count.min(entries.len());
    let pool = match super::registry::find(behavior)?.kind {
        BehaviorKind::AddBuffRanId if count <= entries.len() => RandomPool::Ordinary(entries),
        // Single-charge ammunition is drawn without replacement within each draw.
        BehaviorKind::AddBuffRanTypeGroup
            if count <= entries.len()
                && entries.iter().all(|entry| {
                    entry.stacks == 1 && super::arsenal::is_bullet(catalog, entry.id)
                }) =>
        {
            RandomPool::Ordinary(entries)
        }
        BehaviorKind::AddBuffRanTypeId | BehaviorKind::AddBuffRanTypeGroup => {
            match super::arsenal::select(catalog, &entries).ok()? {
                Some(bullets) => RandomPool::Arsenal(bullets),
                None => RandomPool::Ordinary(entries),
            }
        }
        _ => return None,
    };
    Some((count_from_pool, pool))
}

pub(super) fn random_pool_grant_commands(
    context: &mut BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let definition = super::registry::find(behavior)?;
    let (count, pool) = random_pool(context.managers.catalog(), behavior)?;
    let entries = match pool {
        RandomPool::Ordinary(entries) => entries,
        RandomPool::Arsenal(bullets) => {
            return super::arsenal::grants(context, behavior, count, bullets);
        }
    };
    let (mut primary, mut fallback) = if definition.kind == BehaviorKind::AddBuffRanId {
        let (held, unheld): (Vec<_>, Vec<_>) = entries.into_iter().partition(|entry| {
            context
                .managers
                .buff
                .has_buff_id(context.target_uid, entry.id)
        });
        if unheld.len() >= count {
            (unheld, Vec::new())
        } else if unheld.is_empty() {
            (held, Vec::new())
        } else {
            (unheld, held)
        }
    } else {
        (entries, Vec::new())
    };
    let candidate_ids = primary
        .iter()
        .chain(fallback.iter())
        .map(|entry| entry.id)
        .collect::<Vec<_>>();
    let mut ops = Vec::new();
    let count = count.min(candidate_ids.len());
    let mut observed = context
        .determinism
        .take_random_buff_pool(
            crate::engine::skill::rule::ConfiguredRuleKey::new(
                behavior.effect_id,
                behavior.slot,
                definition.key,
            ),
            context.source_uid,
            context.target_uid,
            count,
            &candidate_ids,
        )
        .unwrap_or_default()
        .into_iter();
    for _ in 0..count {
        let remaining_ids = primary
            .iter()
            .chain(fallback.iter())
            .map(|entry| entry.id)
            .collect::<Vec<_>>();
        let chosen = observed
            .next()
            .or_else(|| context.determinism.take_random_buff(&remaining_ids));
        let entry = if let Some(buff_id) = chosen {
            if let Some(index) = primary.iter().position(|candidate| candidate.id == buff_id) {
                primary.remove(index)
            } else if let Some(index) = fallback
                .iter()
                .position(|candidate| candidate.id == buff_id)
            {
                fallback.remove(index)
            } else {
                return None;
            }
        } else if !primary.is_empty() {
            let index = context.determinism.lua_random_index(primary.len())?;
            primary.remove(index)
        } else {
            let index = context.determinism.lua_random_index(fallback.len())?;
            fallback.remove(index)
        };
        let amount = (entry.stacks > 1)
            .then(|| i32::try_from(entry.stacks).ok())
            .flatten();
        ops.push(RuleOp::Command(stacks_as_copies(BuffCommand::Grant(
            BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: definition.key,
                },
                source_uid: context.source_uid,
                target_uid: context.target_uid,
                buff_id: entry.id,
                amount,
                occurrences: 1,
                child_uid_reservations: 0,
            },
        ))));
    }
    Some(ops)
}

pub(super) fn supports_random_pool(behavior: &ParsedBehavior) -> bool {
    crate::catalog::BattleCatalog::try_global()
        .is_some_and(|catalog| random_pool(catalog, behavior).is_some())
}

pub fn random_buff_pool(behavior: &ParsedBehavior) -> Option<Vec<i32>> {
    let (_, pool) = random_pool(crate::catalog::BattleCatalog::try_global()?, behavior)?;
    Some(match pool {
        RandomPool::Ordinary(entries) => entries.into_iter().map(|entry| entry.id).collect(),
        RandomPool::Arsenal(bullets) => bullets.into_iter().map(|bullet| bullet.entry.id).collect(),
    })
}

pub fn random_arsenal_pool(behavior: &ParsedBehavior) -> Option<Vec<(i32, u32)>> {
    let (_, pool) = random_pool(crate::catalog::BattleCatalog::try_global()?, behavior)?;
    let RandomPool::Arsenal(bullets) = pool else {
        return None;
    };
    Some(
        bullets
            .into_iter()
            .map(|bullet| (bullet.entry.id, bullet.entry.stacks))
            .collect(),
    )
}

#[cfg(test)]
mod tests;
