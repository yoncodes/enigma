use crate::engine::{manager::HpExecution, runtime::change::BattleChange};

pub(super) fn committed(execution: &HpExecution) -> impl Iterator<Item = BattleChange> + '_ {
    execution.parts().flat_map(part)
}

fn part(execution: &HpExecution) -> impl Iterator<Item = BattleChange> + '_ {
    execution
        .injury_bank
        .iter()
        .flat_map(|settlement| {
            [
                BattleChange::Buff(Box::new(settlement.update.clone())),
                BattleChange::BuffFeatureMarker(settlement.marker),
            ]
            .into_iter()
            .chain(
                settlement
                    .heals
                    .iter()
                    .map(|(changes, _)| BattleChange::Hp(Box::new(changes.clone()))),
            )
        })
        .chain(
            execution
                .before_hp_markers
                .iter()
                .cloned()
                .map(BattleChange::BuffActInfoMarker),
        )
        .chain(std::iter::once(BattleChange::Hp(Box::new(
            execution.changes.clone(),
        ))))
        .chain(
            execution
                .after_hp_markers
                .iter()
                .cloned()
                .map(BattleChange::BuffActInfoMarker),
        )
        .chain(execution.indicator.clone().map(BattleChange::EffectMarker))
        .chain(execution.changes.leech.clone().map(BattleChange::Hp))
}
