use battle::tooling::{
    replay::{ConditionRandomChoice, ExPointKind, configured_buff_layer_limit},
    scan::{
        ConditionCompare, ParsedConditionKind, SOURCE_TARGET_CODE, SkillEffectCatalog,
        SkillEffectSlot,
        behavior::registry::BehaviorKind,
        buff_act::registry::{BuffActKind, resolve_feature},
    },
};
use sonettobuf::{
    ActEffect, FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType,
};

use super::{Occurrence, children, has_reward};

pub(super) mod moxie;

pub(super) fn can_exclude_reward(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    earlier: &Occurrence<'_>,
    missed: &Occurrence<'_>,
    pass: ConditionRandomChoice,
) -> bool {
    let owner = pass.source_uid;
    let root = &round.fight_step[missed.root_index];
    let is_reaction = |step: &FightStep| {
        step.act_type == Some(ActType::Skill as i32)
            && step.from_id == Some(owner)
            && step.act_id == Some(pass.skill_id)
    };
    if includes_step(root, &is_reaction) {
        return false;
    }
    let Some(points) = closing_moxie(round, owner) else {
        return false;
    };
    if round.fight_step[missed.root_index..]
        .iter()
        .chain(&round.next_round_begin_step)
        .any(|step| !effects_preserve(step, owner, preserves_moxie))
        || round.fight_step[earlier.root_index..=missed.root_index]
            .iter()
            .any(|step| !effects_preserve(step, owner, preserves_passive))
    {
        return false;
    }

    let Some(effect) = catalog.get(pass.skill_id) else {
        return false;
    };
    let mut rewards = effect.slots.iter().filter_map(|slot| {
        let buff_id = layered_reward(slot, missed.charge.key.act_id, pass.opcode, points)?;
        children(earlier.parent)
            .any(|step| is_reaction(step) && has_reward(step, slot, owner))
            .then_some(buff_id)
    });
    let Some(buff_id) = rewards.next().filter(|_| rewards.next().is_none()) else {
        return false;
    };
    observed_layer_room(missed.parent, owner, buff_id)
}

fn layered_reward(slot: &SkillEffectSlot, act_id: i32, opcode: i32, points: i32) -> Option<i32> {
    if slot.behavior.spec.kind != BehaviorKind::AddBuff
        || !self_bullet_reward(slot, act_id, opcode)
        || !slot.conditions.iter().any(|condition| {
            matches!(condition.kind, ParsedConditionKind::ExPoint { compare: ConditionCompare::GreaterThanOrEqual, threshold } if points >= threshold)
        })
    {
        return None;
    }
    slot.behavior.arg(0)
}

fn closing_moxie(round: &FightRound, owner: i64) -> Option<i32> {
    let mut points = round
        .ex_point_info
        .iter()
        .filter(|state| state.uid == Some(owner));
    let state = points.next().filter(|_| points.next().is_none())?;
    state.ex_point.filter(|_| {
        state.ex_point_type.unwrap_or_default() == ExPointKind::Common.as_wire()
            && state.current_hp.is_some_and(|hp| hp > 0)
    })
}

fn self_bullet_reward(slot: &SkillEffectSlot, act_id: i32, opcode: i32) -> bool {
    slot.target.code == SOURCE_TARGET_CODE
        && slot.condition_target.code == SOURCE_TARGET_CODE
        && slot.compiled_route.is_ok()
        && !slot.target_from_condition
        && slot.limit <= 0
        && slot.round_limit <= 0
        && slot.conditions.len() == 3
        && slot.conditions.iter().any(|condition| {
            matches!(condition.kind, ParsedConditionKind::BuffFeatureTriggered { act_id: id } if id == act_id)
        })
        && slot.conditions.iter().any(|condition| {
            condition.opcode == opcode
                && matches!(condition.kind, ParsedConditionKind::Random { threshold } if (1..1000).contains(&threshold))
        })
}

fn observed_layer_room(parent: &FightStep, owner: i64, buff_id: i32) -> bool {
    let Some(limit) = configured_buff_layer_limit(buff_id) else {
        return false;
    };
    let mut changes = parent.act_effect.iter().rev().filter(|effect| {
        effect.target_id == Some(owner)
            && effect
                .buff
                .as_ref()
                .is_some_and(|buff| buff.buff_id == Some(buff_id))
    });
    let layer = |effect: &ActEffect| {
        let buff = effect.buff.as_ref()?;
        (effect.effect_type == Some(EffectType::Buffupdate as i32) && buff.from_uid == Some(owner))
            .then_some((buff.uid?, buff.layer?))
    };
    let Some((uid, final_layer)) = changes.next().and_then(layer) else {
        return false;
    };
    let Some((previous_uid, previous_layer)) = changes.next().and_then(layer) else {
        return false;
    };
    uid > 0
        && uid == previous_uid
        && final_layer > previous_layer
        && effects_preserve(parent, owner, |effect, kind| {
            kind != EffectType::Buffreject
                && effect
                    .buff
                    .as_ref()
                    .filter(|buff| buff.buff_id == Some(buff_id))
                    .is_none_or(|buff| {
                        kind == EffectType::Buffupdate
                            && buff.uid == Some(uid)
                            && buff.layer.is_some_and(|layer| (1..limit).contains(&layer))
                    })
        })
}

fn includes_step(step: &FightStep, predicate: &impl Fn(&FightStep) -> bool) -> bool {
    predicate(step) || children(step).any(|child| includes_step(child, predicate))
}

fn effects_preserve(
    step: &FightStep,
    owner: i64,
    preserves: impl Fn(&ActEffect, EffectType) -> bool + Copy,
) -> bool {
    step.act_effect.iter().all(|effect| {
        let targets_owner = effect.target_id == Some(owner)
            || effect.entity.as_ref().and_then(|entity| entity.uid) == Some(owner);
        (!targets_owner
            || effect
                .effect_type
                .and_then(|kind| EffectType::try_from(kind).ok())
                .is_some_and(|kind| {
                    !matches!(
                        kind,
                        EffectType::Dead | EffectType::Changehero | EffectType::Monsterchange
                    ) && preserves(effect, kind)
                }))
            && effect
                .fight_step
                .as_ref()
                .is_none_or(|child| effects_preserve(child, owner, preserves))
    })
}

fn preserves_moxie(_: &ActEffect, kind: EffectType) -> bool {
    !matches!(
        kind,
        EffectType::Expointfix
            | EffectType::Expointcantadd
            | EffectType::Expointadd
            | EffectType::Expointdel
            | EffectType::Expointmaxadd
            | EffectType::Expointchange
            | EffectType::Expointoverflowbank
    )
}

fn preserves_passive(effect: &ActEffect, kind: EffectType) -> bool {
    if !matches!(kind, EffectType::Buffadd | EffectType::Buffupdate) {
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
                        .is_some_and(|kind| kind != BuffActKind::PassiveSkillInvalid)
                })
        })
}
