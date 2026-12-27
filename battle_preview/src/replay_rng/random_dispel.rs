use battle::tooling::{
    replay::{ConfiguredRuleKey, RandomBuffChoice},
    scan::{SkillEffectCatalog, behavior},
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType};

fn effective_type_id(game_data: &config::GameDB, buff_id: i32) -> i32 {
    game_data
        .skill_buff
        .get(buff_id)
        .map(|row| row.type_id)
        .filter(|type_id| *type_id != 0)
        .unwrap_or(buff_id)
}

pub(super) fn choices(
    game_data: &config::GameDB,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<RandomBuffChoice> {
    fn visit(
        game_data: &config::GameDB,
        catalog: &SkillEffectCatalog,
        step: &FightStep,
        choices: &mut Vec<RandomBuffChoice>,
    ) {
        if let Some((effect, source_uid)) = step
            .act_id
            .and_then(|id| catalog.get(id))
            .zip(step.from_id.filter(|uid| *uid != 0))
        {
            let purify_slots = effect
                .slots
                .iter()
                .filter_map(|slot| {
                    let definition = behavior::registry::find(&slot.behavior)?;
                    (definition.kind == behavior::classify::BehaviorKind::PurifyX
                        && behavior::is_supported(&slot.behavior))
                    .then_some((slot, definition))
                })
                .collect::<Vec<_>>();
            for &(slot, definition) in &purify_slots {
                let opcode = definition.key.opcode;
                if purify_slots
                    .iter()
                    .filter(|(_, other)| other.key.opcode == opcode)
                    .count()
                    != 1
                {
                    continue;
                }
                let Ok(limit) = usize::try_from(slot.behavior.arg(0).unwrap_or_default()) else {
                    continue;
                };
                if limit == 0 {
                    continue;
                }
                let mut per_target = Vec::<(i64, Vec<i32>)>::new();
                for record in &step.act_effect {
                    if record.effect_type != Some(EffectType::Buffdel as i32)
                        || record.config_effect != Some(opcode)
                    {
                        continue;
                    }
                    let Some((target_uid, buff_id)) = record
                        .target_id
                        .zip(record.buff.as_ref().and_then(|buff| buff.buff_id))
                    else {
                        continue;
                    };
                    let type_id = effective_type_id(game_data, buff_id);
                    if let Some((_, type_ids)) =
                        per_target.iter_mut().find(|(uid, _)| *uid == target_uid)
                    {
                        if !type_ids.contains(&type_id) {
                            type_ids.push(type_id);
                        }
                    } else {
                        per_target.push((target_uid, vec![type_id]));
                    }
                }
                let rule = ConfiguredRuleKey::new(
                    slot.behavior.effect_id,
                    slot.behavior.slot,
                    definition.key,
                );
                for (target_uid, type_ids) in per_target {
                    if !type_ids.is_empty() && type_ids.len() <= limit {
                        choices.push(RandomBuffChoice {
                            rule,
                            source_uid,
                            target_uid,
                            buff_ids: type_ids,
                        });
                    }
                }
            }
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(game_data, catalog, child, choices);
        }
    }

    let mut choices = Vec::new();
    for step in round.fight_step.iter().chain(&round.next_round_begin_step) {
        visit(game_data, catalog, step, &mut choices);
    }
    choices
}

#[cfg(test)]
mod tests;
