use std::collections::{BTreeMap, BTreeSet};

use battle::tooling::{
    replay::{
        BulletCharge, BulletConditionRoll, ConditionRandomChoice, ReplayBattle, counted_bullet_act,
        loaded_passive_skills,
    },
    scan::{
        ParsedConditionKind, SkillEffectCatalog, SkillEffectSlot, behavior::registry::BehaviorKind,
    },
};
use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

mod observability;

#[derive(Clone, Copy)]
struct ChargeObservation {
    key: BulletCharge,
    remaining: Option<(i64, i32)>,
}

struct Occurrence<'a> {
    charge: ChargeObservation,
    parent: &'a FightStep,
    root_index: usize,
    rolls: Vec<BulletConditionRoll>,
}

struct OwnerMoxieState<'a> {
    moxie_max: Option<i32>,
    passives: &'a [i32],
    initial_buffs: Vec<i32>,
}

pub(super) fn choices(
    runtime: &ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<BulletConditionRoll> {
    observed_choices(catalog, round, runtime.uses_current_round_setup(), |uid| {
        OwnerMoxieState {
            moxie_max: runtime.ex_point_maximum(uid),
            passives: loaded_passive_skills(runtime, uid),
            initial_buffs: runtime
                .entity_info(uid)
                .map(|entity| {
                    entity
                        .buffs
                        .into_iter()
                        .filter_map(|buff| buff.buff_id)
                        .collect()
                })
                .unwrap_or_default(),
        }
    })
}

fn observed_choices<'a>(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    import_repeated: bool,
    owner_state: impl Fn(i64) -> OwnerMoxieState<'a>,
) -> Vec<BulletConditionRoll> {
    let mut observed = BTreeMap::new();
    for (root_index, step) in round.fight_step.iter().enumerate() {
        visit(catalog, step, root_index, &mut observed);
    }
    let mut rolls = Vec::new();
    for occurrences in observed.values() {
        match occurrences.as_slice() {
            [only] => rolls.extend(only.rolls.iter().copied()),
            repeated if import_repeated => {
                rolls.extend(repeated_rolls(catalog, round, repeated));
            }
            _ => {}
        }
    }
    if import_repeated {
        for missed in observability::moxie::misses(catalog, round, &observed, owner_state) {
            if !rolls.iter().any(|attributed| {
                attributed.charge == missed.charge
                    && attributed.remaining_count == missed.remaining_count
            }) {
                rolls.push(missed);
            }
        }
    }
    rolls
}

fn children(step: &FightStep) -> impl Iterator<Item = &FightStep> + Clone {
    step.act_effect
        .iter()
        .filter_map(|effect| effect.fight_step.as_ref())
}

fn visit<'a>(
    catalog: &SkillEffectCatalog,
    step: &'a FightStep,
    root_index: usize,
    observed: &mut BTreeMap<BulletCharge, Vec<Occurrence<'a>>>,
) {
    let single_charge = children(step)
        .filter(|child| observed_charge(step, child).is_some())
        .count()
        == 1;
    for child in children(step) {
        if let Some(mut charge) = observed_charge(step, child) {
            let rolls = if single_charge {
                children(step)
                    .filter_map(|child| observed_roll(catalog, child, charge.key))
                    .collect()
            } else {
                charge.remaining = None;
                Vec::new()
            };
            observed.entry(charge.key).or_default().push(Occurrence {
                charge,
                parent: step,
                root_index,
                rolls,
            });
        }
        visit(catalog, child, root_index, observed);
    }
}

