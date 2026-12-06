use super::{conduit_holders, configured_grants, receipt_uid, round_start};
use battle::tooling::{
    replay::ConditionOutcomes,
    scan::{ConditionDriver, SetupStage, SkillEffectCatalog, behavior::classify::BehaviorKind},
};
use sonettobuf::{ActEffect, Fight, FightRound, FightStep, effect_type_enum::EffectType};

struct HolderReceipts<'a> {
    uid: i64,
    effects: Vec<&'a ActEffect>,
}

pub(in super::super) fn opening_outcomes(
    catalog: &SkillEffectCatalog,
    fight: &Fight,
    round: &FightRound,
) -> Vec<ConditionOutcomes> {
    let conduit = conduit_holders(round);
    let mut groups = round
        .fight_step
        .iter()
        .take_while(|step| {
            !step.act_effect.iter().any(|effect| {
                matches!(
                    effect
                        .effect_type
                        .and_then(|value| EffectType::try_from(value).ok()),
                    Some(EffectType::Changeround | EffectType::Enterfightdeal)
                )
            })
        })
        .enumerate()
        .filter_map(|(index, step)| {
            if step.act_id.unwrap_or_default() != 0 || step.from_id.unwrap_or_default() != 0 {
                return None;
            }
            let mut holders = Vec::<HolderReceipts>::new();
            for effect in &step.act_effect {
                if effect.effect_type != Some(EffectType::Fightstep as i32) {
                    return None;
                }
                let holder = holder_receipts(catalog, effect.fight_step.as_ref()?)?;
                if (!holder.effects.is_empty() && !conduit.contains(&holder.uid))
                    || holders.iter().any(|known| known.uid == holder.uid)
                {
                    return None;
                }
                holders.push(holder);
            }
            holders
                .iter()
                .any(|holder| !holder.effects.is_empty())
                .then_some((index, holders))
        });
    let (Some((index, holders)), None) = (groups.next(), groups.next()) else {
        return Vec::new();
    };
    let mut choices = Vec::new();
    for rule in configured_grants(catalog) {
        for entity in fight.attacker.iter().flat_map(|team| &team.entitys) {
            let Some(uid) = entity.uid.filter(|uid| conduit.contains(uid)) else {
                continue;
            };
            let count = rule.count(entity, true);
            let receipts = holders
                .iter()
                .find(|holder| holder.uid == uid)
                .map_or(&[][..], |holder| holder.effects.as_slice());
            if count > 0
                && let Some(passes) = round_start::passes_from_receipts(
                    round,
                    index,
                    receipts,
                    entity,
                    rule.amount,
                    count,
                )
            {
                choices.push(rule.outcomes(uid, passes, count));
            }
        }
    }
    choices
}

fn holder_receipts<'a>(
    catalog: &SkillEffectCatalog,
    step: &'a FightStep,
) -> Option<HolderReceipts<'a>> {
    if step.act_id.unwrap_or_default() != 0 || step.from_id.unwrap_or_default() != 0 {
        return None;
    }
    let mut uid = None;
    let mut effects = Vec::new();
    for effect in &step.act_effect {
        let target = if let Some(target) = receipt_uid(effect) {
            effects.push(effect);
            target
        } else {
            opening_setup_owner(catalog, effect.fight_step.as_ref()?)?
        };
        if uid.is_some_and(|known| known != target) {
            return None;
        }
        uid = Some(target);
    }
    Some(HolderReceipts { uid: uid?, effects })
}

fn opening_setup_owner(catalog: &SkillEffectCatalog, step: &FightStep) -> Option<i64> {
    let skill = step.act_id.filter(|id| *id > 0)?;
    let source = step.from_id.filter(|uid| *uid != 0)?;
    let effect = catalog.get(skill)?;
    (!effect.slots.is_empty()
        && catalog.issues(skill).is_empty()
        && effect.slots.iter().all(|slot| {
            slot.behavior.spec.kind == BehaviorKind::AddBuff
                && slot.compiled_route.as_ref().is_ok_and(|route| {
                    !route.branches.is_empty()
                        && route.branches.iter().all(|branch| {
                            matches!(branch.driver, Some(ConditionDriver::Setup(setup))
                        if setup.stage == SetupStage::RoundStartCondition && setup.priority == 101)
                        })
                })
        }))
    .then_some(source)
}

pub(super) fn credited_points(receipts: &[&ActEffect], before: &[FightStep]) -> Option<i64> {
    let mut points = 0_i64;
    let mut bank = None;
    for effect in receipts {
        if let Some(gain) = round_start::gauge_gain(effect) {
            points += i64::from(gain);
        } else {
            let (key, balance) = round_start::bank_balance(effect)?;
            if bank.is_some_and(|(previous_key, _)| key != previous_key) {
                return None;
            }
            bank = Some((key, balance));
        }
    }
    if let Some((key, balance)) = bank {
        let initial = before
            .iter()
            .rev()
            .find_map(|step| round_start::previous_balance(step, key))?;
        points += i64::from(balance) - i64::from(initial);
    }
    Some(points)
}
