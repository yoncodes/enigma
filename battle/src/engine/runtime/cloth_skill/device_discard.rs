use crate::engine::{
    manager::card::CardCommand,
    mechanic::card::CardMechanic,
    runtime::{BattleRuntime, drain},
    skill::{
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        target::{TargetContext, TargetPool},
    },
};

pub(super) fn run(
    runtime: &mut BattleRuntime,
    pool: &TargetPool,
    source_uid: i64,
    target_uid: i64,
    skill_id: i32,
) -> Option<drain::DrainResult> {
    if source_uid != 0 {
        return None;
    }
    let index = usize::try_from(target_uid.checked_sub(1)?).ok()?;
    let target_card = runtime.managers.card.hand().get(index)?;
    if !CardMechanic.is_device_card(&runtime.managers, target_card) {
        return None;
    }
    let candidates = runtime
        .managers
        .card
        .draw_pile()
        .iter()
        .filter(|card| CardMechanic.is_device_card(&runtime.managers, card))
        .cloned()
        .collect::<Vec<_>>();
    let drawn = runtime.determinism.draw_cards(&candidates, 1).pop()?;
    let origin = CommandOrigin {
        domain: RuleDomain::Skill,
        key: DefinitionKey::new(skill_id, "DeviceDiscard"),
    };
    drain::run_command_group(
        &mut runtime.managers,
        pool,
        &runtime.catalog,
        &mut runtime.determinism,
        TargetContext {
            battle_id: runtime.fight.battle_id.unwrap_or_default(),
            current_round: runtime.round_state.cur_round,
            runtime_target_uid: target_uid,
            ..Default::default()
        },
        [
            RuleOp::Command(BattleCommand::Card(CardCommand::DiscardDeviceCard {
                origin,
                index,
                team_type: 1,
            })),
            RuleOp::Command(BattleCommand::Card(CardCommand::AddDeviceDiscardCard {
                origin,
                card: drawn,
                skill_id,
                team_type: 1,
            })),
        ],
    )
    .inspect_err(|error| tracing::warn!(?error, "device discard cloth skill failed"))
    .ok()
}
