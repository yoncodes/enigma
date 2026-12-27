use sonettobuf::{
    CardInfo, CardInfoPush, Fight, FightRound, FightStatistics, RedealCardInfoPush,
    UseClothSkillReply, UseClothSkillRequest,
};

use crate::{
    BattleOutcome,
    catalog::BattleCatalog,
    dungeon::BuiltFight,
    engine::fight::versions::FightWireSchema,
    engine::runtime::{
        AutoRoundPlanner, BattleRuntime, RuntimeOptions, determinism::RoundDeterminism,
    },
};

/// One authoritative battle simulation exposed through server-facing operations.
#[derive(Debug, Clone)]
pub struct Battle {
    runtime: BattleRuntime,
}

impl Battle {
    /// Builds and starts a configured fight with deterministic round state.
    pub fn start(catalog: BattleCatalog, built: BuiltFight, seed: u64) -> Result<Self, String> {
        let BuiltFight {
            fight,
            player_level,
            ex_attributes,
            sp_attributes,
            tower_rules,
        } = built;
        let mut runtime = BattleRuntime::new(
            catalog,
            fight,
            RuntimeOptions {
                ex_attributes,
                sp_attributes,
                player_level,
                wire_schema: FightWireSchema::V4_0,
            },
        )?;
        runtime.extend_tower_rules(tower_rules);
        runtime.start_round(Some(RoundDeterminism::with_seed(seed)))?;
        Ok(Self { runtime })
    }

    pub fn outcome(&self) -> BattleOutcome {
        self.runtime.outcome()
    }

    pub fn current_round(&self) -> i32 {
        self.runtime.current_round()
    }

    pub fn current_wave(&self) -> i32 {
        self.runtime.current_wave()
    }

    pub fn fight_version(&self) -> i32 {
        self.runtime.fight_version().as_i32()
    }

    pub fn reconnect_state(&self) -> (Fight, Option<FightRound>) {
        self.runtime.reconnect_state()
    }

    pub fn reconnect_card_info_push(&self) -> CardInfoPush {
        self.runtime.reconnect_card_info_push()
    }

    pub fn defeated_defender_count(&self) -> usize {
        self.runtime.defeated_defender_count()
    }

    pub fn card_deck(&self, team_type: i32) -> Option<&[CardInfo]> {
        self.runtime.card_deck(team_type)
    }

    pub fn entity_info(&self, uid: i64) -> Option<sonettobuf::FightEntityInfo> {
        self.runtime.entity_info(uid)
    }

    pub fn activity_score(&self) -> i32 {
        self.runtime.activity_score()
    }

    pub fn attack_statistics(&self) -> Vec<FightStatistics> {
        self.runtime.attack_statistics()
    }

    pub fn auto_round_planner(&self) -> AutoRoundPlanner {
        self.runtime.auto_round_planner()
    }

    pub fn use_cloth_skill(&mut self, request: UseClothSkillRequest) -> Option<UseClothSkillReply> {
        self.runtime.use_cloth_skill(request)
    }

    pub fn enter_qte_round(&mut self) -> Result<FightRound, String> {
        self.runtime.enter_qte_round()
    }

    pub fn use_qte_skill(&mut self, from_id: i64, to_id: i64) -> Result<FightRound, String> {
        self.runtime.use_qte_skill(from_id, to_id)
    }

    pub fn take_redeal_card_push(&mut self) -> Option<RedealCardInfoPush> {
        self.runtime.take_redeal_card_push()
    }

    pub fn card_info_push(&self) -> CardInfoPush {
        self.runtime.card_info_push()
    }

    pub fn meets_advanced_condition(&self, type_id: i32, attr: i32) -> Option<bool> {
        self.runtime.meets_advanced_condition(type_id, attr)
    }

    pub(crate) fn runtime(&self) -> &BattleRuntime {
        &self.runtime
    }

    pub(crate) fn runtime_mut(&mut self) -> &mut BattleRuntime {
        &mut self.runtime
    }

    pub(crate) fn from_runtime(runtime: BattleRuntime) -> Self {
        Self { runtime }
    }
}

#[cfg(test)]
mod tests;
