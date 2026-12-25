use crate::engine::{manager::HpExecution, runtime::change::BattleChange};

pub(super) fn committed(execution: &HpExecution) -> impl Iterator<Item = BattleChange> + '_ {
    execution
        .parts()
        .flat_map(|execution| part(execution).chain(leech(execution)))
}

pub(crate) fn leech(execution: &HpExecution) -> Option<BattleChange> {
    execution.changes.leech.clone().map(BattleChange::Hp)
}

pub(crate) fn damage_part_without_deaths(
    part: &HpExecution,
) -> impl Iterator<Item = BattleChange> + '_ {
    damage_part(part).map(|change| match change {
        BattleChange::Hp(mut hp) => {
            hp.take_deaths_with_shares();
            BattleChange::Hp(hp)
        }
        other => other,
    })
}

pub(crate) fn part(execution: &HpExecution) -> impl Iterator<Item = BattleChange> + '_ {
    execution
        .injury_bank
        .iter()
        .flat_map(|settlement| {
            std::iter::once(BattleChange::Buff(Box::new(settlement.update.clone()))).chain(
                settlement
                    .heals
                    .iter()
                    .map(|(changes, _)| BattleChange::Hp(Box::new(changes.clone()))),
            )
        })
        .chain(damage_part(execution))
}

fn damage_part(execution: &HpExecution) -> impl Iterator<Item = BattleChange> + '_ {
    execution
        .before_hp_markers
        .iter()
        .cloned()
        .map(BattleChange::BuffActInfoMarker)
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
}
