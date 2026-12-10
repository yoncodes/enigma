use battle::tooling::replay::ReplayBattle;
use sonettobuf::{FightRound, effect_type_enum::EffectType, fight_step::ActType};

pub(super) fn witnessed_owners(runtime: &ReplayBattle, round: &FightRound) -> Vec<i64> {
    if round.is_finish != Some(false) || round.next_round_begin_step.is_empty() {
        return Vec::new();
    }
    round
        .ex_point_info
        .iter()
        .filter_map(|record| {
            let uid = record.uid?;
            let snapshot = runtime.entity_info(uid)?;
            let ultimate = snapshot.ex_skill.filter(|skill| *skill > 0)?;
            if record.current_hp? <= 0 || snapshot.current_hp? <= 0 || displaced(round, uid) {
                return None;
            }
            round
                .fight_step
                .iter()
                .any(|step| {
                    step.from_id == Some(uid)
                        && step.act_type == Some(ActType::Skill as i32)
                        && step.act_id == Some(ultimate)
                        && step.card_index.is_some_and(|index| index > 0)
                })
                .then_some(uid)
        })
        .collect()
}

fn displaced(round: &FightRound, uid: i64) -> bool {
    fn includes(step: &sonettobuf::FightStep, uid: i64) -> bool {
        step.act_effect.iter().any(|effect| {
            (matches!(
                effect
                    .effect_type
                    .and_then(|raw| EffectType::try_from(raw).ok()),
                Some(EffectType::Dead | EffectType::Changehero | EffectType::Monsterchange)
            ) && (effect.target_id == Some(uid)
                || effect.entity.as_ref().and_then(|entity| entity.uid) == Some(uid)))
                || effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|step| includes(step, uid))
        })
    }

    round
        .fight_step
        .iter()
        .chain(&round.next_round_begin_step)
        .any(|step| includes(step, uid))
}
