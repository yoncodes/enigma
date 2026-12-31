use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::engine::manager::card::enchant::collect_round_end_current_hp_losses;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettlementSide {
    Attacker,
    Defender,
}

impl SettlementSide {
    const fn defender_card_cleanup(self) -> drain::DefenderCardCleanupOwner {
        match self {
            Self::Attacker => drain::DefenderCardCleanupOwner::ScheduledRoundPhase,
            Self::Defender => drain::DefenderCardCleanupOwner::DeathAction,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettlementStep {
    OwnerEvent(EventKind),
    Settlement,
    PostSettlement,
    ResetEureka,
}

const ATTACKER_SETTLEMENT: &[SettlementStep] = &[
    SettlementStep::Settlement,
    SettlementStep::OwnerEvent(EventKind::RoundEndEntitySettlement),
    SettlementStep::OwnerEvent(EventKind::RoundEndAfterSettlement),
    SettlementStep::PostSettlement,
    SettlementStep::ResetEureka,
];

const DEFENDER_SETTLEMENT: &[SettlementStep] = &[
    SettlementStep::Settlement,
    SettlementStep::OwnerEvent(EventKind::RoundEndEntitySettlement),
    SettlementStep::OwnerEvent(EventKind::RoundEndAfterSettlement),
    SettlementStep::PostSettlement,
    SettlementStep::ResetEureka,
];

pub struct EntitySettlement {
    pub output: DrainResult,
    pub settled_buffs: Vec<crate::engine::event::payload::BuffChangeEvent>,
}

pub fn run_attacker_round_end(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let entity_owners = pool
        .attacker_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    let mut result = run_no_action_round(
        managers,
        pool,
        catalog,
        determinism,
        context,
        &entity_owners,
    )?;
    let mut owners = entity_owners;
    owners.extend(pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID));
    owners.push(crate::engine::fight::rules::ATTACKER_SIDE_UID);
    let cleanup = SettlementSide::Attacker.defender_card_cleanup();
    append(
        &mut result,
        drain::run_grouped_owner_event_lanes_with_cleanup(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::SmallRoundEnd),
            &owners,
            &[drain::ReactionLane::BuffActs, drain::ReactionLane::Skills],
            cleanup,
        )?,
    );
    append(
        &mut result,
        run_duration_advances_for_event(
            managers,
            pool,
            catalog,
            determinism,
            context,
            EventKind::SmallRoundEnd,
            &owners,
        )?,
    );
    append(
        &mut result,
        drain::run_grouped_owner_event_lanes_with_cleanup(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::RoundEnd),
            &owners,
            &[drain::ReactionLane::BuffActs],
            cleanup,
        )?,
    );
    append(
        &mut result,
        drain::run_attacker_round_end_skills(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &owners,
        )?,
    );
    let mut settlement_owners = owners;
    settlement_owners.push(crate::engine::manager::emitter::UID);
    append(
        &mut result,
        run_entity_settlement(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &settlement_owners,
            SettlementSide::Attacker,
        )?
        .output,
    );
    append(
        &mut result,
        run_card_enchant_round_end(managers, pool, catalog, determinism, context)?,
    );
    Ok(result)
}

pub fn run_round_end_after_deal(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let mut owners = pool
        .attacker_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    owners.extend(pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID));
    owners.push(crate::engine::fight::rules::ATTACKER_SIDE_UID);
    drain::run_group_event(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::Kind(EventKind::RoundEndAfterDeal),
        drain::ReactionLane::BuffActs,
        Some(&owners),
    )
}

