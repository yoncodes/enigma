use crate::engine::{
    entity::attr::AttrId,
    event::payload::BattleEvent,
    manager::{
        buff::{BuffAmount, BuffCommand, BuffSetAmount},
        hp::HurtDamageFromType,
    },
    skill::rule::output::{BattleCommand, RuleOp},
};

use super::{BuffActFrameScope, BuffActFrameSource, BuffActRuleOp, registry::RuntimeContext};

struct Layout<'a> {
    attrs: &'a [i32],
    bases: &'a [i32],
    per_extra: &'a [i32],
    gains: &'a [i32],
}

// Keeps the four `#` lists apart by prefixing each with its length.
pub fn parse(raw_args: &[String]) -> Option<Vec<i32>> {
    if raw_args.len() != 4 {
        return None;
    }
    let mut parsed = Vec::new();
    for cell in raw_args {
        let values = cell
            .split(',')
            .map(|part| part.trim().parse::<i32>())
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        parsed.push(i32::try_from(values.len()).ok()?);
        parsed.extend(values);
    }
    Some(parsed)
}

fn decode(args: &[i32]) -> Option<Layout<'_>> {
    let mut rest = args;
    let mut lists: [&[i32]; 4] = [&[]; 4];
    for list in &mut lists {
        let (&len, tail) = rest.split_first()?;
        let (head, tail) = tail.split_at_checked(usize::try_from(len).ok()?)?;
        *list = head;
        rest = tail;
    }
    let [attrs, bases, per_extra, gains] = lists;
    rest.is_empty().then_some(Layout {
        attrs,
        bases,
        per_extra,
        gains,
    })
}

pub fn supports(args: &[i32]) -> bool {
    decode(args).is_some_and(|layout| {
        !layout.attrs.is_empty()
            && layout.attrs.len() == layout.bases.len()
            && layout.attrs.len() == layout.per_extra.len()
            && layout
                .attrs
                .iter()
                .all(|attr| AttrId::from_raw(*attr).is_some())
            && layout.gains.len() == 4
            && layout.gains.iter().all(|gain| *gain > 0)
    })
}

pub fn attribute_delta(values: &[i32], layer: i32, attr_id: AttrId) -> i32 {
    let Some(layout) = values.get(1..).and_then(decode) else {
        return 0;
    };
    let layer = layer.max(1);
    layout
        .attrs
        .iter()
        .zip(layout.bases)
        .zip(layout.per_extra)
        .filter(|((attr, _), _)| AttrId::from_raw(**attr) == Some(attr_id))
        .map(|((_, base), per_extra)| base.saturating_add(per_extra.saturating_mul(layer - 1)))
        .fold(0, i32::saturating_add)
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let subscriber = context.subscriber;
    let BattleEvent::Hit(hit) = context.event? else {
        return None;
    };
    if !supports(&subscriber.args) {
        return None;
    }
    let layout = decode(&subscriber.args)?;
    // Incantation casts tag their own hits as Skill; nested Origin hits are SkillEffect.
    if hit.target_uid != subscriber.owner_uid
        || !subscriber.owner_alive
        || hit.damage_from != HurtDamageFromType::Skill
    {
        return Some(Vec::new());
    }
    let rank = context.managers.catalog().skill_rank(hit.skill_id);
    let gain = *layout.gains.get(usize::try_from(rank).ok()?)?;
    let layer = context
        .managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?
        .layer
        .unwrap_or_default();
    // The description caps the stacks; a carrier without a configured cap is not proven.
    let cap = context.managers.buff.granted_stack_limit(
        subscriber.source_uid,
        subscriber.owner_uid,
        subscriber.buff_id,
    );
    if cap <= 0 {
        return None;
    }
    let next = layer.saturating_add(gain).min(cap);
    let op = RuleOp::Command(BattleCommand::Buff(BuffCommand::SetAmount(BuffSetAmount {
        origin: super::command_origin(subscriber)?,
        target_uid: subscriber.owner_uid,
        buff_uid: subscriber.buff_uid,
        amount: BuffAmount::Layer(next),
    })));
    Some(vec![BuffActRuleOp {
        scope: BuffActFrameScope::CausingFrame,
        source: BuffActFrameSource::Applier,
        ..BuffActRuleOp::instance(op)
    }])
}

#[cfg(test)]
mod tests;
