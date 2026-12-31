use super::*;

pub(super) struct PendingOpeningHealth {
    pub(super) losses: DrainResult,
    plan: RoundStartSettlementPlan,
}

pub(super) fn run_losses(
    battle: BattleAccess<'_>,
    setup_owner_uids: &[i64],
    opening_late_ran: &mut bool,
) -> Result<Option<PendingOpeningHealth>, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let (mut losses, plan) = run_round_start_loss_mechanics(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        drain::ReactionLane::Opening(drain::OpeningRoundStartLane::HealthSettlement),
        None,
    )?;
    if losses.outcomes.is_empty() && plan.capacity_groups.is_empty() {
        return Ok(None);
    }

    opening::append_parent_late_setup(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut losses,
        setup_owner_uids,
        opening_late_ran,
    )?;
    Ok(Some(PendingOpeningHealth { losses, plan }))
}

impl PendingOpeningHealth {
    pub(super) fn finish(
        self,
        battle: BattleAccess<'_>,
    ) -> Result<(DrainResult, DrainResult), DrainError> {
        let capacity = settle_capacity(battle, self.plan)?;
        Ok((self.losses, capacity))
    }
}

fn settle_capacity(
    battle: BattleAccess<'_>,
    mut plan: RoundStartSettlementPlan,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    managers.buff.begin_transaction();
    let result = (|| {
        let mut settled = DrainResult::default();
        for owner_uid in std::mem::take(&mut plan.buff_owner_uids) {
            if let Some(group) = plan.take_capacity(owner_uid) {
                append(
                    &mut settled,
                    drain::run_command_group(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        group.operations,
                    )?,
                );
            }
        }
        plan.require_settled()?;
        Ok(settled)
    })();
    managers.buff.end_transaction();
    result
}
