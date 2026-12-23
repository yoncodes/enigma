use std::collections::HashSet;

use sonettobuf::{FightRound, FightStep, effect_type_enum::EffectType, fight_step::ActType};

const SETTLE_DOT_AND_COST_DOT_DURATION: i32 = 60073;

type ScheduledDotCrit = ((i32, i64, i64), bool);

// Once any tick in a (target_uid, hurtMergeFlag) batch crits, live latches ORIGINCRIT across the
// remaining ticks of that batch, so only pre-crit ORIGINDAMAGE and the first ORIGINCRIT are exact.
pub(super) fn choices(round: &FightRound) -> Vec<ScheduledDotCrit> {
    fn visit(step: &FightStep, out: &mut Vec<ScheduledDotCrit>) {
        if step.act_type == Some(ActType::Skill as i32)
            && let Some(skill_id) = step.act_id.filter(|id| *id > 0)
        {
            let mut latched = HashSet::<(i64, i32)>::new();
            for effect in &step.act_effect {
                if effect.config_effect != Some(SETTLE_DOT_AND_COST_DOT_DURATION) {
                    continue;
                }
                let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0) else {
                    continue;
                };
                let Some(hurt) = effect.hurt_info.as_ref() else {
                    continue;
                };
                let Some(source_uid) = hurt.from_uid.filter(|uid| *uid != 0) else {
                    continue;
                };
                let merge_flag = hurt.hurt_merge_flag.unwrap_or_default();
                let batch_key = (target_uid, merge_flag);
                if latched.contains(&batch_key) {
                    continue;
                }
                match effect.effect_type {
                    Some(value) if value == EffectType::Origindamage as i32 => {
                        out.push(((skill_id, source_uid, target_uid), false));
                    }
                    Some(value) if value == EffectType::Origincrit as i32 => {
                        out.push(((skill_id, source_uid, target_uid), true));
                        latched.insert(batch_key);
                    }
                    _ => {}
                }
            }
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(child, out);
        }
    }

    let mut out = Vec::new();
    for step in &round.fight_step {
        visit(step, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use sonettobuf::{ActEffect, FightHurtInfo, FightRound, FightStep};

    use super::*;

    fn dot_effect(
        effect_type: EffectType,
        source_uid: i64,
        target_uid: i64,
        merge_flag: i32,
    ) -> ActEffect {
        ActEffect {
            effect_type: Some(effect_type as i32),
            target_id: Some(target_uid),
            config_effect: Some(SETTLE_DOT_AND_COST_DOT_DURATION),
            hurt_info: Some(FightHurtInfo {
                from_uid: Some(source_uid),
                hurt_merge_flag: Some(merge_flag),
                hurt_effect: Some(effect_type as i32),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn skill_step(skill_id: i32, target_uid: i64, effects: Vec<ActEffect>) -> FightStep {
        FightStep {
            act_type: Some(ActType::Skill as i32),
            act_id: Some(skill_id),
            from_id: Some(target_uid),
            to_id: Some(target_uid),
            act_effect: effects,
            ..Default::default()
        }
    }

    #[test]
    fn extracts_pre_crit_and_first_crit_then_skips_latched_ticks_per_batch() {
        let round = FightRound {
            fight_step: vec![
                // Target -10: all ORIGINDAMAGE (all unambiguously non-crit).
                skill_step(
                    30980151,
                    -10,
                    vec![
                        dot_effect(EffectType::Origindamage, 10, -10, 17),
                        dot_effect(EffectType::Origindamage, 11, -10, 17),
                    ],
                ),
                // Target -9: ORIGINDAMAGE, then first ORIGINCRIT, then latched ORIGINCRIT.
                skill_step(
                    30980151,
                    -9,
                    vec![
                        dot_effect(EffectType::Origindamage, 10, -9, 18),
                        dot_effect(EffectType::Origincrit, 10, -9, 18),
                        dot_effect(EffectType::Origincrit, 11, -9, 18),
                        dot_effect(EffectType::Origincrit, 10, -9, 18),
                    ],
                ),
                // Target -11: single ORIGINCRIT killing hit (unambiguously crit).
                skill_step(
                    30980151,
                    -11,
                    vec![dot_effect(EffectType::Origincrit, 12, -11, 19)],
                ),
            ],
            ..Default::default()
        };

        assert_eq!(
            choices(&round),
            vec![
                ((30980151, 10, -10), false),
                ((30980151, 11, -10), false),
                ((30980151, 10, -9), false),
                ((30980151, 10, -9), true),
                ((30980151, 12, -11), true),
            ]
        );
    }
}
