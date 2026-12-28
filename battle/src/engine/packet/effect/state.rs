use super::*;

impl EffectPacket {
    pub fn move_front(
        changes: &crate::engine::manager::entity::position::MoveFrontChanges,
    ) -> ActEffect {
        ActEffect {
            target_id: Some(changes.target.uid),
            effect_type: Some(EffectType::Movefront as i32),
            effect_num: Some(changes.target.after),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            reserve_str: Some(
                changes
                    .displaced
                    .iter()
                    .map(|change| format!("{}#{}", change.uid, change.after))
                    .collect::<Vec<_>>()
                    .join("|"),
            ),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn move_back(
        changes: &crate::engine::manager::entity::position::MoveBackChanges,
    ) -> ActEffect {
        ActEffect {
            target_id: Some(changes.target.uid),
            effect_type: Some(EffectType::Moveback as i32),
            effect_num: Some(changes.target.after),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            reserve_str: Some(
                changes
                    .displaced
                    .iter()
                    .map(|change| format!("{}#{}", change.uid, change.after))
                    .collect::<Vec<_>>()
                    .join("|"),
            ),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn fight_task_update(
        change: &crate::engine::manager::fight_task::FightTaskChange,
    ) -> ActEffect {
        ActEffect {
            target_id: Some(0),
            effect_type: Some(EffectType::Fighttaskupdate as i32),
            fight_tasks: change.tasks.clone(),
            team_type: Some(change.team_type),
            ..Default::default()
        }
    }

    pub fn fight_progress_initialized(
        state: crate::engine::manager::fight_progress::FightProgressState,
    ) -> [ActEffect; 2] {
        [
            ActEffect {
                target_id: Some(i64::from(state.id)),
                effect_type: Some(EffectType::Progressmaxchange as i32),
                effect_num: Some(state.max),
                config_effect: Some(0),
                buff_act_id: Some(state.id),
                reserve_id: Some(0),
                reserve_str: Some(state.skill_id.to_string()),
                team_type: Some(0),
                effect_num1: Some(state.show_id),
                ..Default::default()
            },
            ActEffect {
                target_id: Some(i64::from(state.id)),
                effect_type: Some(EffectType::Progresschange as i32),
                effect_num: Some(state.value),
                config_effect: Some(0),
                buff_act_id: Some(state.id),
                reserve_id: Some(0),
                team_type: Some(0),
                effect_num1: Some(0),
                ..Default::default()
            },
        ]
    }

    pub fn fight_progress_changed(
        change: crate::engine::manager::fight_progress::FightProgressValueChange,
    ) -> ActEffect {
        let boundary = (change.origin.domain == crate::engine::skill::rule::RuleDomain::BuffAct)
            .then_some(if change.delta > 0 {
                change.after.max
            } else {
                0
            });
        Self::progress_delta(change.after.id, boundary, change.delta)
    }

    pub fn legacy_progress_changed(
        change: crate::engine::manager::fight_progress::LegacyProgressDelta,
    ) -> ActEffect {
        Self::progress_delta(0, Some(change.max), change.delta)
    }

    fn progress_delta(id: i32, boundary: Option<i32>, delta: i32) -> ActEffect {
        ActEffect {
            target_id: Some(i64::from(id)),
            effect_type: Some(EffectType::Progresschange as i32),
            effect_num: Some(delta),
            config_effect: Some(0),
            buff_act_id: Some(id),
            reserve_id: Some(0),
            reserve_str: boundary.map(|value| value.to_string()),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn career_change(target_uid: i64, career: i32, config_effect: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Changecareer as i32),
            effect_num: Some(career),
            config_effect: Some(config_effect),
            ..Default::default()
        }
    }

    pub fn contract_offer(owner_uid: i64, config_effect: i32, candidates: &[i64]) -> ActEffect {
        ActEffect {
            target_id: Some(owner_uid),
            effect_type: Some(EffectType::Notifiyherocontract as i32),
            effect_num: Some(0),
            config_effect: Some(config_effect),
            reserve_str: Some(
                candidates
                    .iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join("#"),
            ),
            ..Default::default()
        }
    }

    pub fn contract_owner(owner_uid: i64) -> ActEffect {
        ActEffect {
            target_id: Some(owner_uid),
            effect_type: Some(EffectType::Contranct as i32),
            effect_num: Some(0),
            ..Default::default()
        }
    }

    pub fn contract_bound(bound_uid: i64) -> ActEffect {
        ActEffect {
            target_id: Some(bound_uid),
            effect_type: Some(EffectType::Becontrancted as i32),
            effect_num: Some(0),
            ..Default::default()
        }
    }

    pub fn ex_point(change: ExPointApplyResult) -> ActEffect {
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(ex_point_effect_type(change)),
            effect_num: Some(change.applied_delta),
            config_effect: Some(change.config_effect),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn ex_point_resisted(target_uid: i64, resistance_id: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Resistances as i32),
            effect_num: Some(resistance_id),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn eureka(change: EurekaApplyResult) -> ActEffect {
        let effect_type = if change.effect_type == 0 {
            EffectType::Powerinfochange as i32
        } else {
            change.effect_type
        };
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(effect_type),
            effect_num: Some(change.applied_delta),
            config_effect: Some(change.power_id),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            power_info: (effect_type == EffectType::Powerinfochange as i32).then_some(PowerInfo {
                power_id: Some(change.power_id),
                num: Some(change.after),
                max: Some(change.max),
            }),
            ..Default::default()
        }
    }

    pub fn team_energy_change(team: i32, delta: i32) -> ActEffect {
        ActEffect {
            target_id: Some(0),
            effect_type: Some(EffectType::Teamenergychange as i32),
            effect_num: Some(team),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(delta),
            ..Default::default()
        }
    }

    pub fn direct_use_ex_skill(target_uid: i64) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Directuseexskill as i32),
            effect_num: Some(0),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn dead(target_uid: i64) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Dead as i32),
            effect_num: Some(0),
            ..Default::default()
        }
    }

