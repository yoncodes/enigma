use std::collections::{BTreeMap, BTreeSet};

use battle::tooling::{
    replay::{HandCardChoice, HandEnchantCard, HandEnchantChoice, SkillRequest, hand_enchant_args},
    scan::SkillEffectCatalog,
};
use sonettobuf::{CardInfo, FightRound, FightStep, effect_type_enum::EffectType};

pub(super) fn choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<HandEnchantChoice> {
    let mut choices = BTreeMap::new();
    for step in &round.fight_step {
        visit(catalog, step, &round.team_a_cards1, &mut choices);
    }
    choices.into_values().flatten().collect()
}

const REMOVE_BUFF_TO_ENCHANT_OPCODE: i32 = 60_285;

pub(super) fn remove_buff_to_enchant_choices(
    catalog: &SkillEffectCatalog,
    steps: &[FightStep],
) -> Vec<HandCardChoice> {
    let mut choices = Vec::new();
    for step in steps {
        visit_remove_buff_to_enchant(catalog, step, &mut choices);
    }
    choices
}

fn visit_remove_buff_to_enchant(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    choices: &mut Vec<HandCardChoice>,
) {
    if let Some(skill_id) = step.act_id
        && catalog.get(skill_id).is_some_and(|effect| {
            effect.slots.iter().any(|slot| {
                slot.behavior.spec.key.opcode == REMOVE_BUFF_TO_ENCHANT_OPCODE
                    && slot.behavior.spec.key.type_name == "RemoveBuffToEnchant"
            })
        })
    {
        for effect in &step.act_effect {
            if effect.effect_type != Some(EffectType::Cardeffectchange as i32) {
                continue;
            }
            let Some(reserve_str) = effect.reserve_str.as_deref() else {
                continue;
            };
            for hand_index in reserve_str
                .split('#')
                .filter_map(|value| value.parse::<usize>().ok()?.checked_sub(1))
            {
                choices.push(HandCardChoice {
                    skill_id,
                    opcode: REMOVE_BUFF_TO_ENCHANT_OPCODE,
                    hand_index,
                });
            }
        }
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit_remove_buff_to_enchant(catalog, child, choices);
    }
}

fn visit(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
    hand: &[CardInfo],
    choices: &mut BTreeMap<(i64, i32), Option<HandEnchantChoice>>,
) {
    if let Some((source_uid, skill_id)) = step.from_id.zip(step.act_id)
        && let Some((enchant, duration, count)) = hand_enchant_args(catalog, skill_id)
    {
        choices
            .entry((source_uid, skill_id))
            .and_modify(|choice| *choice = None)
            .or_insert_with(|| {
                Some(HandEnchantChoice {
                    action: SkillRequest {
                        source_uid,
                        skill_id,
                    },
                    cards: selected_cards(step, hand, enchant, duration, count)?,
                })
            });
    }
    for child in step
        .act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
    {
        visit(catalog, child, hand, choices);
    }
}

fn selected_cards(
    step: &FightStep,
    hand: &[CardInfo],
    enchant: i32,
    duration: i32,
    count: usize,
) -> Option<Vec<HandEnchantCard>> {
    let mut effects = step.act_effect.iter().filter(|effect| {
        effect.effect_type == Some(EffectType::Cardeffectchange as i32)
            && effect.team_type == Some(1)
    });
    let effect = effects.next()?;
    let indices = effect
        .reserve_str
        .as_deref()?
        .split('#')
        .map(|value| value.parse::<usize>().ok()?.checked_sub(1))
        .collect::<Option<Vec<_>>>()?;
    let expected = count.min(
        hand.iter()
            .filter(|card| !card.temp_card.unwrap_or_default())
            .count(),
    );
    if effects.next().is_some()
        || indices.is_empty()
        || indices.len() != expected
        || indices.len() != effect.card_info_list.len()
    {
        return None;
    }

    let mut seen = BTreeSet::new();
    indices
        .into_iter()
        .zip(&effect.card_info_list)
        .map(|(index, receipt)| {
            let card = hand.get(index)?;
            let uid = receipt.uid?;
            let skill = receipt.skill_id?;
            (seen.insert(index)
                && !card.temp_card.unwrap_or_default()
                && card.uid == Some(uid)
                && card.skill_id == Some(skill)
                && receipt.enchants.iter().any(|observed| {
                    observed.enchant_id == Some(enchant) && observed.duration == Some(duration)
                }))
            .then_some(HandEnchantCard {
                index,
                uid,
                skill_id: skill,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
