use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffSetState},
    },
    mechanic::card::CardMechanic,
    skill::{
        action::{ActionEvent, RedOrBlueCounts, SkillExecutionMode, SkillInvocation, SkillRequest},
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};
use sonettobuf::effect_type_enum::EffectType;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [threshold, justice, peace, balance]
        if *threshold > 0 && [justice, peace, balance].iter().all(|skill_id| **skill_id > 0))
}

pub(crate) fn supports_threshold_change(args: &[i32]) -> bool {
    matches!(args, [-1])
}

pub fn append(current: Option<&str>, act_id: i32, color: i32, count: i32) -> Option<String> {
    if !(1..=3).contains(&color) || count <= 0 {
        return None;
    }
    let mut colors = parse(current, act_id)?;
    colors.extend(std::iter::repeat_n(color, count as usize));
    Some(format_state(act_id, &colors))
}

fn played_color(managers: &BattleManagers, action: &ActionEvent) -> Option<i32> {
    if action.card_index <= 0 || action.mode != SkillExecutionMode::Active {
        return None;
    }
    let played = managers.card.played().iter().find(|played| {
        played.card_index == action.card_index && played.caster_uid == action.source_uid
    })?;
    if CardMechanic.is_device_card(managers, &played.card) {
        return None;
    }
    played
        .card
        .area_red_or_blue
        .filter(|value| (1..=3).contains(value))
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    let BattleEvent::AllyAction(action) = event else {
        return None;
    };
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let [threshold, justice_skill, peace_skill, balance_skill] = subscriber.args.as_slice() else {
        return None;
    };
    let buff = managers
        .buff
        .snapshot(subscriber.owner_uid, subscriber.buff_uid)?;
    let mut colors = parse(
        buff.act_common_params.as_deref(),
        subscriber.key.definition.opcode,
    )?;
    // The card's own 60154 effects resolve first. The played area adds one final point.
    let color = played_color(managers, action);
    colors.extend(color);
    let adjustment = managers
        .buff
        .buff_act_scalar(subscriber.owner_uid, BuffActKind::RedOrBlueChangeTrigger);
    let threshold = threshold.saturating_add(adjustment).max(1) as usize;
    let ready = colors.len() >= threshold;
    if !ready && color.is_none() {
        return Some(Vec::new());
    }
    let (consumed, remaining) = colors.split_at(if ready { threshold } else { 0 });
    let origin = super::command_origin(subscriber)?;
    let params = if remaining.is_empty() {
        String::new()
    } else {
        format_state(subscriber.key.definition.opcode, remaining)
    };

    let update = RuleOp::Command(BattleCommand::Buff(BuffCommand::SetStateSnapshot(
        BuffSetState {
            origin,
            target_uid: subscriber.owner_uid,
            buff_uid: subscriber.buff_uid,
            params: Some(params),
            act_info: None,
            ex_info: None,
        },
    )));
    if !ready {
        return Some(vec![update]);
    }
    let (justice_twice, peace_twice) = totals(consumed);
    let skill_id = match justice_twice.cmp(&peace_twice) {
        std::cmp::Ordering::Greater => *justice_skill,
        std::cmp::Ordering::Less => *peace_skill,
        std::cmp::Ordering::Equal => *balance_skill,
    };
    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: subscriber.owner_uid,
        skill_id,
    });
    // Recheck the saved tail after this cast has granted or consumed threshold layers.
    // A nested completion has no played card, so it cannot add the area point again.
    invocation.mode = SkillExecutionMode::NestedExtra;
    invocation.red_or_blue_counts = RedOrBlueCounts {
        justice_twice,
        peace_twice,
    };
    Some(vec![
        update,
        RuleOp::EffectMarker(
            crate::engine::skill::rule::output::EffectMarker::new(
                subscriber.owner_uid,
                EffectType::Redorbluecountexskill as i32,
                0,
                0,
            )
            .with_reserve_id(i64::from(skill_id))
            .with_reserve_str(format!(
                "{}#{}",
                decimal_half(justice_twice),
                decimal_half(peace_twice)
            )),
        ),
        RuleOp::Skill(invocation),
    ])
}

fn parse(current: Option<&str>, act_id: i32) -> Option<Vec<i32>> {
    let Some(current) = current.filter(|current| !current.is_empty()) else {
        return Some(Vec::new());
    };
    let mut parts = current.split('#');
    (parts.next()?.parse::<i32>().ok()? == act_id).then_some(())?;
    parts
        .map(|color| {
            color
                .parse::<i32>()
                .ok()
                .filter(|color| (1..=3).contains(color))
        })
        .collect()
}

fn format_state(act_id: i32, colors: &[i32]) -> String {
    std::iter::once(act_id.to_string())
        .chain(colors.iter().map(i32::to_string))
        .collect::<Vec<_>>()
        .join("#")
}

fn totals(colors: &[i32]) -> (i32, i32) {
    colors
        .iter()
        .fold((0, 0), |(justice, peace), color| match color {
            1 => (justice, peace + 2),
            2 => (justice + 2, peace),
            3 => (justice + 1, peace + 1),
            _ => (justice, peace),
        })
}

fn decimal_half(value: i32) -> String {
    format!("{}.{}", value / 2, if value % 2 == 0 { 0 } else { 5 })
}

#[cfg(test)]
mod tests;