fn run_card_enchant_round_end(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let battle_catalog = managers.catalog();
    let losses = collect_round_end_current_hp_losses(managers.card.hand(), |enchant_id| {
        battle_catalog.card_enchant_current_hp_loss_permille(enchant_id)
    });
    let commands = losses
        .into_iter()
        .filter_map(|loss| {
            let current_hp = managers.hp.current(loss.owner_uid);
            let amount = (i64::from(current_hp) * i64::from(loss.permille) / 1000)
                .clamp(0, i64::from(i32::MAX)) as i32;
            (amount > 0).then_some(crate::engine::manager::hp::HpCommand::Lose(
                crate::engine::manager::hp::HpLoss {
                    origin: crate::engine::skill::rule::CommandOrigin {
                        domain: crate::engine::skill::rule::RuleDomain::Lifecycle,
                        key: crate::engine::skill::rule::DefinitionKey::new(0, "ScaldingRoundEnd"),
                    },
                    source_uid: loss.owner_uid,
                    target_uid: loss.owner_uid,
                    amount,
                    config_effect: 0,
                    hurt: Some(crate::engine::manager::hp::HurtInfoData {
                        from_uid: loss.owner_uid,
                        is_crit: false,
                        career_restraint: false,
                        reduce_hp: -amount,
                        effect_id: 0,
                        skill_id: 0,
                        damage_from: crate::engine::manager::hp::HurtDamageFromType::None,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type:
                            sonettobuf::effect_type_enum::EffectType::Enchantburndamage as i32,
                        display_amount: Some(amount),
                    }),
                },
            ))
        })
        .collect::<Vec<_>>();
    if commands.is_empty() {
        return Ok(DrainResult::default());
    }
    drain::run_command_group(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::HpBatch(commands))],
    )
}

fn run_card_enchant_duration_advance(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::AdvanceEnchantDuration(
                crate::engine::manager::card::CardAdvanceEnchantDuration {
                    origin: CommandOrigin {
                        domain: RuleDomain::Lifecycle,
                        key: DefinitionKey::new(0, "CardEnchantDurationAdvance"),
                    },
                    dec_stage: effect_time::ROUND_END_ENTITY_SETTLEMENT,
                    team_type: 1,
                },
            ),
        ))],
    )
}

pub fn run_finished_attacker_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let mut owners = pool
        .attacker_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    owners.extend(pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID));
    let version = managers.fight_version();
    let access = BattleAccess::new(managers, pool, catalog, determinism, context);
    let small_round_end = BattleEvent::Kind(EventKind::SmallRoundEnd);
    let cleanup = SettlementSide::Attacker.defender_card_cleanup();
    let mut result = match version {
        FightVersion::V7 => drain::run_grouped_owner_event_lanes_with_cleanup(
            access,
            small_round_end,
            &owners,
            &[drain::ReactionLane::BuffActs, drain::ReactionLane::Skills],
            cleanup,
        )?,
        _ => drain::run_group_event(
            access,
            small_round_end,
            drain::ReactionLane::BuffActs,
            Some(&owners),
        )?,
    };
    append(
        &mut result,
        run_duration_advances_for_event(
            managers,
            pool,
            catalog,
            determinism,
            context,
            EventKind::SmallRoundEnd,
            &owners,
        )?,
    );
    append(
        &mut result,
        drain::run_grouped_owner_event_lanes_with_cleanup(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::RoundEnd),
            &owners,
            &[drain::ReactionLane::BuffActs],
            cleanup,
        )?,
    );
    append(
        &mut result,
        drain::run_attacker_round_end_skills(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &owners,
        )?,
    );
    owners.push(crate::engine::manager::emitter::UID);
    append(
        &mut result,
        run_entity_settlement(
            managers,
            pool,
            catalog,
            determinism,
            context,
            &owners,
            SettlementSide::Attacker,
        )?
        .output,
    );
    Ok(result)
}

pub(in crate::engine::runtime) fn run_terminal_attacker_transition(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let refresh = run_committed_terminal_conduit_roster_refresh(
        managers,
        pool,
        catalog,
        determinism,
        context,
    )?;
    if refresh.frames.is_empty() {
        return Ok(refresh);
    }
    let mut result = DrainResult::default();
    push_cue(&mut result.frames, RoundCue::SmallRoundEnd { team_type: 1 });
    append(&mut result, refresh);
    push_cue(&mut result.frames, RoundCue::ClearUniversalCard);
    Ok(result)
}

fn run_duration_advances_for_event(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    event: EventKind,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    let ops = effect_time::duration_stages_for_event(event).map(|take_stage| {
        RuleOp::Command(BattleCommand::Buff(BuffCommand::AdvanceDuration(
            BuffDurationAdvance::new(take_stage, owner_uids.to_vec(), None)
                .expect("event duration stage is registered"),
        )))
    });
    drain::run_command_group(managers, pool, catalog, determinism, context, ops)
}