fn ordered_spends(occurrences: &[Occurrence<'_>]) -> Option<Vec<(i64, i32)>> {
    let spends = occurrences
        .iter()
        .map(|occurrence| occurrence.charge.remaining)
        .collect::<Option<Vec<_>>>()?;
    if occurrences
        .iter()
        .any(|occurrence| occurrence.rolls.len() > 1)
        || !spends.windows(2).all(|both| {
            let [(earlier_uid, earlier_count), (later_uid, later_count)] = both else {
                return false;
            };
            earlier_uid == later_uid && earlier_count > later_count
        })
    {
        return None;
    }
    Some(spends)
}

fn repeated_rolls(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    occurrences: &[Occurrence<'_>],
) -> Vec<BulletConditionRoll> {
    let Some(spends) = ordered_spends(occurrences) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    let mut last_pass = None;
    for (occurrence, (_, remaining_count)) in occurrences.iter().zip(spends) {
        if let Some(pass) = occurrence.rolls.first() {
            last_pass = Some((occurrence, pass.reaction));
            result.push(BulletConditionRoll {
                remaining_count: Some(remaining_count),
                ..*pass
            });
        } else if let Some((earlier, pass)) = last_pass
            && observability::can_exclude_reward(catalog, round, earlier, occurrence, pass)
        {
            result.push(BulletConditionRoll {
                charge: occurrence.charge.key,
                remaining_count: Some(remaining_count),
                reaction: ConditionRandomChoice { roll: 999, ..pass },
            });
        }
    }
    result
}

fn observed_charge(parent: &FightStep, child: &FightStep) -> Option<ChargeObservation> {
    if parent.act_type != Some(ActType::Skill as i32)
        || child.act_type != Some(ActType::Effect as i32)
    {
        return None;
    }
    let action_skill_id = parent.act_id.filter(|&id| id > 0)?;
    let owner_uid = parent.from_id.filter(|&uid| uid != 0)?;
    let target_uid = parent.to_id.filter(|&uid| uid != 0 && uid != owner_uid)?;
    if child.from_id != Some(owner_uid) || child.to_id != Some(owner_uid) {
        return None;
    }
    let buff_id = child.act_id.filter(|&id| id > 0)?;
    let act_id = counted_bullet_act(config::configs::get(), buff_id)?;
    let [change] = child.act_effect.as_slice() else {
        return None;
    };
    let buff = change.buff.as_ref()?;
    if change.target_id != Some(owner_uid)
        || buff.from_uid != Some(owner_uid)
        || buff.buff_id != Some(buff_id)
        || !matches!(
            change
                .effect_type
                .and_then(|value| EffectType::try_from(value).ok()),
            Some(EffectType::Buffupdate | EffectType::Buffdel)
        )
    {
        return None;
    }
    let remaining = (change.effect_type == Some(EffectType::Buffupdate as i32))
        .then_some(buff.uid.zip(buff.count))
        .flatten()
        .filter(|&(uid, count)| uid > 0 && count > 0);
    Some(ChargeObservation {
        key: BulletCharge {
            action_skill_id,
            owner_uid,
            target_uid,
            buff_id,
            act_id,
        },
        remaining,
    })
}

fn observed_roll(
    catalog: &SkillEffectCatalog,
    child: &FightStep,
    charge: BulletCharge,
) -> Option<BulletConditionRoll> {
    if child.act_type != Some(ActType::Skill as i32)
        || child.from_id != Some(charge.owner_uid)
        || child.to_id != Some(charge.target_uid)
        || child.card_index.unwrap_or_default() != 0
    {
        return None;
    }
    let skill_id = child.act_id?;
    let effect = catalog.get(skill_id)?;
    if !catalog.issues(skill_id).is_empty() {
        return None;
    }
    let opcodes = effect.slots.iter()
        .filter(|slot| slot.conditions.iter().any(|condition| {
            matches!(condition.kind, ParsedConditionKind::BuffFeatureTriggered { act_id } if act_id == charge.act_id)
        }) && has_reward(child, slot, charge.owner_uid))
        .flat_map(|slot| slot.conditions.iter())
        .filter_map(|condition| match condition.kind {
            ParsedConditionKind::Random { threshold } if (1..1000).contains(&threshold) => Some(condition.opcode),
            _ => None,
        })
        .collect::<BTreeSet<_>>();
    if opcodes.len() != 1 {
        return None;
    }
    Some(BulletConditionRoll {
        charge,
        remaining_count: None,
        reaction: ConditionRandomChoice {
            skill_id,
            source_uid: charge.owner_uid,
            opcode: opcodes.into_iter().next()?,
            roll: 0,
        },
    })
}

fn has_reward(child: &FightStep, slot: &SkillEffectSlot, owner: i64) -> bool {
    child.act_effect.iter().any(|effect| {
        if effect.target_id != Some(owner) {
            return false;
        }
        match slot.behavior.spec.kind {
            BehaviorKind::AddExPoint => {
                effect.effect_type == Some(EffectType::Expointchange as i32)
                    && effect.config_effect == Some(slot.behavior.config_effect)
                    && effect.effect_num == slot.behavior.arg(0)
            }
            BehaviorKind::AddBuff => {
                matches!(
                    effect
                        .effect_type
                        .and_then(|value| EffectType::try_from(value).ok()),
                    Some(EffectType::Buffadd | EffectType::Buffupdate)
                ) && effect.buff.as_ref().is_some_and(|buff| {
                    buff.from_uid == Some(owner) && buff.buff_id == slot.behavior.arg(0)
                })
            }
            _ => false,
        }
    })
}

#[cfg(test)]
#[path = "bullet_chance/tests.rs"]
mod tests;
