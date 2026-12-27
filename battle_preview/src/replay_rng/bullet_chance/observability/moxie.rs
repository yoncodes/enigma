use std::collections::{BTreeMap, BTreeSet};

use battle::tooling::{
    replay::{BulletCharge, BulletConditionRoll, ConditionRandomChoice},
    scan::{
        ConditionCompare, ParsedCondition, ParsedConditionKind, SkillEffectCatalog,
        behavior::registry::BehaviorKind,
        buff_act::registry::{BuffActKind, resolve_feature},
    },
};
use sonettobuf::{ActEffect, FightRound, effect_type_enum::EffectType, fight_step::ActType};

use super::super::{Occurrence, OwnerMoxieState, children, has_reward, ordered_spends};
use super::{closing_moxie, effects_preserve, includes_step, preserves_moxie, self_bullet_reward};

pub(in super::super) fn misses<'a>(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    observed: &BTreeMap<BulletCharge, Vec<Occurrence<'_>>>,
    owner_state: impl Fn(i64) -> OwnerMoxieState<'a>,
) -> Vec<BulletConditionRoll> {
    let complete = observed
        .values()
        .filter(|occurrences| ordered_spends(occurrences).is_some())
        .flatten()
        .collect::<Vec<_>>();
    complete
        .iter()
        .filter(|missed| missed.rolls.is_empty())
        .filter_map(|missed| {
            let owner = missed.charge.key.owner_uid;
            let state = owner_state(owner);
            let points = closing_moxie(round, owner)?;
            let room = state.moxie_max?.checked_sub(points)?;
            if points < 0
                || room <= 0
                || !state
                    .initial_buffs
                    .iter()
                    .all(|&buff_id| buff_preserves_moxie(catalog, buff_id, 0))
            {
                return None;
            }
            let mut witnesses = complete.iter().filter_map(|witness| {
                witnessed_moxie(catalog, round, missed, witness, points, room)
            });
            let pass = match witnesses.next() {
                Some(first) => {
                    if witnesses.any(|other| other != first) {
                        return None;
                    }
                    first
                }
                None => {
                    loaded_moxie_reaction(catalog, round, missed, state.passives, points, room)?
                }
            };
            if !round
                .fight_step
                .iter()
                .chain(&round.next_round_begin_step)
                .all(|step| {
                    effects_preserve(step, owner, |effect, kind| {
                        positive_moxie_only(catalog, effect, kind)
                    })
                })
            {
                return None;
            }
            Some(BulletConditionRoll {
                charge: missed.charge.key,
                remaining_count: missed.charge.remaining.map(|(_, count)| count),
                reaction: ConditionRandomChoice { roll: 999, ..pass },
            })
        })
        .collect()
}

fn witnessed_moxie(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    missed: &Occurrence<'_>,
    witness: &Occurrence<'_>,
    points: i32,
    room: i32,
) -> Option<ConditionRandomChoice> {
    let [observed] = witness.rolls.as_slice() else {
        return None;
    };
    let (missed_uid, missed_count) = missed.charge.remaining?;
    let (witness_uid, witness_count) = witness.charge.remaining?;
    let charge = missed.charge.key;
    if missed_uid != witness_uid
        || missed_count.cmp(&witness_count) != witness.root_index.cmp(&missed.root_index)
        || missed_count == witness_count
        || charge
            != (BulletCharge {
                action_skill_id: charge.action_skill_id,
                target_uid: charge.target_uid,
                ..witness.charge.key
            })
    {
        return None;
    }
    let reaction = |step: &sonettobuf::FightStep| {
        step.act_type == Some(ActType::Skill as i32)
            && step.act_id == Some(observed.reaction.skill_id)
            && step.from_id == Some(charge.owner_uid)
    };
    if includes_step(&round.fight_step[missed.root_index], &reaction) {
        return None;
    }
    let effect = catalog.get(observed.reaction.skill_id)?;
    let mut eligible = effect.slots.iter().filter(|slot| {
        slot.behavior.spec.kind == BehaviorKind::AddExPoint
            && slot.behavior.arg(0).is_some_and(|amount| (1..=room).contains(&amount))
            && self_bullet_reward(slot, charge.act_id, observed.reaction.opcode)
            && slot.conditions.iter().any(|condition| {
                matches!(condition.kind, ParsedConditionKind::ExPoint { compare: ConditionCompare::LessThanOrEqual, threshold } if points <= threshold)
            })
            && children(witness.parent)
                .any(|step| reaction(step) && has_reward(step, slot, charge.owner_uid))
    });
    eligible.next().filter(|_| eligible.next().is_none())?;
    Some(observed.reaction)
}

