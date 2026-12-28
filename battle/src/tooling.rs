//! Explicit diagnostic surface for Battle Preview and BattleCheck.

mod previous_card_repeat;

pub mod damage {
    pub use crate::engine::damage::export::collect;
}

pub mod entity {
    pub use crate::dungeon::attacker::build_aid;
    pub use crate::engine::entity::{
        builder::EntityBuilder,
        input::{EquipmentBuildInput, HeroBuildInput},
        stats::{BattleBalance, Stats},
    };
}

pub mod replay {
    pub use super::previous_card_repeat::{authored_skill_rank, previous_card_repeat_rule};
    pub use crate::catalog::atomic::atomic_passive_skills;
    pub use crate::catalog::rouge2::side_buff_skills as rouge2_side_buff_skills;
    pub use crate::engine::auto_battle::ally_aim::ObservedAllyAim;
    pub use crate::engine::auto_battle::observed_card::{
        ObservedCardPick, ObservedQueuedCard, same_play,
    };
    pub use crate::engine::skill::behavior::poison::catapult::CatapultSpec;
    pub use crate::engine::{
        fight::rules::OwnedBattleSkill,
        fight::versions::FightWireSchema,
        manager::{
            buff::configured_buff_layer_limit,
            card::{CardOpType, CardSetup, RefilledCardSource},
            ex_point::ExPointKind,
        },
        runtime::{
            BattleRuntime as ReplayBattle, ClothSkillType, RuntimeOptions,
            determinism::{
                BulletCharge, BulletConditionRoll, CatapultChoice, ConditionOutcomes,
                ConditionRandomChoice, ConduitAimChoice, ConduitAimSlot, ConduitConditionRoll,
                ConfusedTargetChoice, CopiedBuffChoice, CrystalReuseChoice, DelegatedCasterChoice,
                HandCardChoice, HandEnchantCard, HandEnchantChoice, HandRankChoice,
                MoxieReductionResistanceChoice, PaidCardRankChoice, PreviousCardRepeatRoll,
                QteAllyBuffChoice, RandomBuffChoice, RandomBuffCopyChoice, RefillConversionChoice,
                RoundDeterminism, SkillTargetChoice, StatusGrantObservation, UltimateRepeatTargets,
            },
        },
    };

    pub use crate::engine::skill::{action::SkillRequest, rule::ConfiguredRuleKey};

    pub fn status_grant_spec(
        game: &'static config::GameDB,
        carrier: i32,
    ) -> Option<(i32, Vec<i32>)> {
        crate::engine::skill::buff_act::probability_status_grant::replay_spec(game, carrier)
    }

    pub use crate::engine::skill::buff_act::bullet::counted_bullet_act;

    pub fn buff_status(game: &'static config::GameDB, buff_id: i32) -> Option<i32> {
        crate::catalog::BattleCatalog::new(game)
            .buff_status(buff_id)
            .map(|status| status as i32)
    }

    pub fn hand_enchant_args(
        catalog: &super::scan::SkillEffectCatalog,
        skill_id: i32,
    ) -> Option<(i32, i32, usize)> {
        use crate::engine::skill::behavior::{card, classify::BehaviorKind};

        let mut slots = catalog
            .get(skill_id)?
            .slots
            .iter()
            .filter(|slot| slot.behavior.spec.kind == BehaviorKind::EnchantHand);
        let slot = slots.next()?;
        if slots.next().is_some() || slot.compiled_route.is_err() {
            return None;
        }
        let (enchant, duration, count) = card::enchant_args(&slot.behavior)?;
        Some((enchant.id(), duration, count))
    }

    pub fn delegates_ultimate(catalog: &super::scan::SkillEffectCatalog, skill_id: i32) -> bool {
        catalog.delegated_ultimate_target(skill_id).is_some()
    }

    pub fn behavior_rolls_damage_crit(config_effect: i32) -> bool {
        config_effect == crate::engine::skill::behavior::registry::DAMAGE_REAL_LOST_LIFE_KEY.opcode
    }

    pub fn poison_crit_act_id() -> i32 {
        crate::engine::skill::buff_act::registry::POISON_KEY.opcode
    }

    pub fn deadly_poison_crit_act_id() -> i32 {
        crate::engine::skill::buff_act::registry::DEADLY_POISON_KEY.opcode
    }

    pub fn plan_auto_with_ally_aims(
        runtime: &ReplayBattle,
        request: &sonettobuf::AutoRoundRequest,
        aims: &[ObservedAllyAim],
    ) -> Result<sonettobuf::AutoRoundReply, String> {
        runtime.plan_auto_with_ally_aims(request, aims)
    }

    pub fn rolls_auto_ally_aim(runtime: &ReplayBattle, skill_id: i32) -> bool {
        runtime.rolls_auto_ally_aim(skill_id)
    }

