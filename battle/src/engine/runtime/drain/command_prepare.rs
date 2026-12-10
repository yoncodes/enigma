use super::*;

pub(super) fn prepare_command(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    command: RuleOp,
) -> RuleOp {
    let origin = match command {
        RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Card(
            crate::engine::manager::card::CardCommand::RedealKeepRanks { origin },
        )) => origin,
        command => return command,
    };
    let draw_pile = managers.card.draw_pile().to_vec();
    let basics = crate::engine::mechanic::card::CardMechanic.redeal_basics(managers, pool);
    let replacements = determinism.deal_cards(
        &draw_pile,
        &basics,
        managers.card.redealable_cards().count(),
    );
    RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Card(
        crate::engine::manager::card::CardCommand::ApplyRedealKeepRanks(
            crate::engine::manager::card::CardRedealKeepRanks {
                origin,
                replacements,
            },
        ),
    ))
}
