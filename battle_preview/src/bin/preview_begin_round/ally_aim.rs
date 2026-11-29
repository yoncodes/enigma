use std::{fs, path::Path};

use battle::tooling::replay::{CardOpType, ObservedAllyAim};
use battle_preview::normalize_live_json;
use sonettobuf::{
    AutoRoundReply, BeginRoundOper, BeginRoundRequest, FightRound, fight_step::ActType,
};

pub(super) fn read_reply(path: &Path) -> anyhow::Result<AutoRoundReply> {
    let mut value: serde_json::Value = serde_json::from_str(&fs::read_to_string(path)?)?;
    normalize_live_json(&mut value);
    Ok(serde_json::from_value(value)?)
}

pub(super) fn observed(
    auto: &AutoRoundReply,
    submitted: &BeginRoundRequest,
    round: &FightRound,
) -> Vec<ObservedAllyAim> {
    if auto
        .cloth_skill
        .as_ref()
        .is_some_and(|cloth| cloth.skill_id.unwrap_or_default() != 0)
        || auto.devices_opers != submitted.devices_opers
    {
        return Vec::new();
    }

    auto.opers
        .iter()
        .zip(&submitted.opers)
        .take_while(|(auto, submitted)| same_play(auto, submitted))
        .enumerate()
        .filter_map(|(play_index, (operation, _))| {
            let position = i32::try_from(play_index).ok()?.checked_add(1)?;
            let hand_index = usize::try_from(operation.param1?).ok()?.checked_sub(1)?;
            let aim_uid = operation.to_id?;
            let mut frames = round.fight_step.iter().filter(|frame| {
                frame.act_type == Some(ActType::Skill as i32) && frame.card_index == Some(position)
            });
            let frame = frames.next()?;
            (frames.next().is_none() && frame.to_id == Some(aim_uid)).then_some(ObservedAllyAim {
                play_index,
                hand_index,
                source_uid: frame.from_id?,
                skill_id: frame.act_id?,
                aim_uid,
            })
        })
        .collect()
}

fn same_play(first: &BeginRoundOper, second: &BeginRoundOper) -> bool {
    first.oper_type == Some(CardOpType::PlayCard.id())
        && first.oper_type == second.oper_type
        && first.param1 == second.param1
        && first.param2.unwrap_or_default() == second.param2.unwrap_or_default()
        && first.param3.unwrap_or_default() == second.param3.unwrap_or_default()
        && first.to_id == second.to_id
        && first.card_param1.as_deref().unwrap_or_default()
            == second.card_param1.as_deref().unwrap_or_default()
}