    pub fn active_skill_slot(
        runtime: &ReplayBattle,
        source_uid: i64,
        skill_id: i32,
        device: bool,
    ) -> i32 {
        runtime.active_skill_slot(source_uid, skill_id, device)
    }

    pub fn loaded_passive_skills(runtime: &ReplayBattle, uid: i64) -> &[i32] {
        runtime.loaded_passive_skills(uid)
    }

    pub fn plan_auto_with_observations(
        runtime: &ReplayBattle,
        request: &sonettobuf::AutoRoundRequest,
        aims: &[ObservedAllyAim],
        card_pick: Option<&ObservedCardPick>,
    ) -> Result<sonettobuf::AutoRoundReply, String> {
        runtime.plan_auto_with_observations(request, aims, card_pick)
    }

    pub fn uses_current_round_setup(wire: Option<i32>) -> bool {
        use crate::engine::fight::versions::FightVersion;

        FightVersion::declared(wire) == Some(FightVersion::V7)
    }

    pub fn seed_observed_redeal(
        runtime: &mut ReplayBattle,
        hand: &[sonettobuf::CardInfo],
    ) -> Result<(), String> {
        runtime.seed_observed_redeal(hand)
    }

    pub fn resync_observed_state(
        runtime: &mut ReplayBattle,
        captured: &sonettobuf::FightRound,
    ) -> Result<Vec<String>, String> {
        runtime.resync_observed_state(captured)
    }
}

pub mod scan {
    pub use crate::engine::{
        entity::{destiny::Destiny, passive::Passive},
        manager::buff::BuffPolicy,
        skill::{
            condition::{
                ConditionCompare, ConditionTiming, ParsedCondition, ParsedConditionKind,
                parse_conditions,
            },
            effect::{
                ParsedBehavior, ParsedSkillEffect, SkillEffectCatalog, SkillEffectSlot,
                catalog::RuleIssueReason,
            },
            rule::{
                SetupStage,
                route::{ConditionDriver, ConditionRoute, RouteError, RouteOptions},
            },
            target::{TargetRequest, is_supported_target, request::SOURCE_TARGET_CODE},
        },
    };

    pub mod hero_skill {
        pub use crate::engine::entity::skill::{parse_skill_group, split_ids};
    }

    pub fn is_random_enemy_by_rng(target_code: i32) -> bool {
        crate::engine::skill::target::resolve::is_random_enemy_by_rng(target_code)
    }

    pub fn is_random_ally_by_rng(target_code: i32) -> bool {
        crate::engine::skill::target::resolve::is_random_ally_by_rng(target_code)
    }

    pub mod halo {
        pub use crate::engine::buff::halo::carriers;
    }

    pub mod behavior {
        use super::{ParsedCondition, ParsedConditionKind, SkillEffectSlot};
        use crate::engine::skill::{
            behavior::registry::CardPlayRole, condition::none::NoneMode, rule::SetupStage,
        };

        pub use crate::engine::skill::behavior::buff::{random_arsenal_pool, random_buff_pool};
        pub use crate::engine::skill::behavior::magic_circle::opposing_array_route_gaps;
        pub use crate::engine::skill::behavior::{
            has_destination, is_slot_supported, is_supported,
        };

        pub fn missing_queue_preparation_route(slot: &SkillEffectSlot) -> bool {
            let Some(definition) = registry::find(&slot.behavior) else {
                return false;
            };
            definition.card_play_role == CardPlayRole::QueuePreparation
                && slot.compiled_route.is_ok()
                && requires_queue_commit(&slot.conditions)
                && slot
                    .compiled_setup_keys(SetupStage::GeneratedCard, 0)
                    .is_ok_and(|keys| keys.is_empty())
        }

        fn requires_queue_commit(conditions: &[ParsedCondition]) -> bool {
            conditions.iter().any(|condition| match &condition.kind {
                ParsedConditionKind::None(NoneMode::ActionQueueCommitted) => true,
                ParsedConditionKind::Any(alternatives) => {
                    !alternatives.is_empty()
                        && alternatives
                            .iter()
                            .all(|group| requires_queue_commit(group))
                }
                _ => false,
            })
        }

        pub mod classify {
            pub use crate::engine::skill::behavior::classify::{BehaviorKind, BehaviorSpec};
        }

        pub mod registry {
            pub use crate::engine::skill::behavior::{classify::BehaviorKind, registry::find};
        }
    }

    pub mod buff_act {
        pub mod effect_time {
            pub use crate::engine::skill::buff_act::effect_time::{
                BuffActEvent, classify, supports_duration_policy,
            };
        }

        pub mod registry {
            pub use crate::engine::skill::buff_act::registry::{
                BuffActDestination, BuffActKind, ParsedBuffAct, destination,
                destination_for_feature, find, has_authored_description, owns_buff_duration,
                owns_duration, resolve_feature, runtime_event,
            };
        }

        pub mod wire {
            pub use crate::engine::skill::buff_act::wire::{WirePhase, find};
        }
    }

