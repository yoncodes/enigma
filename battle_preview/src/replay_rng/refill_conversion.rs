use battle::tooling::replay::{RefillConversionChoice, RefilledCardSource, ReplayBattle};
use sonettobuf::{
    ActEffect, FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType,
};

pub(super) fn choices(runtime: &ReplayBattle, round: &FightRound) -> Vec<RefillConversionChoice> {
    let mut batches = round.fight_step.windows(3).filter_map(|steps| {
        let [deal, deck_count, conversion] = steps else {
            return None;
        };
        (contains(deal, EffectType::Dealcard2)
            && deck_count
                .act_effect
                .iter()
                .any(|effect| is_type(effect, EffectType::Carddecknum))
            && conversion
                .act_effect
                .first()
                .is_some_and(|effect| is_type(effect, EffectType::Cardaconvertcardb)))
        .then_some((deal, deck_count, conversion))
    });
    let Some((deal, deck_count, conversion)) = batches.next() else {
        return Vec::new();
    };
    if batches.next().is_some()
        || round.team_a_cards2.is_empty()
        || !is_deal_frame(deal)
        || conversion.act_type != Some(ActType::Effect as i32)
    {
        return Vec::new();
    }
    let Some(raw_compositions) = raw_compositions(deck_count) else {
        return Vec::new();
    };
    let Some(sources) = runtime.observed_refill_sources(
        &round.before_cards2,
        &round.team_a_cards2,
        raw_compositions,
    ) else {
        return Vec::new();
    };
    batch(conversion, &sources).unwrap_or_default()
}

fn is_deal_frame(step: &FightStep) -> bool {
    step.act_type == Some(ActType::Effect as i32)
        && matches!(
            step.act_effect.as_slice(),
            [round_end, phase_end, deal]
                if is_type(round_end, EffectType::Roundend)
                    && is_type(phase_end, EffectType::Smallroundend)
                    && is_type(deal, EffectType::Dealcard2)
        )
}

fn raw_compositions(step: &FightStep) -> Option<usize> {
    let (deck_count, settlements) = step.act_effect.split_last()?;
    if step.act_type != Some(ActType::Effect as i32)
        || !is_type(deck_count, EffectType::Carddecknum)
        || deck_count.team_type != Some(1)
        || deck_count.card_info.is_some()
        || !deck_count.card_info_list.is_empty()
    {
        return None;
    }
    let mut count = 0;
    for effect in settlements {
        if effect.card_info.is_some() || !effect.card_info_list.is_empty() {
            return None;
        }
        if is_type(effect, EffectType::Cardscompose) {
            count += 1;
        } else if !is_type(effect, EffectType::Expointchange) {
            return None;
        }
    }
    Some(count)
}

fn batch(
    step: &FightStep,
    sources: &[(usize, RefilledCardSource)],
) -> Option<Vec<RefillConversionChoice>> {
    let mut choices = Vec::new();
    let mut composing = false;
    for effect in &step.act_effect {
        if is_type(effect, EffectType::Expointchange) || is_type(effect, EffectType::Cardscompose) {
            composing = true;
            continue;
        }
        if composing
            || !is_type(effect, EffectType::Cardaconvertcardb)
            || effect.config_effect != Some(0)
            || effect.buff_act_id != Some(0)
            || effect.reserve_id != Some(0)
            || effect.team_type != Some(1)
        {
            return None;
        }
        let card = effect.card_info.as_ref()?;
        let hand_index = usize::try_from(effect.effect_num?).ok()?.checked_sub(1)?;
        let target_uid = card.uid?;
        let skill_id = card.skill_id?;
        if target_uid == 0
            || skill_id <= 0
            || effect.target_id != Some(target_uid)
            || card.temp_card.unwrap_or_default()
            || choices
                .iter()
                .any(|choice: &RefillConversionChoice| choice.hand_index == hand_index)
        {
            return None;
        }
        let source = sources.iter().find(|(index, _)| *index == hand_index)?.1;
        if source.owner_uid == target_uid {
            return None;
        }
        choices.push(RefillConversionChoice {
            hand_index,
            source,
            target_uid,
            skill_id,
        });
    }
    Some(choices)
}

fn contains(step: &FightStep, kind: EffectType) -> bool {
    step.act_effect.iter().any(|effect| is_type(effect, kind))
}

fn is_type(effect: &ActEffect, kind: EffectType) -> bool {
    effect.effect_type == Some(kind as i32) && effect.fight_step.is_none()
}

#[cfg(test)]
mod tests;