pub fn run_after_ai_round_end(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let (mut result, settled_buffs) =
        run_defender_settlement(managers, pool, catalog, determinism, context)?;
    let living_defenders = pool
        .runtime_view(managers)
        .defender_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .count();
    managers
        .card
        .record_small_round_end_defender_count(living_defenders);
    append(
        &mut result,
        run_round_end_transition(managers, pool, catalog, determinism, context, settled_buffs)?,
    );
    Ok(result)
}

pub fn run_after_ai_round_end_with_ai_refill(
    fight: &sonettobuf::Fight,
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let (mut result, settled_buffs) =
        run_defender_settlement(managers, pool, catalog, determinism, context)?;
    let living_defenders = pool
        .runtime_view(managers)
        .defender_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .count();
    managers
        .card
        .record_small_round_end_defender_count(living_defenders);
    append(
        &mut result,
        run_round_end_transition_with_ai_refill(
            fight,
            managers,
            pool,
            catalog,
            determinism,
            context,
            settled_buffs,
        )?,
    );
    Ok(result)
}

pub(super) fn defender_round_owner_uids(pool: &TargetPool, managers: &BattleManagers) -> Vec<i64> {
    let mut main = pool
        .defender_main
        .iter()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| (entity.position, entity.uid))
        .collect::<Vec<_>>();
    for uid in managers.entity.ordered_uids() {
        if !main.iter().any(|(_, existing)| *existing == uid)
            && managers.hp.current(uid) > 0
            && managers.entity.team_type(uid)
                == Some(crate::engine::fight::rules::Side::Defender.team_type())
            && managers.entity.roster_lane(uid)
                == Some(crate::engine::manager::entity::RosterLane::Main)
        {
            let position = managers
                .entity
                .snapshot(uid)
                .and_then(|entity| entity.position)
                .unwrap_or(i32::MAX);
            main.push((position, uid));
        }
    }
    main.sort_by_key(|(position, _)| *position);
    let mut owners = main.into_iter().map(|(_, uid)| uid).collect::<Vec<_>>();
    owners.extend(
        pool.defender_all
            .iter()
            .filter(|entity| {
                managers.hp.current(entity.uid) > 0
                    && managers.entity.roster_lane(entity.uid)
                        == Some(crate::engine::manager::entity::RosterLane::Special)
            })
            .map(|entity| entity.uid),
    );
    owners.extend(pool.assist_boss(crate::engine::fight::rules::DEFENDER_SIDE_UID));
    owners.push(crate::engine::fight::rules::DEFENDER_SIDE_UID);
    owners
}

fn run_defender_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<
    (
        DrainResult,
        Vec<crate::engine::event::payload::BuffChangeEvent>,
    ),
    DrainError,
> {
    let owners = defender_round_owner_uids(pool, managers);
    let small_round_end = |managers: &mut BattleManagers, determinism: &mut RoundDeterminism| {
        drain::run_grouped_owner_event_lanes(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::SmallRoundEnd),
            &owners,
            &[drain::ReactionLane::BuffActs, drain::ReactionLane::Skills],
        )
    };
    let small_first = managers.fight_version() == FightVersion::V7;
    let mut result = DrainResult::default();
    if small_first {
        append(&mut result, small_round_end(managers, determinism)?);
    }
    append(
        &mut result,
        drain::run_grouped_owner_event_lanes_with_cleanup(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::Kind(EventKind::RoundEnd),
            &owners,
            &[drain::ReactionLane::BuffActs, drain::ReactionLane::Skills],
            drain::DefenderCardCleanupOwner::DeathAction,
        )?,
    );
    if !small_first {
        append(&mut result, small_round_end(managers, determinism)?);
    }
    let settlement_pool = pool.runtime_view(managers);
    let settlement_owners = defender_round_owner_uids(&settlement_pool, managers);
    let settlement = run_entity_settlement(
        managers,
        &settlement_pool,
        catalog,
        determinism,
        context,
        &settlement_owners,
        SettlementSide::Defender,
    )?;
    let settled_buffs = settlement.settled_buffs;
    append(&mut result, settlement.output);
    Ok((result, settled_buffs))
}

fn run_round_end_transition(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    settled_buffs: Vec<crate::engine::event::payload::BuffChangeEvent>,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    push_cue(&mut result.frames, RoundCue::SmallRoundEnd { team_type: 1 });
    append(
        &mut result,
        run_ai_played_card_settlement(managers, pool, catalog, determinism, context)?,
    );
    append(
        &mut result,
        run_round_end_transition_tail(
            managers,
            pool,
            catalog,
            determinism,
            context,
            settled_buffs,
        )?,
    );
    Ok(result)
}