    pub mod condition_registry {
        pub use crate::engine::skill::condition::registry::{SetupMultiplicity, find_key};
    }

    pub mod effect_catalog {
        pub use crate::engine::skill::effect::catalog::global;
    }
}

pub fn damage_tracing_enabled() -> bool {
    crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage)
}

pub fn unstarted_battle(
    catalog: crate::catalog::BattleCatalog,
    fight: sonettobuf::Fight,
) -> Result<crate::Battle, String> {
    Ok(crate::Battle::from_runtime(replay::ReplayBattle::new(
        catalog,
        fight,
        Default::default(),
    )?))
}

pub fn into_battle(runtime: replay::ReplayBattle) -> crate::Battle {
    crate::Battle::from_runtime(runtime)
}

pub fn start_reply(runtime: &replay::ReplayBattle) -> sonettobuf::StartDungeonReply {
    let (fight, round) = runtime.start_state();
    sonettobuf::StartDungeonReply {
        fight: Some(fight.clone()),
        round: round.cloned(),
    }
}

pub fn opening_hand_size(fight: &sonettobuf::Fight) -> usize {
    use crate::engine::fight::versions::FightVersion;

    crate::engine::manager::card::hand_size(
        fight,
        FightVersion::declared(fight.version).unwrap_or_default(),
    )
}

pub fn configured_opening_cards(game_data: &config::GameDB, episode_id: i32) -> Option<String> {
    crate::catalog::configured_teaching_cards(game_data, episode_id)
        .map(|cards| cards.opening_cards)
}

pub fn moxie_down_resistance_attribute_id() -> i32 {
    crate::engine::entity::attr::AttrId::MoxieDownResistance.id()
}

pub fn conduit_ex_point_type() -> i32 {
    crate::engine::manager::ex_point::ExPointKind::DevicePower.as_wire()
}

pub fn conduit_ex_point_overflow_bank_act() -> i32 {
    crate::engine::skill::buff_act::registry::definitions()
        .find(|definition| {
            definition.kind
                == crate::engine::skill::buff_act::registry::BuffActKind::DeviceExPointOverflowBank
        })
        .expect("device overflow bank has a registry owner")
        .key
        .opcode
}

pub fn ultimate_ignores_limit(
    catalog: crate::catalog::BattleCatalog,
    fight: &sonettobuf::Fight,
    owner_uid: i64,
    skill_id: i32,
) -> Result<bool, String> {
    let version =
        crate::engine::fight::versions::FightVersion::declared(fight.version).unwrap_or_default();
    let managers =
        crate::engine::manager::BattleManagers::seeded_with_catalog(catalog, fight, version)
            .map_err(|error| format!("{error:#}"))?;
    Ok(crate::engine::mechanic::card::CardMechanic
        .ultimate_ignores_limit(&managers, owner_uid, skill_id))
}

pub fn system_plan_rules(
    tables: &config::GameDB,
    fight: &sonettobuf::Fight,
    plan_id: i32,
) -> Result<crate::tower::ExtraRules, crate::tower::TowerRuleError> {
    crate::tower::system_plan_rules(tables, fight, plan_id)
}

pub fn configured_conduit_skill_ids(
    game_data: &config::GameDB,
    model_id: i32,
    skill_level: i32,
    destiny_stone: i32,
) -> Result<Option<Vec<i32>>, String> {
    crate::catalog::configured_conduit_skill_ids(game_data, model_id, skill_level, destiny_stone)
        .map_err(|error| format!("{error:?}"))
}

pub fn configured_conduit_skill_ids_for_rank(
    game_data: &config::GameDB,
    model_id: i32,
    skill_level: i32,
    destiny_stone: i32,
    destiny_rank: i32,
) -> Result<Option<Vec<i32>>, String> {
    crate::catalog::configured_conduit_skill_ids_for_rank(
        game_data,
        model_id,
        skill_level,
        destiny_stone,
        destiny_rank,
    )
    .map_err(|error| format!("{error:?}"))
}

pub fn configured_trial_skill_ids(trial_id: i32) -> Result<Vec<i32>, String> {
    let (entity, _) = crate::engine::entity::builder::EntityBuilder::configured_trial(
        crate::catalog::BattleCatalog::global(),
        trial_id,
        -1,
        1,
        1,
    )
    .map_err(|error| error.to_string())?;
    Ok(entity
        .skill_group1
        .into_iter()
        .chain(entity.skill_group2)
        .chain(entity.ex_skill.filter(|skill_id| *skill_id > 0))
        .chain(entity.passive_skill)
        .collect())
}

pub fn shell_process_spec(game_data: &'static config::GameDB, buff_id: i32) -> Option<(i32, i32)> {
    let spec = crate::engine::skill::buff_act::shell::resolve_process_spec(
        crate::catalog::BattleCatalog::new(game_data),
        buff_id,
    )?;
    Some((spec.deployed_buff_id, spec.moxie_delta))
}
