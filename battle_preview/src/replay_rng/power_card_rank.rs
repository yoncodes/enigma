use std::collections::HashMap;

use battle::tooling::{
    replay::{ConfiguredRuleKey, PaidCardRankChoice},
    scan::{SkillEffectCatalog, behavior},
};
use sonettobuf::{FightStep, effect_type_enum::EffectType};

const PAID_RANK_UP: i32 = 50034;
const EUREKA_POWER: i32 = 1;

pub(super) fn choices(
    catalog: &SkillEffectCatalog,
    steps: &[FightStep],
) -> Vec<PaidCardRankChoice> {
    fn visit(
        catalog: &SkillEffectCatalog,
        step: &FightStep,
        casts: &mut HashMap<i64, Option<Vec<PaidCardRankChoice>>>,
    ) {
        if let Some((owner, choices)) = observed_cast(catalog, step) {
            casts
                .entry(owner)
                .and_modify(|previous| *previous = None)
                .or_insert(choices);
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(catalog, child, casts);
        }
    }

    let mut casts = HashMap::new();
    for step in steps {
        visit(catalog, step, &mut casts);
    }
    casts.into_values().flatten().flatten().collect()
}

fn observed_cast(
    catalog: &SkillEffectCatalog,
    step: &FightStep,
) -> Option<(i64, Option<Vec<PaidCardRankChoice>>)> {
    let mut upgrades = step
        .act_effect
        .iter()
        .enumerate()
        .filter(|(_, effect)| {
            effect.effect_type == Some(EffectType::Cardlevelchange as i32)
                && effect.config_effect == Some(PAID_RANK_UP)
        })
        .peekable();
    upgrades.peek()?;

    let owner_uid = step.from_id.filter(|uid| *uid != 0)?;
    let producer_id = step.act_id?;
    let effect = catalog.get(producer_id)?;
    let mut slots = effect.slots.iter().filter(|slot| {
        let key = &slot.behavior.spec.key;
        key.opcode == PAID_RANK_UP && key.type_name == "ConsumePowerUpgradeSkillCard"
    });
    let slot = slots.next()?;
    let [rank_one_cost, rank_two_cost] = slot.behavior.args.as_slice() else {
        return Some((owner_uid, None));
    };
    if slots.next().is_some() || !behavior::is_slot_supported(slot) {
        return Some((owner_uid, None));
    }

    let definition = behavior::registry::find(&slot.behavior)?;
    let rule = ConfiguredRuleKey::new(slot.behavior.effect_id, slot.behavior.slot, definition.key);
    let choices = upgrades
        .map(|(index, upgrade)| {
            let debit = step.act_effect.get(index.checked_sub(1)?)?;
            let cost = debit.effect_num?.checked_neg()?;
            if debit.effect_type != Some(EffectType::Powerchange as i32)
                || debit.config_effect != Some(EUREKA_POWER)
                || debit.target_id != Some(owner_uid)
                || (cost != *rank_one_cost && cost != *rank_two_cost)
                || upgrade.entity.as_ref()?.uid != Some(owner_uid)
            {
                return None;
            }
            let index = upgrade.target_id?.checked_sub(1)?;
            Some(PaidCardRankChoice {
                rule,
                producer_id,
                owner_uid,
                hand_index: usize::try_from(index).ok()?,
                cost,
                next_skill_id: upgrade.effect_num.filter(|skill_id| *skill_id > 0)?,
            })
        })
        .collect();
    Some((owner_uid, choices))
}

#[cfg(test)]
#[path = "power_card_rank/tests.rs"]
mod tests;