fn run_round_end_transition_with_ai_refill(
    fight: &sonettobuf::Fight,
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    settled_buffs: Vec<crate::engine::event::payload::BuffChangeEvent>,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    push_cue(&mut result.frames, RoundCue::SmallRoundEnd { team_type: 1 });
    append(
        &mut result,
        run_ai_played_card_settlement(managers, pool, catalog, determinism, context)?,
    );
    if managers.terminal_outcome().is_none() {
        append(
            &mut result,
            super::refill::run_ai_hand_refill(
                fight,
                managers,
                pool,
                catalog,
                determinism,
                context,
            )?,
        );
    }
    append(
        &mut result,
        run_round_end_transition_tail(
            managers,
            pool,
            catalog,
            determinism,
            context,
            settled_buffs,
        )?,
    );
    Ok(result)
}

fn run_round_end_transition_tail(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    settled_buffs: Vec<crate::engine::event::payload::BuffChangeEvent>,
) -> Result<DrainResult, DrainError> {
    let mut result = DrainResult::default();
    append(
        &mut result,
        run_remove_unready_ultimates(managers, pool, catalog, determinism, context)?,
    );
    append(
        &mut result,
        run_committed_terminal_conduit_roster_refresh(
            managers,
            pool,
            catalog,
            determinism,
            context,
        )?,
    );
    push_cue(&mut result.frames, RoundCue::ClearUniversalCard);
    append(
        &mut result,
        run_round_end_final_settlement(
            managers,
            pool,
            catalog,
            determinism,
            context,
            settled_buffs,
        )?,
    );
    let refresh = run_conduit_roster_refresh(managers, pool, catalog, determinism, context)?;
    if !refresh.frames.is_empty() {
        let mut phase = begin_round_phase(RoundPhase::PostSettlementConduitRosterRefresh);
        append_round_phase(&mut phase, refresh);
        append(&mut result, phase);
    }
    Ok(result)
}

fn run_ai_played_card_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    if managers.terminal_outcome().is_some() || !managers.card.ai_hand_managed() {
        return Ok(DrainResult::default());
    }
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "AiPlayedCardSettlement"),
    };
    let mut defeated_uids: Vec<i64> = pool
        .defender_all
        .iter()
        .map(|entity| entity.uid)
        .chain(managers.entity.ordered_uids().filter(|uid| {
            managers.entity.team_type(*uid)
                == Some(crate::engine::fight::rules::Side::Defender.team_type())
        }))
        .filter(|&uid| managers.hp.current(uid) <= 0)
        .collect();
    defeated_uids.sort_unstable();
    defeated_uids.dedup();
    let defeated: std::sync::Arc<[i64]> = defeated_uids.into();
    let mut result = drain::run(
        managers,
        pool,
        catalog,
        determinism,
        context,
        [RuleOp::Command(BattleCommand::Card(
            CardCommand::SettleAiPlayedCards(
                crate::engine::manager::card::CardSettleAiPlayedCards { origin, defeated },
            ),
        ))],
    )?;
    let composed_owners = result
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Card(changes) => Some(changes.composed_owners.as_slice()),
            _ => None,
        })
        .flatten()
        .copied()
        .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(*owner_uid))
        .map(|owner_uid| (owner_uid, 1))
        .collect::<Vec<_>>();
    if !composed_owners.is_empty() {
        let ops = composed_owners.into_iter().flat_map(|reward| {
            super::card_rewards::changes(origin, [reward])
                .into_iter()
                .map(|change| {
                    RuleOp::Command(BattleCommand::ExPoint(ExPointCommand::Change(change)))
                })
        });
        append(
            &mut result,
            drain::run_command_group(managers, pool, catalog, determinism, context, ops)?,
        );
    }
    Ok(result)
}

