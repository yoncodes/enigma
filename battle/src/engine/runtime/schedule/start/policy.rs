use crate::engine::fight::versions::FightVersion;
use crate::engine::round::outcome::BattleOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FinishedRoundAdvance {
    AlwaysZero,
    OutOfRoundsOnly,
}

impl FinishedRoundAdvance {
    pub(super) fn change_round(self, outcome: BattleOutcome, round: i32) -> Option<i32> {
        match (self, outcome) {
            (Self::AlwaysZero, _) => Some(0),
            (Self::OutOfRoundsOnly, BattleOutcome::OutOfRounds) => Some(round),
            (Self::OutOfRoundsOnly, _) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RoundStartVersionPolicy {
    pub(super) version: FightVersion,
    pub(super) append_opening_round_phase: bool,
    pub(super) include_assist_boss_in_opening_conditions: bool,
    pub(super) resolve_v7_opening_ultimates: bool,
    pub(super) partition_limit_ignoring_ultimates: bool,
    pub(super) settle_opening_deal_phase: bool,
    pub(super) track_borrowed_skill_slots: bool,
    pub(super) track_opening_card_durations: bool,
    pub(super) defer_after_reaction_channel_to_stage_104: bool,
    pub(super) include_defender_round_start_owners: bool,
    pub(super) track_granted_settlement_timers: bool,
    pub(super) settle_round_start_reaction_cycles: bool,
    pub(super) track_scheduled_death_card_cleanup: bool,
    pub(super) owner_scoped_settlement_setup: bool,
    pub(super) unified_round_sync_setup: bool,
    pub(super) split_defender_action_phase_settlement: bool,
    pub(super) run_buff_threshold_setup_on_deal: bool,
    pub(super) embed_deck_count_in_refill_phase: bool,
    pub(super) finished_round_advance: FinishedRoundAdvance,
    pub(super) emit_victory_layer_halo_sync: bool,
}

impl RoundStartVersionPolicy {
    pub(super) fn append_opening_settlement(
        self,
        settlement: &mut super::super::DrainResult,
        next: super::super::DrainResult,
    ) {
        if self.append_opening_round_phase {
            super::super::append_opening_round_phase(settlement, next);
        } else {
            super::super::append_round_phase(settlement, next);
        }
    }

    const V6: Self = Self {
        version: FightVersion::V6,
        append_opening_round_phase: false,
        include_assist_boss_in_opening_conditions: false,
        resolve_v7_opening_ultimates: false,
        partition_limit_ignoring_ultimates: true,
        settle_opening_deal_phase: false,
        track_borrowed_skill_slots: false,
        track_opening_card_durations: false,
        defer_after_reaction_channel_to_stage_104: false,
        include_defender_round_start_owners: false,
        track_granted_settlement_timers: false,
        settle_round_start_reaction_cycles: false,
        track_scheduled_death_card_cleanup: false,
        owner_scoped_settlement_setup: false,
        unified_round_sync_setup: false,
        split_defender_action_phase_settlement: false,
        run_buff_threshold_setup_on_deal: false,
        embed_deck_count_in_refill_phase: false,
        finished_round_advance: FinishedRoundAdvance::AlwaysZero,
        emit_victory_layer_halo_sync: false,
    };

    const V7: Self = Self {
        version: FightVersion::V7,
        append_opening_round_phase: true,
        include_assist_boss_in_opening_conditions: true,
        resolve_v7_opening_ultimates: true,
        partition_limit_ignoring_ultimates: false,
        settle_opening_deal_phase: true,
        track_borrowed_skill_slots: true,
        track_opening_card_durations: true,
        defer_after_reaction_channel_to_stage_104: true,
        include_defender_round_start_owners: true,
        track_granted_settlement_timers: true,
        settle_round_start_reaction_cycles: true,
        track_scheduled_death_card_cleanup: true,
        owner_scoped_settlement_setup: true,
        unified_round_sync_setup: true,
        split_defender_action_phase_settlement: true,
        run_buff_threshold_setup_on_deal: true,
        embed_deck_count_in_refill_phase: true,
        finished_round_advance: FinishedRoundAdvance::OutOfRoundsOnly,
        emit_victory_layer_halo_sync: true,
    };

    pub(super) const fn for_version(version: FightVersion) -> Self {
        match version {
            FightVersion::V6 => Self::V6,
            FightVersion::V7 => Self::V7,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_start_version_policy_matches_v6_and_v7_contracts() {
        let v6 = RoundStartVersionPolicy::for_version(FightVersion::V6);
        let v7 = RoundStartVersionPolicy::for_version(FightVersion::V7);

        assert_eq!(v6.version, FightVersion::V6);
        assert_eq!(v7.version, FightVersion::V7);

        assert!(!v6.append_opening_round_phase);
        assert!(v7.append_opening_round_phase);
        assert!(!v6.include_assist_boss_in_opening_conditions);
        assert!(v7.include_assist_boss_in_opening_conditions);
        assert!(!v6.resolve_v7_opening_ultimates);
        assert!(v7.resolve_v7_opening_ultimates);
        assert!(v6.partition_limit_ignoring_ultimates);
        assert!(!v7.partition_limit_ignoring_ultimates);
        assert!(!v6.settle_opening_deal_phase);
        assert!(v7.settle_opening_deal_phase);
        assert!(!v6.track_borrowed_skill_slots);
        assert!(v7.track_borrowed_skill_slots);
        assert!(!v6.track_opening_card_durations);
        assert!(v7.track_opening_card_durations);
        assert!(!v6.defer_after_reaction_channel_to_stage_104);
        assert!(v7.defer_after_reaction_channel_to_stage_104);
        assert!(!v6.include_defender_round_start_owners);
        assert!(v7.include_defender_round_start_owners);
        assert!(!v6.track_granted_settlement_timers);
        assert!(v7.track_granted_settlement_timers);
        assert!(!v6.settle_round_start_reaction_cycles);
        assert!(v7.settle_round_start_reaction_cycles);
        assert!(!v6.track_scheduled_death_card_cleanup);
        assert!(v7.track_scheduled_death_card_cleanup);
        assert!(!v6.owner_scoped_settlement_setup);
        assert!(v7.owner_scoped_settlement_setup);
        assert!(!v6.unified_round_sync_setup);
        assert!(v7.unified_round_sync_setup);
        assert!(!v6.split_defender_action_phase_settlement);
        assert!(v7.split_defender_action_phase_settlement);
        assert!(!v6.run_buff_threshold_setup_on_deal);
        assert!(v7.run_buff_threshold_setup_on_deal);
        assert!(!v6.embed_deck_count_in_refill_phase);
        assert!(v7.embed_deck_count_in_refill_phase);
        assert!(!v6.emit_victory_layer_halo_sync);
        assert!(v7.emit_victory_layer_halo_sync);

        assert_eq!(
            v6.finished_round_advance
                .change_round(BattleOutcome::Unfinished, 5),
            Some(0)
        );
        assert_eq!(
            v6.finished_round_advance
                .change_round(BattleOutcome::Victory, 5),
            Some(0)
        );
        assert_eq!(
            v6.finished_round_advance
                .change_round(BattleOutcome::OutOfRounds, 5),
            Some(0)
        );
        assert_eq!(
            v7.finished_round_advance
                .change_round(BattleOutcome::Unfinished, 5),
            None
        );
        assert_eq!(
            v7.finished_round_advance
                .change_round(BattleOutcome::Victory, 5),
            None
        );
        assert_eq!(
            v7.finished_round_advance
                .change_round(BattleOutcome::OutOfRounds, 5),
            Some(5)
        );
    }
}
