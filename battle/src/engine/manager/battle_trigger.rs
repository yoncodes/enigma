use std::collections::HashMap;

use sonettobuf::Fight;

use crate::engine::{
    fight::trigger::{BattleTriggerError, GetBuffTrigger},
    skill::rule::output::EffectMarker,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FireBattleTriggerCommand {
    pub trigger_id: i32,
}

#[derive(Debug, Clone, Default)]
pub struct BattleTriggerManager {
    get_buff: Vec<GetBuffTrigger>,
    total_fires: HashMap<i32, i32>,
    round_fires: HashMap<i32, i32>,
}

impl BattleTriggerManager {
    pub(crate) fn seed(
        catalog: crate::catalog::BattleCatalog,
        fight: &Fight,
    ) -> Result<Self, BattleTriggerError> {
        let battle_id = fight.battle_id.unwrap_or_default();
        let get_buff = if battle_id > 0 {
            catalog.get_buff_triggers(battle_id)?
        } else {
            Vec::new()
        };
        Ok(Self {
            get_buff,
            total_fires: HashMap::new(),
            round_fires: HashMap::new(),
        })
    }

    pub(crate) fn begin_round(&mut self) {
        self.round_fires.clear();
    }

    pub(crate) fn matching_get_buff_triggers(
        &self,
        target_uid: i64,
        target_model: Option<i32>,
        buff_id: i32,
        current_amount: i32,
    ) -> Vec<i32> {
        self.get_buff
            .iter()
            .filter(|trigger| {
                trigger.buff_id == buff_id
                    && current_amount >= trigger.required_layers
                    && matches_target(trigger.target_model, target_uid, target_model)
                    && self.can_fire(trigger)
            })
            .map(|trigger| trigger.trigger_id)
            .collect()
    }

    pub(crate) fn fire(&mut self, command: FireBattleTriggerCommand) -> Vec<EffectMarker> {
        let Some(trigger) = self
            .get_buff
            .iter()
            .find(|trigger| trigger.trigger_id == command.trigger_id)
        else {
            return Vec::new();
        };
        if !self.can_fire(trigger) {
            return Vec::new();
        }
        let markers = trigger
            .actions
            .iter()
            .map(|action| action.effect_marker())
            .collect();
        *self.total_fires.entry(command.trigger_id).or_default() += 1;
        *self.round_fires.entry(command.trigger_id).or_default() += 1;
        markers
    }

    fn can_fire(&self, trigger: &GetBuffTrigger) -> bool {
        let total = self
            .total_fires
            .get(&trigger.trigger_id)
            .copied()
            .unwrap_or_default();
        let round = self
            .round_fires
            .get(&trigger.trigger_id)
            .copied()
            .unwrap_or_default();
        (trigger.limit <= 0 || total < trigger.limit)
            && (trigger.limit_one_turn <= 0 || round < trigger.limit_one_turn)
    }
}

fn matches_target(target_model: i32, target_uid: i64, live_model: Option<i32>) -> bool {
    if target_model == 0 {
        target_uid == 0
    } else {
        live_model == Some(target_model)
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::effect_type_enum::EffectType;

    use super::*;
    use crate::engine::fight::rules::DEFENDER_SIDE_UID;

    #[test]
    fn get_buff_trigger_enforces_target_model_layers_and_limits() {
        crate::test_support::init_config();
        let catalog = crate::catalog::BattleCatalog::new(config::configs::get());

        // Battle 117371010: trigger 370001 (model=117371010, buff=117371014, limit=1, limit_one_turn=1)
        let mut manager = BattleTriggerManager::seed(
            catalog,
            &Fight {
                battle_id: Some(117_371_010),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            manager
                .matching_get_buff_triggers(-1, Some(117_371_020), 117_371_014, 1)
                .is_empty()
        );
        assert_eq!(
            manager.matching_get_buff_triggers(-1, Some(117_371_010), 117_371_014, 1),
            vec![370_001]
        );
        let markers = manager.fire(FireBattleTriggerCommand {
            trigger_id: 370_001,
        });
        assert_eq!(
            markers,
            vec![EffectMarker::new(
                DEFENDER_SIDE_UID,
                EffectType::Trigger as i32,
                117_370_001,
                0,
            )]
        );
        assert!(
            manager
                .fire(FireBattleTriggerCommand {
                    trigger_id: 370_001,
                })
                .is_empty()
        );
        manager.begin_round();
        assert!(
            manager
                .matching_get_buff_triggers(-1, Some(117_371_010), 117_371_014, 1)
                .is_empty(),
            "limit=1 must persist across rounds"
        );

        // Battle 301005: trigger 280072 (model=0 environment, buff=110500111, limit=0 unlimited, limit_one_turn=1)
        let mut env_manager = BattleTriggerManager::seed(
            catalog,
            &Fight {
                battle_id: Some(301_005),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            env_manager
                .matching_get_buff_triggers(-1, Some(301_005), 110_500_111, 1)
                .is_empty()
        );
        assert_eq!(
            env_manager.matching_get_buff_triggers(0, None, 110_500_111, 1),
            vec![280_072]
        );
        assert_eq!(
            env_manager.fire(FireBattleTriggerCommand {
                trigger_id: 280_072,
            }),
            vec![EffectMarker::new(
                DEFENDER_SIDE_UID,
                EffectType::Trigger as i32,
                280_050,
                0,
            )]
        );
        assert!(
            env_manager
                .matching_get_buff_triggers(0, None, 110_500_111, 1)
                .is_empty(),
            "limit_one_turn=1 must block second fire in same round"
        );
        env_manager.begin_round();
        assert_eq!(
            env_manager.matching_get_buff_triggers(0, None, 110_500_111, 1),
            vec![280_072],
            "limit=0 unlimited trigger must re-arm on next round"
        );

        // Battle 9130109: trigger 13403 requires 2 layers of 2130014
        let mut layer_manager = BattleTriggerManager::seed(
            catalog,
            &Fight {
                battle_id: Some(9_130_109),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            layer_manager.matching_get_buff_triggers(-1, Some(913_010_901), 2_130_014, 1),
            vec![13_402]
        );
        layer_manager.fire(FireBattleTriggerCommand { trigger_id: 13_402 });
        assert_eq!(
            layer_manager.matching_get_buff_triggers(-1, Some(913_010_901), 2_130_014, 2),
            vec![13_403]
        );
    }
}