    pub fn remove_entity_cards(target_uid: i64, team_type: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Removeentitycards as i32),
            effect_num: Some(0),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(team_type),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn change_hero(defeated_uid: i64, position: i32, entering: FightEntityInfo) -> ActEffect {
        ActEffect {
            target_id: Some(defeated_uid),
            effect_type: Some(EffectType::Changehero as i32),
            effect_num: Some(position),
            entity: Some(entering),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn call_monster_to_sub(team_type: i32, entity: FightEntityInfo) -> ActEffect {
        ActEffect {
            target_id: Some(0),
            effect_type: Some(EffectType::Callmonstertosub as i32),
            entity: Some(entity),
            team_type: Some(team_type),
            ..Default::default()
        }
    }

    pub fn remove_monster_sub(target_uid: i64, team_type: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Removemonstersub as i32),
            team_type: Some(team_type),
            ..Default::default()
        }
    }

    pub fn clear_monster_sub(team_type: i32, uids: &[i64]) -> ActEffect {
        ActEffect {
            target_id: Some(0),
            effect_type: Some(EffectType::Clearmonstersub as i32),
            reserve_str: Some(
                uids.iter()
                    .map(i64::to_string)
                    .collect::<Vec<_>>()
                    .join("#"),
            ),
            team_type: Some(team_type),
            ..Default::default()
        }
    }

    pub fn new_change_wave(fight: sonettobuf::Fight) -> ActEffect {
        ActEffect {
            effect_type: Some(EffectType::Newchangewave as i32),
            fight: Some(fight),
            ..Default::default()
        }
    }

