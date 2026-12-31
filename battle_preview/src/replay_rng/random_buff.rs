use battle::tooling::{
    replay::{ConfiguredRuleKey, CopiedBuffChoice, RandomBuffChoice, RandomBuffCopyChoice},
    scan::{SkillEffectCatalog, behavior},
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType};

pub(super) fn copy_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<RandomBuffCopyChoice> {
    fn visit(
        catalog: &SkillEffectCatalog,
        step: &FightStep,
        choices: &mut Vec<RandomBuffCopyChoice>,
    ) {
        if let Some((effect, source_uid)) = step
            .act_id
            .and_then(|id| catalog.get(id))
            .zip(step.from_id.filter(|uid| *uid != 0))
            && effect
                .slots
                .iter()
                .all(|slot| behavior::registry::find(&slot.behavior).is_some())
            && let [slot] = effect.slots.as_slice()
        {
            let rule = &slot.behavior;
            if let Some(definition) = behavior::registry::find(rule)
                && definition.kind == behavior::classify::BehaviorKind::SelfRandomCopyBuffs
                && behavior::is_supported(rule)
                && let Some(count) = rule.arg(0)
                && count > 0
                && count != 99
            {
                let mut copied = Vec::<(i64, Vec<CopiedBuffChoice>)>::new();
                for record in &step.act_effect {
                    let is_add = record.effect_type == Some(EffectType::Buffadd as i32);
                    let is_update = record.effect_type == Some(EffectType::Buffupdate as i32);
                    if (!is_add && !is_update)
                        || record.buff_act_id.unwrap_or_default() != 0
                        || record.config_effect.unwrap_or_default() != 0
                    {
                        continue;
                    }
                    let Some((target_uid, buff)) = record.target_id.zip(record.buff.as_ref())
                    else {
                        continue;
                    };
                    if is_add && buff.from_uid != Some(source_uid) {
                        continue;
                    }
                    let Some(buff_id) = buff.buff_id else {
                        continue;
                    };
                    let choice = CopiedBuffChoice {
                        buff_id,
                        duration: (is_add
                            || (is_update && preserves_copied_duration_on_update(buff_id)))
                        .then_some(buff.duration)
                        .flatten()
                        .filter(|duration| *duration > 0),
                    };
                    if let Some((_, buffs)) = copied.iter_mut().find(|(uid, _)| *uid == target_uid)
                    {
                        if !is_update || !buffs.iter().any(|existing| existing.buff_id == buff_id) {
                            buffs.push(choice);
                        }
                    } else {
                        copied.push((target_uid, vec![choice]));
                    }
                }
                for (target_uid, buffs) in copied {
                    if !buffs.is_empty() && buffs.len() <= count as usize {
                        choices.push(RandomBuffCopyChoice {
                            rule: ConfiguredRuleKey::new(rule.effect_id, rule.slot, definition.key),
                            source_uid,
                            target_uid,
                            buffs,
                        });
                    }
                }
            }
        }
        for record in &step.act_effect {
            if let Some(nested) = &record.fight_step {
                visit(catalog, nested, choices);
            }
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices
}

fn preserves_copied_duration_on_update(buff_id: i32) -> bool {
    let game = config::configs::get();
    let Some(buff) = game.skill_buff.get(buff_id) else {
        return false;
    };
    let effective_type_id = if buff.type_id != 0 {
        buff.type_id
    } else {
        buff.id
    };
    let Some(buff_type) = game.skill_bufftype.get(effective_type_id) else {
        return false;
    };
    buff_type
        .include_types
        .split(['|', ',', ';', ' '])
        .filter_map(|entry| {
            let entry = entry.trim();
            (!entry.is_empty()).then_some(entry)
        })
        .any(|entry| {
            entry
                .split('#')
                .next()
                .and_then(|code| code.trim().parse::<i32>().ok())
                == Some(15)
        })
}

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<RandomBuffChoice> {
    fn visit(catalog: &SkillEffectCatalog, step: &FightStep, choices: &mut Vec<RandomBuffChoice>) {
        if let Some((effect, source_uid)) = step
            .act_id
            .and_then(|id| catalog.get(id))
            .zip(step.from_id.filter(|uid| *uid != 0))
            && effect
                .slots
                .iter()
                .all(|slot| behavior::registry::find(&slot.behavior).is_some())
        {
            let mut grants = Vec::<(i64, Vec<(i32, Option<i32>)>)>::new();
            let mut record_grant = |target_uid: i64,
                                    buff_id: i32,
                                    replaced_by: Option<i32>,
                                    dedup: bool| {
                if let Some((_, entries)) = grants.iter_mut().find(|(uid, _)| *uid == target_uid) {
                    if !dedup || !entries.iter().any(|(id, _)| *id == buff_id) {
                        entries.push((buff_id, replaced_by));
                    }
                } else {
                    grants.push((target_uid, vec![(buff_id, replaced_by)]));
                }
            };
            for (index, record) in step.act_effect.iter().enumerate() {
                let is_add = record.effect_type == Some(EffectType::Buffadd as i32);
                let is_update = record.effect_type == Some(EffectType::Buffupdate as i32);
                let is_del = record.effect_type == Some(EffectType::Buffdel as i32);
                if (!is_add && !is_update && !is_del)
                    || record.buff_act_id.unwrap_or_default() != 0
                    || record.config_effect.unwrap_or_default() != 0
                {
                    continue;
                }
                let Some((target_uid, buff)) = record.target_id.zip(record.buff.as_ref()) else {
                    continue;
                };
                if is_add && buff.from_uid != Some(source_uid) {
                    continue;
                }
                let Some(buff_id) = buff.buff_id else {
                    continue;
                };
                if is_del {
                    // A BuffReplace upgrade (e.g. 4081 Rigidity -> 4021 Petrify) emits BUFFDEL
                    // of the drawn pool buff immediately followed by BUFFADD of a distinct
                    // non-pool replacement buff on the same target.
                    let replacement_id = step.act_effect.get(index + 1).and_then(|next| {
                        (next.effect_type == Some(EffectType::Buffadd as i32)
                            && next.target_id == Some(target_uid)
                            && next.buff_act_id.unwrap_or_default() == 0
                            && next.config_effect.unwrap_or_default() == 0)
                            .then(|| {
                                next.buff
                                    .as_ref()
                                    .filter(|added| added.from_uid == Some(source_uid))
                                    .and_then(|added| added.buff_id)
                            })
                            .flatten()
                            .filter(|&added_id| added_id != buff_id)
                    });
                    if let Some(added_id) = replacement_id {
                        record_grant(target_uid, buff_id, Some(added_id), true);
                    }
                    continue;
                }
                record_grant(target_uid, buff_id, None, is_update);
            }
            for (target_uid, ids) in grants {
                let mut candidates = effect.slots.iter().filter_map(|slot| {
                    let rule = &slot.behavior;
                    let definition = behavior::registry::find(rule)?;
                    if definition.kind != behavior::classify::BehaviorKind::AddBuffRanId
                        || !behavior::is_supported(rule)
                    {
                        return None;
                    }
                    let pool = behavior::random_buff_pool(rule)?;
                    let selected = ids
                        .iter()
                        .copied()
                        .filter_map(|(id, replaced_by)| {
                            (pool.contains(&id)
                                && replaced_by
                                    .is_none_or(|replacement| !pool.contains(&replacement)))
                            .then_some(id)
                        })
                        .collect::<Vec<_>>();
                    let competing_draws = effect
                        .slots
                        .iter()
                        .filter(|other| !std::ptr::eq(*other, slot))
                        .map(|other| {
                            let other_rule = &other.behavior;
                            let other_definition = behavior::registry::find(other_rule).unwrap();
                            if let Some(other_pool) = behavior::random_buff_pool(other_rule) {
                                if !other_pool.iter().any(|id| selected.contains(id)) {
                                    return 0;
                                }
                                if other_definition.key != definition.key
                                    || other_pool != pool
                                    || other_rule.slot <= rule.slot
                                {
                                    return selected.len();
                                }
                                return other_rule.arg(1).unwrap_or_default().max(0) as usize;
                            }
                            usize::from(
                                (other_definition.references)(other_rule)
                                    .buffs
                                    .iter()
                                    .any(|id| selected.contains(id)),
                            ) * selected.len()
                        })
                        .sum::<usize>();
                    (rule.arg(1) == Some(selected.len() as i32)
                        && !selected.is_empty()
                        && competing_draws < selected.len()
                        && selected
                            .iter()
                            .enumerate()
                            .all(|(index, id)| !selected[..index].contains(id)))
                    .then_some(RandomBuffChoice {
                        rule: ConfiguredRuleKey::new(rule.effect_id, rule.slot, definition.key),
                        source_uid,
                        target_uid,
                        buff_ids: selected,
                    })
                });
                if let Some(choice) = candidates.next()
                    && candidates.next().is_none()
                {
                    choices.push(choice);
                    continue;
                }
                let mut seen_pools = Vec::<Vec<i32>>::new();
                for slot in &effect.slots {
                    let rule = &slot.behavior;
                    let Some(definition) = behavior::registry::find(rule) else {
                        continue;
                    };
                    if !matches!(
                        definition.kind,
                        behavior::classify::BehaviorKind::AddBuffRanTypeId
                            | behavior::classify::BehaviorKind::AddBuffRanTypeGroup
                    ) || !behavior::is_supported(rule)
                        || behavior::random_arsenal_pool(rule).is_some()
                    {
                        continue;
                    }
                    let Some(pool) = behavior::random_buff_pool(rule) else {
                        continue;
                    };
                    if seen_pools.contains(&pool) {
                        continue;
                    }
                    seen_pools.push(pool.clone());
                    let matching_slots = effect
                        .slots
                        .iter()
                        .filter(|other| {
                            let other_rule = &other.behavior;
                            behavior::registry::find(other_rule)
                                .is_some_and(|other_def| other_def.key == definition.key)
                                && behavior::random_buff_pool(other_rule).as_ref() == Some(&pool)
                        })
                        .collect::<Vec<_>>();
                    let selected = ids
                        .iter()
                        .copied()
                        .filter_map(|(id, replaced_by)| {
                            (pool.contains(&id)
                                && replaced_by
                                    .is_none_or(|replacement| !pool.contains(&replacement)))
                            .then_some(id)
                        })
                        .collect::<Vec<_>>();
                    if selected.is_empty() {
                        continue;
                    }
                    if matching_slots.len() == 1
                        && matching_slots[0].behavior.arg(1) == Some(selected.len() as i32)
                    {
                        choices.push(RandomBuffChoice {
                            rule: ConfiguredRuleKey::new(
                                matching_slots[0].behavior.effect_id,
                                matching_slots[0].behavior.slot,
                                definition.key,
                            ),
                            source_uid,
                            target_uid,
                            buff_ids: selected,
                        });
                    } else if matching_slots
                        .iter()
                        .all(|other| other.behavior.arg(1) == Some(1))
                        && selected.len() <= matching_slots.len()
                    {
                        for (other, buff_id) in matching_slots.into_iter().zip(selected) {
                            choices.push(RandomBuffChoice {
                                rule: ConfiguredRuleKey::new(
                                    other.behavior.effect_id,
                                    other.behavior.slot,
                                    definition.key,
                                ),
                                source_uid,
                                target_uid,
                                buff_ids: vec![buff_id],
                            });
                        }
                    }
                }
            }
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(catalog, child, choices);
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices
}

#[cfg(test)]
mod tests;
