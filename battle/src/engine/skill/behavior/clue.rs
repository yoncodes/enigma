use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    manager::{
        clue::ClueCommand,
        ex_point::{ExPointChange, ExPointCommand, ExPointKind},
    },
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(
            (behavior.spec.kind, behavior.args.as_slice()),
            (
                BehaviorKind::AddClue
                    | BehaviorKind::ClueToPower
                    | BehaviorKind::AddClueExPoint
                    | BehaviorKind::DelClueExPoint,
                [amount]
            ) if *amount > 0
        )
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if !Self::supports(behavior) {
            return None;
        }
        let origin = super::command_origin(behavior)?;
        let amount = behavior.args[0];
        let target_uid = context.target_uid;
        match behavior.spec.kind {
            BehaviorKind::AddClue => {
                let Some(entity) = context.pool.entity(target_uid) else {
                    return Some(Vec::new());
                };
                let Some(team_type) = context.pool.team_type(target_uid) else {
                    return Some(Vec::new());
                };
                let Some(clue_id) = context
                    .managers
                    .catalog()
                    .hero_clue_id(entity.model_id, entity.destiny_stone)
                else {
                    return Some(Vec::new());
                };
                let current_position = context
                    .managers
                    .entity
                    .snapshot(target_uid)
                    .and_then(|snapshot| snapshot.position)
                    .unwrap_or(entity.position);
                let max_position = context
                    .pool
                    .entities()
                    .filter(|candidate| context.pool.team_type(candidate.uid) == Some(team_type))
                    .map(|candidate| {
                        context
                            .managers
                            .entity
                            .snapshot(candidate.uid)
                            .and_then(|snapshot| snapshot.position)
                            .unwrap_or(candidate.position)
                    })
                    .max()
                    .unwrap_or(4)
                    .max(4);
                Some(vec![RuleOp::Command(BattleCommand::Clue(
                    ClueCommand::Add {
                        origin,
                        team_type,
                        entity_uid: target_uid,
                        clue_id,
                        current_position,
                        max_position,
                        count: amount,
                    },
                ))])
            }
            BehaviorKind::ClueToPower => {
                let Some(entity) = context.pool.entity(target_uid) else {
                    return Some(Vec::new());
                };
                let Some(team_type) = context.pool.team_type(target_uid) else {
                    return Some(Vec::new());
                };
                let position = context
                    .managers
                    .entity
                    .snapshot(target_uid)
                    .and_then(|snapshot| snapshot.position)
                    .unwrap_or(entity.position);
                Some(vec![RuleOp::Command(BattleCommand::Clue(
                    ClueCommand::ToPower {
                        origin,
                        source_uid: context.source_uid,
                        team_type,
                        entity_uid: target_uid,
                        position,
                        power_per_clue: amount,
                    },
                ))])
            }
            BehaviorKind::AddClueExPoint | BehaviorKind::DelClueExPoint => {
                if ExPointKind::from_wire(context.managers.ex_point.kind(target_uid))
                    != ExPointKind::Clue
                {
                    return Some(Vec::new());
                }
                let delta = if behavior.spec.kind == BehaviorKind::DelClueExPoint {
                    -amount
                } else {
                    amount
                };
                Some(vec![RuleOp::Command(BattleCommand::ExPoint(
                    ExPointCommand::Change(ExPointChange {
                        origin,
                        source_uid: context.source_uid,
                        target_uid,
                        delta,
                        config_effect: 0,
                        effect_type: EffectType::Expointchange as i32,
                    }),
                ))])
            }
            _ => unreachable!("BehaviorKind validated by Self::supports"),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::skill::condition::{
        active_skill::specific_skill,
        card::hand_missing_ultimate,
        parse::ParsedConditionKind,
        resource::{clue_count_check, clue_gain_has_buff},
    };

    #[test]
    fn parses_centurion_clue_and_ultimate_conditions() {
        assert_eq!(
            clue_count_check(814104, "ClueCountCheck", &["1".into(), "2".into()]),
            Some(ParsedConditionKind::ClueCountCheck { threshold: 2 })
        );
        assert_eq!(
            clue_count_check(814104, "ClueCountCheck", &["2".into(), "2".into()]),
            None
        );
        assert_eq!(
            clue_gain_has_buff(30322, "HasBuffId", &["303201314".into()]),
            Some(ParsedConditionKind::ClueGainHasBuff { buff_id: 303201314 })
        );
        assert_eq!(
            hand_missing_ultimate(
                719104,
                "HandCardHaveNeedCard",
                &["3".into(), "0".into(), "0".into(), "1".into(), "2".into()]
            ),
            Some(ParsedConditionKind::HandMissingUltimate)
        );
        assert_eq!(
            specific_skill(66210, "UseSpecificSkill", &["3".into()]),
            Some(ParsedConditionKind::SpecificSkill { group: 3, rank: 0 })
        );
    }
}