    pub fn entity_status_update(target_uid: i64, status: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Entitystatusupdate as i32),
            effect_num: Some(status),
            ..Default::default()
        }
    }

    pub fn monster_change(mut entity: FightEntityInfo, config_effect: i32) -> ActEffect {
        entity.toughness_value = None;
        entity.toughness_point = None;
        entity.is_broken = None;
        ActEffect {
            target_id: entity.uid,
            effect_type: Some(EffectType::Monsterchange as i32),
            effect_num: entity.model_id,
            entity: Some(entity),
            config_effect: Some(config_effect),
            ..Default::default()
        }
    }

    pub fn multi_hp_change(entity: FightEntityInfo) -> ActEffect {
        ActEffect {
            target_id: entity.uid,
            effect_type: Some(EffectType::Multihpchange as i32),
            effect_num: entity.current_hp,
            entity: Some(entity),
            ..Default::default()
        }
    }

    pub fn monster_summon(
        target_uid: i64,
        entity: FightEntityInfo,
        config_effect: i32,
    ) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Summon as i32),
            effect_num: entity.model_id,
            entity: Some(entity),
            config_effect: Some(config_effect),
            ..Default::default()
        }
    }

    pub fn kill(target_uid: i64, config_effect: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Kill as i32),
            effect_num: Some(0),
            config_effect: Some(config_effect),
            ..Default::default()
        }
    }

    pub fn shield(target_uid: i64, value: i32, hurt_effect_type: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Shield as i32),
            effect_num: Some(value),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(hurt_effect_type),
            ..Default::default()
        }
    }

    pub fn shield_value_change(target_uid: i64, value: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Changeshield as i32),
            effect_num: Some(value),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(SHIELD_VALUE_CHANGE_RESERVE_ID),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn shield_delete(target_uid: i64, value: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Shielddel as i32),
            effect_num: Some(value),
            config_effect: Some(0),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn ex_point_max(
        change: crate::engine::manager::ex_point::ExPointMaxApplyResult,
    ) -> ActEffect {
        match change.wire {
            crate::engine::manager::ex_point::ExPointMaxWire::Delta => ActEffect {
                target_id: Some(change.target_uid),
                effect_type: Some(EffectType::Expointmaxadd as i32),
                effect_num: Some(change.applied_delta),
                config_effect: Some(0),
                effect_num1: Some(0),
                ..Default::default()
            },
            crate::engine::manager::ex_point::ExPointMaxWire::Special {
                max_add,
                ultimate_cost_offset,
            } => ActEffect {
                target_id: Some(change.target_uid),
                effect_type: Some(EffectType::Spexpointmaxadd as i32),
                effect_num: Some(0),
                config_effect: Some(0),
                reserve_str: Some(format!("{max_add}#{ultimate_cost_offset}")),
                effect_num1: Some(0),
                ..Default::default()
            },
        }
    }

    pub fn eureka_max_add(target_uid: i64, power_id: i32, delta: i32) -> ActEffect {
        ActEffect {
            target_id: Some(target_uid),
            effect_type: Some(EffectType::Powermaxadd as i32),
            effect_num: Some(delta),
            config_effect: Some(power_id),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            team_type: Some(0),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn toughness_recover(
        change: crate::engine::manager::toughness::ToughnessRecovery,
    ) -> ActEffect {
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(EffectType::Toughnessrecover as i32),
            effect_num: Some(0),
            config_effect: Some(change.config_effect),
            buff_act_id: Some(0),
            reserve_id: Some(0),
            reserve_str: Some(format!("{},{}", change.point, change.value)),
            team_type: Some(change.team_type),
            effect_num1: Some(0),
            ..Default::default()
        }
    }

    pub fn toughness_reset(change: crate::engine::manager::toughness::ToughnessReset) -> ActEffect {
        ActEffect {
            target_id: Some(change.target_uid),
            effect_type: Some(EffectType::Toughnessreset as i32),
            reserve_str: change.after.map(|after| {
                format!(
                    "{},{}|{},{}|{}",
                    after.point,
                    after.value,
                    after.max_point,
                    after.segment_value,
                    i32::from(after.broken),
                )
            }),
            ..Default::default()
        }
    }
}