fn run_remove_unready_ultimates(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    if managers.terminal_outcome().is_some() {
        return Ok(DrainResult::default());
    }
    let removals = managers
        .card
        .hand()
        .iter()
        .enumerate()
        .rev()
        .filter_map(|(index, card)| {
            if card.temp_card.unwrap_or(false) {
                return None;
            }
            let owner_uid = card.uid?;
            let entity = pool
                .attacker_main
                .iter()
                .find(|entity| entity.uid == owner_uid)?;
            if !crate::engine::mechanic::card::CardMechanic
                .is_dealt_ultimate(managers, card, entity)
                || crate::engine::mechanic::card::CardMechanic.ultimate_ready(managers, entity)
            {
                return None;
            }
            Some((owner_uid, index))
        })
        .collect::<Vec<_>>();
    if removals.is_empty() {
        return Ok(DrainResult::default());
    }
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "RoundEndUnreadyUltimate"),
    };
    let mut result = DrainResult::default();
    for (owner_uid, index) in removals {
        append(
            &mut result,
            drain::run_command_group(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::Card(
                    CardCommand::RemoveUnreadyUltimate {
                        origin,
                        owner_uid,
                        index,
                        team_type: 1,
                    },
                ))],
            )?,
        );
    }
    Ok(result)
}

fn run_committed_terminal_conduit_roster_refresh(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    if managers.terminal_outcome().is_none() {
        return Ok(DrainResult::default());
    }
    let refresh = run_conduit_roster_refresh(managers, pool, catalog, determinism, context)?;
    if refresh.frames.is_empty() {
        return Ok(refresh);
    }
    let mut result = begin_round_phase(RoundPhase::TerminalConduitRosterRefresh);
    append_round_phase(&mut result, refresh);
    Ok(result)
}

fn run_conduit_roster_refresh(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> Result<DrainResult, DrainError> {
    let commands = managers
        .conduit
        .roster_refresh_commands(&managers.hp)
        .into_iter()
        .map(|command| RuleOp::Command(BattleCommand::Conduit(command)))
        .collect::<Vec<_>>();
    if commands.is_empty() {
        return Ok(DrainResult::default());
    }
    drain::run_command_group(managers, pool, catalog, determinism, context, commands)
}

pub fn run_entity_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    owner_uids: &[i64],
    side: SettlementSide,
) -> Result<EntitySettlement, DrainError> {
    let schedule = match side {
        SettlementSide::Attacker => ATTACKER_SETTLEMENT,
        SettlementSide::Defender => DEFENDER_SETTLEMENT,
    };
    let cleanup = side.defender_card_cleanup();
    let mut result = DrainResult::default();
    let mut settlement_changes = Vec::new();
    let mut active_owner_uids = owner_uids
        .iter()
        .copied()
        .filter(|owner_uid| {
            pool.entity(*owner_uid).is_none() || managers.hp.current(*owner_uid) > 0
        })
        .collect::<Vec<_>>();
    for step in schedule {
        let next = match step {
            SettlementStep::OwnerEvent(kind) => {
                let event = BattleEvent::Kind(*kind);
                if *kind == EventKind::RoundEndAfterSettlement {
                    let mut result = drain::run_grouped_owner_event_lanes_with_cleanup(
                        BattleAccess::new(managers, pool, catalog, determinism, context),
                        event.clone(),
                        &active_owner_uids,
                        &[drain::ReactionLane::BuffActs],
                        cleanup,
                    )?;
                    let take_stage = effect_time::ROUND_END_AFTER_SETTLEMENT;
                    let targets = managers
                        .buff
                        .duration_targets(take_stage, &active_owner_uids);
                    let mut tail = drain::run_settlement_tail_with_cleanup(
                        BattleAccess::new(managers, pool, catalog, determinism, context),
                        &active_owner_uids,
                        super::duration::owned_duration_ops(take_stage, targets),
                        cleanup,
                    )?;
                    if let Some(index) = tail.events.iter().position(|item| item == &event) {
                        tail.events.remove(index);
                    }
                    append(&mut result, tail);
                    result
                } else {
                    drain::run_grouped_owner_event_lanes_with_cleanup(
                        BattleAccess::new(managers, pool, catalog, determinism, context),
                        event,
                        &active_owner_uids,
                        &[drain::ReactionLane::Skills],
                        cleanup,
                    )?
                }
            }
            SettlementStep::Settlement => {
                let mut settlement = super::run_round_end_settlement_with_cleanup(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    &active_owner_uids,
                    cleanup,
                )?;
                if side == SettlementSide::Attacker {
                    append_round_phase(
                        &mut settlement,
                        run_card_enchant_duration_advance(
                            managers,
                            pool,
                            catalog,
                            determinism,
                            context,
                        )?,
                    );
                }
                settlement_changes = settlement
                    .events
                    .iter()
                    .filter_map(|event| match event {
                        BattleEvent::BuffChanged(change) | BattleEvent::BuffRemoved(change)
                            if change.after_amount < change.before_amount =>
                        {
                            Some(*change)
                        }
                        _ => None,
                    })
                    .collect();
                settlement
            }
            SettlementStep::PostSettlement => {
                if settlement_changes.is_empty() {
                    DrainResult::default()
                } else {
                    drain::run_grouped_owner_event_lanes_with_cleanup(
                        BattleAccess::new(managers, pool, catalog, determinism, context),
                        BattleEvent::PostSettlement(settlement_changes.clone()),
                        &active_owner_uids,
                        &[drain::ReactionLane::BuffActs, drain::ReactionLane::Skills],
                        cleanup,
                    )?
                }
            }
            SettlementStep::ResetEureka => drain::run(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [RuleOp::Command(BattleCommand::Eureka(
                    EurekaCommand::ResetRound {
                        owner_uids: active_owner_uids.clone(),
                    },
                ))],
            )?,
        };
        if matches!(
            step,
            SettlementStep::OwnerEvent(EventKind::RoundEndEntitySettlement)
        ) {
            append_round_phase(&mut result, next);
        } else {
            append(&mut result, next);
        }
        if matches!(step, SettlementStep::Settlement) {
            active_owner_uids.retain(|owner_uid| {
                pool.entity(*owner_uid).is_none() || managers.hp.current(*owner_uid) > 0
            });
        }
    }
    Ok(EntitySettlement {
        output: result,
        settled_buffs: settlement_changes,
    })
}