fn loaded_moxie_reaction(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    missed: &Occurrence<'_>,
    passives: &[i32],
    points: i32,
    room: i32,
) -> Option<ConditionRandomChoice> {
    missed.charge.remaining?;
    let charge = missed.charge.key;
    let mut candidates = BTreeSet::new();
    let mut seen_skills = BTreeSet::new();
    for &skill_id in passives {
        if !seen_skills.insert(skill_id) {
            continue;
        }
        let Some(effect) = catalog.get(skill_id) else {
            continue;
        };
        if !catalog.issues(skill_id).is_empty() {
            if effect
                .slots
                .iter()
                .any(|slot| conditions_mention_bullet(&slot.conditions))
            {
                return None;
            }
            continue;
        }
        let mut skill_opcodes = BTreeSet::new();
        for slot in &effect.slots {
            if slot.behavior.spec.kind != BehaviorKind::AddExPoint
                || !slot
                    .behavior
                    .arg(0)
                    .is_some_and(|amount| (1..=room).contains(&amount))
                || !slot.conditions.iter().any(|condition| {
                    matches!(
                        condition.kind,
                        ParsedConditionKind::ExPoint {
                            compare: ConditionCompare::LessThanOrEqual,
                            threshold
                        } if points <= threshold
                    )
                })
            {
                continue;
            }
            let random_opcodes = slot
                .conditions
                .iter()
                .filter_map(|condition| match condition.kind {
                    ParsedConditionKind::Random { threshold } if (1..1000).contains(&threshold) => {
                        Some(condition.opcode)
                    }
                    _ => None,
                })
                .collect::<BTreeSet<_>>();
            if random_opcodes.len() == 1 {
                let opcode = random_opcodes.into_iter().next()?;
                if self_bullet_reward(slot, charge.act_id, opcode) {
                    skill_opcodes.insert(opcode);
                }
            }
        }
        if skill_opcodes.is_empty() {
            continue;
        }
        if skill_opcodes.len() > 1 {
            return None;
        }
        candidates.insert((skill_id, skill_opcodes.into_iter().next()?));
    }
    if candidates.len() != 1 {
        return None;
    }
    let (skill_id, opcode) = candidates.into_iter().next()?;
    let reaction = |step: &sonettobuf::FightStep| {
        step.act_type == Some(ActType::Skill as i32)
            && step.act_id == Some(skill_id)
            && step.from_id == Some(charge.owner_uid)
    };
    if includes_step(&round.fight_step[missed.root_index], &reaction) {
        return None;
    }
    Some(ConditionRandomChoice {
        skill_id,
        source_uid: charge.owner_uid,
        opcode,
        roll: 0,
    })
}

fn positive_moxie_only(catalog: &SkillEffectCatalog, effect: &ActEffect, kind: EffectType) -> bool {
    if kind == EffectType::Expointchange {
        return effect.effect_num.is_some_and(|amount| amount > 0);
    }
    if !preserves_moxie(effect, kind) {
        return false;
    }
    if !matches!(
        kind,
        EffectType::Buffadd | EffectType::Buffupdate | EffectType::Buffdel
    ) {
        return true;
    }
    effect
        .buff
        .as_ref()
        .and_then(|buff| buff.buff_id)
        .is_some_and(|buff_id| buff_preserves_moxie(catalog, buff_id, 0))
}

fn buff_preserves_moxie(catalog: &SkillEffectCatalog, buff_id: i32, depth: usize) -> bool {
    if depth >= 4 {
        return false;
    }
    let game = config::configs::get();
    game.skill_buff.get(buff_id).is_some_and(|row| {
        row.features
            .split('|')
            .filter(|raw| !raw.is_empty())
            .all(|raw| {
                resolve_feature(Some(game), raw).is_some_and(|feature| match feature.kind {
                    Some(
                        BuffActKind::PassiveSkillInvalid
                        | BuffActKind::ExPointCantAdd
                        | BuffActKind::TransferAddExPoint
                        | BuffActKind::ExPointMaxAdd
                        | BuffActKind::SpExPointMaxAdd,
                    )
                    | None => false,
                    Some(BuffActKind::AddPassiveSkills) => {
                        feature.arguments_supported
                            && !feature.args.is_empty()
                            && feature.args.iter().all(|&skill_id| {
                                added_passive_preserves_moxie(catalog, skill_id, depth + 1)
                            })
                    }
                    Some(BuffActKind::AddPassiveSkillByLayer) => {
                        feature.arguments_supported
                            && feature.args.get(1).copied().is_some_and(|skill_id| {
                                added_passive_preserves_moxie(catalog, skill_id, depth + 1)
                            })
                    }
                    Some(BuffActKind::SubBuff) => {
                        feature.arguments_supported
                            && feature.args.first().copied().is_some_and(|sub_buff_id| {
                                buff_preserves_moxie(catalog, sub_buff_id, depth + 1)
                            })
                    }
                    Some(_) => true,
                })
            })
    })
}

fn added_passive_preserves_moxie(
    catalog: &SkillEffectCatalog,
    skill_id: i32,
    depth: usize,
) -> bool {
    let Some(effect) = catalog.get(skill_id) else {
        return false;
    };
    if !catalog.issues(skill_id).is_empty() {
        return false;
    }
    effect.slots.iter().all(|slot| {
        !conditions_mention_bullet(&slot.conditions)
            && match slot.behavior.spec.kind {
                BehaviorKind::AddBuff => slot
                    .behavior
                    .arg(0)
                    .is_some_and(|buff_id| buff_preserves_moxie(catalog, buff_id, depth + 1)),
                BehaviorKind::AttrFix
                | BehaviorKind::BulletCritRateAlter
                | BehaviorKind::CritRateAlter
                | BehaviorKind::CritRateAlter2
                | BehaviorKind::MustCrit
                | BehaviorKind::SkillRateUp
                | BehaviorKind::SkillRateUp1
                | BehaviorKind::SkillRateUp2 => true,
                _ => false,
            }
    })
}

fn conditions_mention_bullet(conditions: &[ParsedCondition]) -> bool {
    conditions.iter().any(|condition| match &condition.kind {
        ParsedConditionKind::BuffFeatureTriggered { .. } => true,
        ParsedConditionKind::Any(groups) => {
            groups.iter().any(|group| conditions_mention_bullet(group))
        }
        _ => false,
    })
}
