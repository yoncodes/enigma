use sonettobuf::{
    ActEffect, FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType,
};

pub(super) fn choices(game_data: &'static config::GameDB, round: &FightRound) -> Vec<bool> {
    fn visit(game_data: &'static config::GameDB, step: &FightStep, choices: &mut Vec<bool>) {
        let mut pending: Option<(usize, i64, i32)> = None;
        let mut previous_shell: Option<(i32, i64)> = None;
        for (position, effect) in step.act_effect.iter().enumerate() {
            let current_shell = effect.buff.as_ref().and_then(|buff| {
                buff.buff_id
                    .zip(effect.target_id.filter(|uid| *uid != 0))
                    .zip(buff.from_uid.filter(|uid| *uid != 0))
                    .filter(|((buff_id, _), _)| {
                        battle::tooling::shell_process_spec(game_data, *buff_id).is_some()
                    })
            });
            if let Some(((deployed_buff_id, target_uid), source_uid)) = current_shell
                && let Some((stock_buff_id, stock_owner_uid)) = previous_shell
                && stock_owner_uid == source_uid
                && let Some((expected_deployed_buff_id, moxie_delta)) =
                    battle::tooling::shell_process_spec(game_data, stock_buff_id)
                && deployed_buff_id == expected_deployed_buff_id
                && stock_buff_id != deployed_buff_id
                && moxie_delta != 0
            {
                let stored = banked_after_deployment(
                    &step.act_effect[position + 1..],
                    target_uid,
                    source_uid,
                    moxie_delta,
                );
                choices.push(stored);
                pending = (!stored).then_some((choices.len() - 1, source_uid, moxie_delta));
            }
            if effect.effect_type == Some(EffectType::Expointchange as i32)
                && effect.config_effect.unwrap_or_default() == 0
                && let Some((index, source_uid, moxie_delta)) = pending
                && effect.target_id == Some(source_uid)
                && effect.effect_num == Some(moxie_delta)
            {
                choices[index] = true;
                pending = None;
            }
            if let Some(child) = effect.fight_step.as_ref() {
                visit(game_data, child, choices);
            }
            previous_shell = current_shell.map(|((buff_id, owner_uid), _)| (buff_id, owner_uid));
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(game_data, step, &mut choices);
    }
    choices
}

fn banked_after_deployment(
    effects: &[ActEffect],
    target_uid: i64,
    owner_uid: i64,
    delta: i32,
) -> bool {
    let frame = effects.iter().find(|effect| {
        effect.effect_type.unwrap_or_default() != EffectType::None as i32
            || effect.target_id != Some(target_uid)
    });
    let Some(frame) = frame.and_then(|effect| effect.fight_step.as_ref()) else {
        return false;
    };
    frame.act_type == Some(ActType::Effect as i32)
        && frame.act_id.unwrap_or_default() == 0
        && frame.from_id == Some(owner_uid)
        && frame.to_id == Some(owner_uid)
        && matches!(frame.act_effect.as_slice(), [credit] if
            delta > 0
            && credit.effect_type == Some(EffectType::Expointoverflowbank as i32)
            && credit.target_id == Some(owner_uid)
            && credit.effect_num == Some(delta)
            && credit.buff.as_ref().and_then(|buff| buff.uid).is_some_and(|uid| uid > 0)
        )
}

#[cfg(test)]
mod tests;
