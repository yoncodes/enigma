use std::collections::BTreeMap;

use battle::tooling::{
    replay::{BulletCharge, BulletConditionRoll, ConditionRandomChoice},
    scan::{
        ConditionCompare, ParsedConditionKind, SkillEffectCatalog,
        behavior::registry::BehaviorKind,
        buff_act::registry::{BuffActKind, resolve_feature},
    },
};
use sonettobuf::{ActEffect, FightRound, effect_type_enum::EffectType, fight_step::ActType};

use super::super::{Occurrence, children, has_reward, ordered_spends};
use super::{closing_moxie, effects_preserve, includes_step, preserves_moxie, self_bullet_reward};

pub(in super::super) fn misses(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    observed: &BTreeMap<BulletCharge, Vec<Occurrence<'_>>>,
    moxie_max: impl Fn(i64) -> Option<i32>,
) -> Vec<BulletConditionRoll> {
    if round.is_finish != Some(false) || round.next_round_begin_step.is_empty() {
        return Vec::new();
    }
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
            let points = closing_moxie(round, owner)?;
            let room = moxie_max(owner)?.checked_sub(points)?;
            if points < 0 || room <= 0 {
                return None;
            }
            let mut witnesses = complete.iter().filter_map(|witness| {
                witnessed_moxie(catalog, round, missed, witness, points, room)
            });
            let pass = witnesses.next()?;
            if witnesses.any(|other| other != pass)
                || !round
                    .fight_step
                    .iter()
                    .chain(&round.next_round_begin_step)
                    .all(|step| effects_preserve(step, owner, positive_moxie_only))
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

fn positive_moxie_only(effect: &ActEffect, kind: EffectType) -> bool {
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
    let game = config::configs::get();
    effect
        .buff
        .as_ref()
        .and_then(|buff| game.skill_buff.get(buff.buff_id?))
        .is_some_and(|row| {
            row.features
                .split('|')
                .filter(|raw| !raw.is_empty())
                .all(|raw| {
                    resolve_feature(Some(game), raw)
                        .and_then(|feature| feature.kind)
                        .is_some_and(|kind| {
                            !matches!(
                                kind,
                                BuffActKind::PassiveSkillInvalid
                                    | BuffActKind::AddPassiveSkills
                                    | BuffActKind::AddPassiveSkillByLayer
                                    | BuffActKind::ExPointCantAdd
                                    | BuffActKind::TransferAddExPoint
                                    | BuffActKind::ExPointMaxAdd
                                    | BuffActKind::SpExPointMaxAdd
                            )
                        })
                })
        })
}