pub fn run_round_end_final_settlement(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    settled_buffs: Vec<crate::engine::event::payload::BuffChangeEvent>,
) -> Result<DrainResult, DrainError> {
    let pool = &pool.runtime_view(managers);
    let owner_uids = final_settlement_owner_order(pool, managers);
    let take_stage = effect_time::ROUND_END_FINAL_SETTLEMENT;
    let side_owners = [
        crate::engine::fight::rules::ATTACKER_SIDE_UID,
        crate::engine::manager::emitter::UID,
        crate::engine::fight::rules::DEFENDER_SIDE_UID,
    ];
    let mut attacker_initial_owners = Vec::new();
    let mut defender_initial_owners = Vec::new();
    for owner_uid in &owner_uids {
        if *owner_uid == crate::engine::fight::rules::ATTACKER_SIDE_UID
            || *owner_uid == crate::engine::manager::emitter::UID
            || (!side_owners.contains(owner_uid) && pool.source_is_attacker(*owner_uid))
        {
            attacker_initial_owners.push(*owner_uid);
        } else {
            defender_initial_owners.push(*owner_uid);
        }
    }
    for assist in pool.assist_boss(crate::engine::fight::rules::ATTACKER_SIDE_UID) {
        if !attacker_initial_owners.contains(&assist) {
            attacker_initial_owners.push(assist);
        }
    }
    for assist in pool.assist_boss(crate::engine::fight::rules::DEFENDER_SIDE_UID) {
        if !defender_initial_owners.contains(&assist) {
            defender_initial_owners.push(assist);
        }
    }
    let mut result = begin_round_phase(RoundPhase::RoundEndFinalSettlement);
    if managers.fight_version() == FightVersion::V7 {
        let attacker_entity_expiring = managers
            .buff
            .duration_targets(take_stage, &owner_uids)
            .into_iter()
            .filter(|target| {
                target.remaining == 1
                    && !side_owners.contains(&target.owner_uid)
                    && pool.source_is_attacker(target.owner_uid)
            })
            .collect::<Vec<_>>();
        append_round_phase(
            &mut result,
            run_owned_duration_advances(
                managers,
                pool,
                catalog,
                determinism,
                context,
                take_stage,
                attacker_entity_expiring,
            )?,
        );
    }
    let initial = drain::run_grouped_owner_event_lanes(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::BuffsSettled(settled_buffs.clone()),
        &attacker_initial_owners,
        &[drain::ReactionLane::BuffActs, drain::ReactionLane::Skills],
    )?;
    append_round_phase(&mut result, initial);
    for team in [1, 2] {
        if let Some(advance) = crate::engine::mechanic::array_lifetime::advance(managers, team) {
            append_round_phase(
                &mut result,
                drain::run_command_group_as(
                    managers,
                    pool,
                    catalog,
                    determinism,
                    context,
                    FrameOwner::ArrayDuration,
                    advance.commands,
                )?,
            );
            if !advance.casts.is_empty() {
                append_round_phase(
                    &mut result,
                    drain::run(
                        managers,
                        pool,
                        catalog,
                        determinism,
                        context,
                        advance.casts.into_iter().map(RuleOp::Skill),
                    )?,
                );
            }
        }
    }
    let side_expiring = managers
        .buff
        .duration_targets(take_stage, &owner_uids)
        .into_iter()
        .filter(|target| target.remaining == 1 && side_owners.contains(&target.owner_uid))
        .collect::<Vec<_>>();
    append_round_phase(
        &mut result,
        run_owned_duration_advances(
            managers,
            pool,
            catalog,
            determinism,
            context,
            take_stage,
            side_expiring,
        )?,
    );
    for command in managers.field.electric_round_end(managers.catalog()) {
        append_round_phase(
            &mut result,
            drain::run_owned_command_group(
                managers,
                pool,
                catalog,
                determinism,
                context,
                [(
                    FrameOwner::ElectricFieldDuration,
                    RuleOp::Command(BattleCommand::Field(command)),
                )],
            )?,
        );
    }
    append_round_phase(
        &mut result,
        drain::run_grouped_owner_event(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            BattleEvent::AfterSideFinalExpiry(settled_buffs.clone()),
            &owner_uids,
            drain::ReactionLane::Skills,
        )?,
    );
    // "When Obscurity reaches zero, you'll enter a bonus Witness Round during the following
    // round": checks for a buff granted as the final settlement's durations expire.
    let after = BattleEvent::Kind(EventKind::RoundEndAfterFinalSettlement);
    let mut after_phase = begin_round_phase(RoundPhase::RoundEndAfterFinalSettlement);
    let mut defender_initial = drain::run_grouped_owner_event_lanes(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        BattleEvent::BuffsSettled(settled_buffs),
        &defender_initial_owners,
        &[drain::ReactionLane::BuffActs, drain::ReactionLane::Skills],
    )?;
    if matches!(
        defender_initial.events.first(),
        Some(BattleEvent::BuffsSettled(_))
    ) {
        defender_initial.events.remove(0);
    }
    append_round_phase(&mut after_phase, defender_initial);
    let entity_advances = managers
        .buff
        .duration_targets(take_stage, &owner_uids)
        .into_iter()
        .filter(|target| target.remaining > 1 || !side_owners.contains(&target.owner_uid))
        .collect::<Vec<_>>();
    append_round_phase(
        &mut after_phase,
        run_owned_duration_advances(
            managers,
            pool,
            catalog,
            determinism,
            context,
            take_stage,
            entity_advances,
        )?,
    );
    let mut after_buff_acts = drain::run_group_event(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        after.clone(),
        drain::ReactionLane::BuffActs,
        None,
    )?;
    if after_buff_acts.events.first() == Some(&after) {
        after_buff_acts.events.remove(0);
    }
    append_round_phase(&mut after_phase, after_buff_acts);
    let mut after_skills = drain::run_group_event(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        after.clone(),
        drain::ReactionLane::Skills,
        Some(&owner_uids),
    )?;
    if after_skills.events.first() == Some(&after) {
        after_skills.events.remove(0);
    }
    append_round_phase(&mut after_phase, after_skills);
    append(&mut result, after_phase);
    Ok(result)
}

fn final_settlement_owner_order(pool: &TargetPool, managers: &BattleManagers) -> Vec<i64> {
    let mut owners = pool
        .entities()
        .filter(|entity| managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    for owner_uid in [
        crate::engine::fight::rules::ATTACKER_SIDE_UID,
        crate::engine::manager::emitter::UID,
        crate::engine::fight::rules::DEFENDER_SIDE_UID,
    ] {
        if !owners.contains(&owner_uid) {
            owners.push(owner_uid);
        }
    }
    owners
}
