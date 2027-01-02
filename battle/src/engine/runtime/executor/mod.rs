mod moxie_payment;

use crate::engine::{
    event::{bus::EventBus, payload::BattleEvent},
    manager::{
        BattleManagers, HpExecution,
        buff::{BuffChanges, BuffCommandError},
        card::{CardChanges, CardCommandError},
        conduit::{ConduitChange, ConduitError},
        contract::{ContractChange, ContractError},
        emitter::EmitterChange,
        entity::position::{MoveBackChanges, MoveBackError, MoveFrontChanges, MoveFrontError},
        entity::{EntityChanges, EntityCommandError},
        eureka::{EurekaChanges, EurekaCommandError},
        ex_point::{ExPointChanges, ExPointCommand, ExPointCommandError},
        field::{FieldChange, FieldCommandError},
        fight_progress::{FightProgressChange, FightProgressError, FightProgressValueChange},
        gauge::{GaugeBatchChanges, GaugeChange, GaugeCommandError},
        hp::HpChanges,
        qte::{QteChange, QteError},
        shield::{ShieldChanges, ShieldCommandError},
        summon::{SummonChanges, SummonCommandError},
        upgrade::{UpgradeChange, UpgradeCommandError},
    },
    mechanic::{
        buff_precast::{BuffPrecastChanges, BuffPrecastError},
        field_transfer::{FieldTransferChanges, FieldTransferError},
        focus_all_entity_buff::{FocusAllEntityBuffChanges, FocusAllEntityBuffError},
        hedone_device_power::HedoneDevicePowerError,
        hedone_starting_charge::{HedoneStartingChargeChanges, HedoneStartingChargeError},
        magic_circle_level::{MagicCircleLevelChanges, MagicCircleLevelError},
        monster_change::{MonsterChangeChanges, MonsterChangeError},
        shell::{ShellChanges, ShellError},
    },
    runtime::change::BattleChange,
    skill::{
        behavior::registry::OutputOwner,
        buff_act::{
            blood_pool::count_add_ex_point::{self, Settlement as BloodPoolMoxieSettlement},
            ex_point_add_by_hit::{self, Settlement as HitMoxieSettlement},
            raspberry::{CapacityError, CapacityResult},
        },
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(crate) struct ActionHandSettlement {
    composition: CardChanges,
    rewards: Vec<ExPointChanges>,
}

#[cfg(test)]
pub(crate) fn execute_test_rule_op(
    managers: &mut BattleManagers,
    events: &mut EventBus,
    output: RuleOp,
) -> Result<RuleOutcome, RuleExecutionError> {
    execute_rule_op(
        managers,
        events,
        &mut crate::engine::runtime::determinism::RoundDeterminism::default(),
        output,
    )
}

#[inline(never)]
fn move_to_holder_commands(
    managers: &BattleManagers,
    grant: crate::engine::manager::buff::BuffGrant,
) -> Vec<crate::engine::manager::buff::BuffCommand> {
    use crate::engine::manager::buff::{BuffCommand, BuffRemove, BuffRemoveSelector};

    let mut commands = managers
        .entity
        .ordered_uids()
        .filter(|owner_uid| *owner_uid != grant.target_uid)
        .flat_map(|owner_uid| {
            managers
                .buff
                .active_for(owner_uid)
                .filter(|buff| {
                    buff.buff_id == Some(grant.buff_id) && buff.from_uid == Some(grant.source_uid)
                })
                .filter_map(|buff| buff.uid)
                .map(move |buff_uid| (owner_uid, buff_uid))
                .collect::<Vec<_>>()
        })
        .map(|(target_uid, buff_uid)| {
            BuffCommand::RemoveAfterTrigger(BuffRemove {
                origin: grant.origin,
                target_uid,
                selector: BuffRemoveSelector::Uid(buff_uid),
            })
        })
        .collect::<Vec<_>>();
    commands.push(BuffCommand::Grant(grant));
    commands
}

pub(crate) fn execute_rule_op(
    managers: &mut BattleManagers,
    events: &mut EventBus,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    output: RuleOp,
) -> Result<RuleOutcome, RuleExecutionError> {
    match output {
        RuleOp::Publish(event) => {
            events.push(event);
            Ok(RuleOutcome::PublishedEvent)
        }
        RuleOp::DeathSettlement(death) => Ok(RuleOutcome::DeathSettlement(death)),
        RuleOp::CompleteCombatantSummons(_) => {
            unreachable!("combatant summon completion is owned by the runtime drain")
        }
        RuleOp::DeathEventGroupComplete(_) => {
            unreachable!("death event group completion is owned by the runtime drain")
        }
        RuleOp::SubscriberGroupComplete => {
            unreachable!("subscriber group completion is owned by the runtime drain")
        }
        RuleOp::TerminalSettlement => {
            unreachable!("terminal settlement is owned by the runtime drain")
        }
        RuleOp::Command(BattleCommand::ActionInjuryAccrual(_)) => {
            unreachable!("action injury receipts are owned by the runtime drain")
        }
        RuleOp::Command(BattleCommand::Buff(command)) => {
            let changes = managers.execute_buff_rolled(command, determinism)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Buff(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::ArrayEntry { target_uid }) => {
            let grants =
                crate::engine::mechanic::array_lifetime::entry::grants(managers, target_uid);
            if grants.is_empty() {
                return Ok(RuleOutcome::StateChanged);
            }
            execute_rule_op(
                managers,
                events,
                determinism,
                RuleOp::Command(BattleCommand::BuffBatch(grants)),
            )
        }
        RuleOp::Command(BattleCommand::BuffMoveToHolder(grant)) => execute_rule_op(
            managers,
            events,
            determinism,
            RuleOp::Command(BattleCommand::BuffBatch(move_to_holder_commands(
                managers, grant,
            ))),
        ),
        RuleOp::Command(BattleCommand::BuffBatch(commands)) => {
            managers.buff.begin_transaction();
            let batch_result = (|| {
                let mut batch = Vec::with_capacity(commands.len());
                for command in commands {
                    batch.push(managers.execute_buff_rolled(command, determinism)?);
                }
                Ok::<_, RuleExecutionError>(batch)
            })();
            managers.buff.end_transaction();
            let batch = batch_result?;
            for changes in &batch {
                for event in changes.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::BuffBatch(batch))
        }
        RuleOp::Command(BattleCommand::MoxieFieldCredit(command)) => {
            managers.buff.credit_moxie_field(command);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::MoxieFieldSample(command)) => Ok(managers
            .buff
            .sample_moxie_field(command)
            .map_or(RuleOutcome::StateChanged, RuleOutcome::BuffActInfoMarker)),
        RuleOp::Command(BattleCommand::RippleAccrual(command)) => {
            let changes = command.commit(managers)?;
            for change in &changes {
                for event in change.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::BuffBatch(changes))
        }
        RuleOp::Command(BattleCommand::Hp(command)) => {
            let mut hits = managers.execute_rule_hp_batch(vec![command])?;
            let mut hit = hits
                .pop()
                .expect("a single HP command commits one primary result");
            hit.redirected = hits.pop().map(Box::new);
            for event in hit.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Hp(Box::new(hit)))
        }
        RuleOp::Command(BattleCommand::MissingHpHeal(heal)) => {
            let Some(execution) = heal.settle(managers)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in execution.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Hp(Box::new(execution)))
        }
        RuleOp::Command(BattleCommand::ReboundDamage(damage)) => {
            let Some(execution) = damage.settle(managers)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in execution.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Hp(Box::new(execution)))
        }
        RuleOp::Command(BattleCommand::HpBatch(commands)) => {
            let batch = managers.execute_rule_hp_batch(commands)?;
            for execution in &batch {
                for event in execution.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::HpBatch(batch))
        }
        RuleOp::Command(BattleCommand::LinkedDamage(hits))
        | RuleOp::Command(BattleCommand::LinkedDamageWithDeactivation(
            crate::engine::skill::rule::output::LinkedDamageWithDeactivation { hits, .. },
        )) => {
            let batch = managers.execute_linked_damage(hits)?;
            for execution in &batch {
                for event in execution.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::HpBatch(batch))
        }
        RuleOp::Command(BattleCommand::ImmediateReservePromotion(command)) => {
            managers
                .battle_rule
                .enable_immediate_reserve_promotion(command);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::MaxRound(command)) => managers
            .battle_rule
            .add_max_round(command)
            .map(RuleOutcome::EffectMarker)
            .map_or(Ok(RuleOutcome::StateChanged), Ok),
        RuleOp::Command(BattleCommand::FireBattleTrigger(command)) => {
            let markers = managers.battle_trigger.fire(command);
            if markers.is_empty() {
                Ok(RuleOutcome::StateChanged)
            } else {
                Ok(RuleOutcome::EffectMarkers(markers))
            }
        }
        RuleOp::Command(BattleCommand::Indicator(command)) => managers
            .execute_indicator(command)
            .map(RuleOutcome::EffectMarker)
            .map_or(Ok(RuleOutcome::StateChanged), Ok),
        RuleOp::Command(BattleCommand::IndicatorClear(command)) => managers
            .execute_indicator_clear(command)
            .map(RuleOutcome::EffectMarker)
            .map_or(Ok(RuleOutcome::StateChanged), Ok),
        RuleOp::NuoDiKaHit(hit) => Ok(RuleOutcome::NuoDiKaHit(hit)),
        RuleOp::Command(BattleCommand::Injury(command)) => {
            Ok(RuleOutcome::Injury(managers.injury.execute(command)))
        }
        RuleOp::Command(BattleCommand::HedoneCounter(command)) => {
            managers.hedone_counter.execute(command)?;
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::HedoneCounterClear(command)) => {
            crate::engine::manager::hedone_counter::clear(managers, command)?;
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Command(BattleCommand::HedoneDamage(command)) => {
            let Some(execution) =
                crate::engine::manager::hedone_counter::damage(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in execution.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Hp(Box::new(execution)))
        }
        RuleOp::Command(BattleCommand::Revive(command)) => {
            let changes = crate::engine::manager::revive::execute(managers, command)?;
            if let Some(hp) = &changes.hp {
                for event in hp.events() {
                    events.push(event);
                }
            }
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::Revive(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Shield(command)) => {
            let changes = crate::engine::manager::shield::execute(managers, command)?;
            if let Some(buff) = &changes.buff {
                for event in buff.events() {
                    events.push(event);
                }
            }
            if let Some(hp) = &changes.hp {
                for event in hp.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::Shield(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::ExPoint(command)) => {
            let changes = managers.execute_ex_point_rolled(command, determinism)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::Command(BattleCommand::LowestExPoint(command)) => {
            let Some(changes) = managers.execute_lowest_ex_point(command)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::Command(BattleCommand::HitMoxieAward(award)) => {
            let settlement = ex_point_add_by_hit::execute(managers, award)?;
            for event in settlement.change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::HitMoxieAward(settlement))
        }
        RuleOp::Command(BattleCommand::BloodPoolCountAddExPoint(command)) => {
            let Some(settlement) = count_add_ex_point::execute(managers, command)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in settlement.change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::BloodPoolMoxie(settlement))
        }
        RuleOp::Command(BattleCommand::AssistBossChange(command)) => {
            let Some(changes) =
                crate::engine::mechanic::assist_boss_change::execute(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            events.push(changes.event());
            Ok(RuleOutcome::AssistBossChange(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::AssistCooldown(command)) => {
            Ok(match managers.assist_cooldown.execute(command) {
                Some(crate::engine::manager::assist_cooldown::AssistCooldownOutcome::Cooldown(
                    remaining,
                )) => RuleOutcome::AssistCooldown(remaining),
                Some(
                    crate::engine::manager::assist_cooldown::AssistCooldownOutcome::SkillChange(
                        change,
                    ),
                ) => RuleOutcome::AssistBossSkillChange(Box::new(change)),
                None => RuleOutcome::StateChanged,
            })
        }
        RuleOp::Command(BattleCommand::Eureka(command)) => {
            let changes = managers.execute_eureka(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Eureka(changes))
        }
        RuleOp::Command(BattleCommand::Gauge(command)) => {
            let change = managers.execute_gauge(command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Gauge(change))
        }
        RuleOp::Command(BattleCommand::StartRawGaugeBatch(id, commands)) => {
            let change = managers.start_raw_gauge_batch(id, commands)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::RawGaugeContribution)
        }
        RuleOp::Command(BattleCommand::ContinueRawGaugeBatch(id)) => {
            let change = managers.continue_raw_gauge_batch(id)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::RawGaugeContribution)
        }
        RuleOp::Command(BattleCommand::CommitRawGaugeBatch(id)) => Ok(RuleOutcome::RawGaugeBatch(
            managers.commit_raw_gauge_batch(id)?,
        )),
        RuleOp::Command(BattleCommand::BloodtitheSpend(command)) => {
            let Some(changes) =
                crate::engine::mechanic::bloodtithe::spend::execute(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in changes
                .gauge
                .events()
                .into_iter()
                .chain(changes.buff.events())
            {
                events.push(event);
            }
            Ok(RuleOutcome::BloodtitheSpend(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::ThresholdSkill(command)) => {
            let repeats = managers.advance_rule_progress(
                command.owner_uid,
                command.buff_uid,
                command.key,
                command.threshold,
                command.delta,
            );
            let mut invocation = command.invocation;
            invocation.refund_rule_progress =
                Some(crate::engine::skill::action::RuleProgressRefund {
                    owner_uid: command.owner_uid,
                    instance_uid: command.buff_uid,
                    key: command.key,
                    threshold: command.threshold,
                });
            Ok(RuleOutcome::ThresholdSkills(
                (0..repeats).map(|_| invocation.clone()).collect(),
            ))
        }
        RuleOp::Command(BattleCommand::NuoDiKa(command)) => Ok(RuleOutcome::NuoDiKa(
            managers
                .nuo_di_ka
                .execute(command)
                .map_err(RuleExecutionError::NuoDiKa)?,
        )),
        RuleOp::Command(BattleCommand::Emitter(command)) => {
            Ok(RuleOutcome::Emitter(managers.execute_emitter(command)))
        }
        RuleOp::Command(BattleCommand::ClearReserves(command)) => Ok(managers
            .entity
            .clear_reserves(command)?
            .map_or(RuleOutcome::StateChanged, RuleOutcome::ReservesCleared)),
        RuleOp::Command(BattleCommand::Entity(command)) => {
            let changes = managers.execute_entity(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Entity(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::MoveFront(command)) => {
            let Some(changes) = managers.execute_move_front(command)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for moved in std::iter::once(&changes.target).chain(&changes.displaced) {
                if moved.before != moved.after {
                    events.push(BattleEvent::PositionChanged(
                        crate::engine::event::payload::PositionChangeEvent {
                            entity_uid: moved.uid,
                            before: moved.before,
                            after: moved.after,
                        },
                    ));
                }
            }
            Ok(RuleOutcome::MoveFront(changes))
        }
        RuleOp::Command(BattleCommand::MoveBack(command)) => {
            let Some(changes) = managers.execute_move_back(command)? else {
                return Ok(RuleOutcome::StateChanged);
            };
            for moved in std::iter::once(&changes.target).chain(changes.displaced.iter()) {
                if moved.before != moved.after {
                    events.push(BattleEvent::PositionChanged(
                        crate::engine::event::payload::PositionChangeEvent {
                            entity_uid: moved.uid,
                            before: moved.before,
                            after: moved.after,
                        },
                    ));
                }
            }
            Ok(RuleOutcome::MoveBack(changes))
        }
        RuleOp::Command(BattleCommand::Clue(command)) => match command {
            crate::engine::manager::clue::ClueCommand::Add {
                origin,
                team_type,
                entity_uid,
                clue_id,
                current_position,
                max_position,
                count,
            } => {
                let clues = managers.clue.add_clues(
                    origin,
                    team_type,
                    entity_uid,
                    clue_id,
                    current_position,
                    max_position,
                    count,
                    determinism,
                );
                Ok(RuleOutcome::Clue {
                    clues,
                    ex_point: None,
                })
            }
            crate::engine::manager::clue::ClueCommand::ToPower {
                origin,
                source_uid,
                team_type,
                entity_uid,
                position,
                power_per_clue,
            } => {
                let (clues, removed_count) = managers
                    .clue
                    .remove_at_position(origin, team_type, position);
                let ex_point = if removed_count > 0
                    && crate::engine::manager::ex_point::ExPointKind::from_wire(
                        managers.ex_point.kind(entity_uid),
                    ) == crate::engine::manager::ex_point::ExPointKind::Clue
                {
                    let delta = (removed_count as i32).saturating_mul(power_per_clue);
                    let changes = managers.execute_ex_point(
                        ExPointCommand::Change(crate::engine::manager::ex_point::ExPointChange {
                            origin,
                            source_uid,
                            target_uid: entity_uid,
                            delta,
                            config_effect: 0,
                            effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange
                                as i32,
                        }),
                        false,
                    )?;
                    for event in changes.events() {
                        events.push(event);
                    }
                    Some(changes)
                } else {
                    None
                };
                Ok(RuleOutcome::Clue { clues, ex_point })
            }
        },
        RuleOp::Command(BattleCommand::MonsterChange(command)) => {
            let changes = crate::engine::mechanic::monster_change::execute(managers, command)?;
            events.push(changes.event());
            Ok(RuleOutcome::MonsterChange(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::MonsterChangeCleanup(command)) => {
            let changes =
                crate::engine::mechanic::monster_change::execute_cleanup(managers, command)?;
            Ok(RuleOutcome::MonsterChangeCleanup(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::EntitySkill(command)) => {
            managers.execute_entity_skill(command)?;
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::ActionHandSettlement { origin } => {
            let composition = managers.execute_card(
                crate::engine::manager::card::CardCommand::ComposeAdjacent { origin },
            )?;
            for event in composition.events() {
                events.push(event);
            }
            let reward_owners = composition
                .composed_owners
                .iter()
                .copied()
                .filter(|owner_uid| managers.ex_point.gains_composition_ex_point(*owner_uid))
                .fold(Vec::<(i64, i32)>::new(), |mut rewards, owner_uid| {
                    if let Some((_, delta)) = rewards.iter_mut().find(|(uid, _)| *uid == owner_uid)
                    {
                        *delta = delta.saturating_add(1);
                    } else {
                        rewards.push((owner_uid, 1));
                    }
                    rewards
                });
            let mut rewards = Vec::with_capacity(reward_owners.len());
            for (owner_uid, delta) in reward_owners {
                let changes = managers.execute_ex_point_rolled(
                    crate::engine::manager::ex_point::ExPointCommand::Change(
                        crate::engine::manager::ex_point::ExPointChange {
                            origin,
                            source_uid: owner_uid,
                            target_uid: owner_uid,
                            delta,
                            config_effect: 0,
                            effect_type: sonettobuf::effect_type_enum::EffectType::Expointchange
                                as i32,
                        },
                    ),
                    determinism,
                )?;
                for event in changes.events() {
                    events.push(event);
                }
                rewards.push(changes);
            }
            Ok(RuleOutcome::ActionHandSettlement(Box::new(
                ActionHandSettlement {
                    composition,
                    rewards,
                },
            )))
        }
        RuleOp::Command(BattleCommand::GrantClothPower { origin, amount }) => {
            managers
                .player
                .grant_power(amount)
                .ok_or(RuleExecutionError::MissingClothPower)?;
            Ok(RuleOutcome::EffectMarker(
                crate::engine::skill::rule::output::EffectMarker::new(
                    crate::engine::fight::rules::ATTACKER_SIDE_UID,
                    sonettobuf::effect_type_enum::EffectType::Masterpowerchange as i32,
                    amount,
                    origin.key.opcode,
                ),
            ))
        }
        RuleOp::Command(BattleCommand::IncreaseClothPowerCap { origin, amount }) => {
            managers
                .player
                .increase_power_cap(amount)
                .ok_or(RuleExecutionError::MissingClothPower)?;
            Ok(RuleOutcome::EffectMarker(
                crate::engine::skill::rule::output::EffectMarker::new(
                    crate::engine::fight::rules::ATTACKER_SIDE_UID,
                    sonettobuf::effect_type_enum::EffectType::Masterpowerchange as i32,
                    amount,
                    origin.key.opcode,
                ),
            ))
        }
        RuleOp::Command(BattleCommand::Card(mut command)) => {
            use crate::engine::manager::card::CardCommand;
            match &mut command {
                CardCommand::RankUpDeckRange(rank) => {
                    rank.draw_order = managers.card.plan_deck_order(rank, determinism)?;
                }
                CardCommand::DeleteDeckCards {
                    selection, indices, ..
                }
                | CardCommand::ExtractDeckCards {
                    selection, indices, ..
                } => {
                    // Earlier rewards from this same event may have consumed some of the stock.
                    *indices = managers.card.plan_deck_selection(*selection, determinism);
                    if indices.is_empty() {
                        return Ok(RuleOutcome::StateChanged);
                    }
                }
                _ => {}
            }
            let changes = managers.execute_card(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Card(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::BuffPrecast(command)) => {
            let Some(changes) = crate::engine::mechanic::buff_precast::execute(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for event in changes
                .buff
                .events()
                .into_iter()
                .chain(changes.card.events())
            {
                events.push(event);
            }
            Ok(RuleOutcome::BuffPrecast(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::HedoneDevicePower(command)) => {
            let change = crate::engine::mechanic::hedone_device_power::execute(managers, command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Conduit(change))
        }
        RuleOp::Command(BattleCommand::HedoneStartingCharge(command)) => {
            let changes =
                crate::engine::mechanic::hedone_starting_charge::execute(managers, command)?;
            for event in changes
                .card
                .events()
                .into_iter()
                .chain(changes.buff.events())
            {
                events.push(event);
            }
            Ok(RuleOutcome::HedoneStartingCharge(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Conduit(command)) => {
            let change = managers.conduit.execute(command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Conduit(change))
        }
        RuleOp::Command(BattleCommand::Contract(command)) => {
            Ok(RuleOutcome::Contract(managers.contract.execute(command)?))
        }
        RuleOp::Command(BattleCommand::Qte(command)) => Ok(managers
            .qte
            .execute(command)?
            .map_or(RuleOutcome::StateChanged, RuleOutcome::Qte)),
        RuleOp::Command(BattleCommand::Field(command)) => {
            let change = managers.execute_field(command)?;
            for event in change.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Field(change))
        }
        RuleOp::Command(BattleCommand::FightProgress(command)) => Ok(RuleOutcome::FightProgress(
            managers.fight_progress.initialize(command)?,
        )),
        RuleOp::Command(BattleCommand::LegacyProgressInit(command)) => Ok(
            RuleOutcome::FightProgress(managers.fight_progress.initialize_legacy(command)?),
        ),
        RuleOp::Command(BattleCommand::FightProgressValue(command)) => Ok(managers
            .fight_progress
            .change_value(command)?
            .map(RuleOutcome::FightProgressValue)
            .unwrap_or(RuleOutcome::StateChanged)),
        RuleOp::Command(BattleCommand::LegacyProgressBloodtithe(command)) => Ok(
            crate::engine::mechanic::bloodtithe::progress::settle(managers, command)?
                .map_or(RuleOutcome::StateChanged, RuleOutcome::LegacyProgressDelta),
        ),
        RuleOp::Command(BattleCommand::LegacyProgressAdd(command)) => Ok(managers
            .fight_progress
            .add_legacy(command)?
            .map_or(RuleOutcome::StateChanged, RuleOutcome::LegacyProgressDelta)),
        RuleOp::Command(BattleCommand::LegacyProgressClear(_)) => Ok(managers
            .fight_progress
            .clear_legacy()?
            .map_or(RuleOutcome::StateChanged, RuleOutcome::LegacyProgressDelta)),
        RuleOp::Command(BattleCommand::FieldTransfer(command)) => {
            let changes = crate::engine::mechanic::field_transfer::execute(managers, command)?;
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in changes.field.events() {
                events.push(event);
            }
            events.push(BattleEvent::FieldTransferred {
                team: changes.field.team,
                amount: changes.field.applied_delta,
                at_max_level: changes.field.before.is_some_and(|field| {
                    managers
                        .catalog()
                        .is_terminal_electric_field(field.definition.field_id)
                }),
            });
            Ok(RuleOutcome::FieldTransfer(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::MagicCircleLevel(command)) => {
            let changes = crate::engine::mechanic::magic_circle_level::execute(managers, command)?;
            for buff in &changes.removed_buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in changes.removed_field.events() {
                events.push(event);
            }
            for buff in &changes.added_buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in changes.added_field.events() {
                events.push(event);
            }
            Ok(RuleOutcome::MagicCircleLevel(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::FocusAllEntityBuff(command)) => {
            let Some(changes) =
                crate::engine::mechanic::focus_all_entity_buff::execute(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::FocusAllEntityBuff(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Shell(command)) => {
            let changes = crate::engine::mechanic::shell::execute(managers, command)?;
            for buff in &changes.buffs {
                for event in buff.events() {
                    events.push(event);
                }
            }
            for event in crate::engine::mechanic::shell::events(&changes) {
                events.push(event);
            }
            Ok(RuleOutcome::Shell(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::RaspberryCapacity(command)) => {
            let Some(result) =
                crate::engine::skill::buff_act::raspberry::settle_capacity(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            if let CapacityResult::Applied(changes) = &result {
                for event in changes.buff.events() {
                    events.push(event);
                }
                for event in changes.hp.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::RaspberryCapacity(Box::new(result)))
        }
        RuleOp::Command(BattleCommand::RaspberryAddCount(command)) => {
            let Some(changes) =
                crate::engine::skill::buff_act::raspberry::execute_add_count(managers, command)?
            else {
                return Ok(RuleOutcome::StateChanged);
            };
            if let CapacityResult::Applied(applied) = &changes {
                if let Some(change) = applied.ex_point {
                    for event in change.events() {
                        events.push(event);
                    }
                }
                for event in applied.buff.events() {
                    events.push(event);
                }
                for event in applied.hp.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::RaspberryCapacity(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::RaspberryFeastGrant(command)) => {
            let changes =
                crate::engine::skill::buff_act::raspberry::execute_feast_grant(managers, command)?;
            for event in changes.grant.events() {
                events.push(event);
            }
            if let Some(state_update) = &changes.state_update {
                for event in state_update.events() {
                    events.push(event);
                }
            }
            if let Some(hp) = &changes.hp {
                for event in hp.events() {
                    events.push(event);
                }
            }
            Ok(RuleOutcome::RaspberryFeastGrant(Box::new(changes)))
        }
        RuleOp::Command(BattleCommand::Summon(command)) => {
            let changes = managers.execute_summon(command)?;
            for event in changes.events() {
                events.push(event);
            }
            Ok(RuleOutcome::Summon(changes))
        }
        RuleOp::Command(BattleCommand::Upgrade(command)) => {
            let change = managers.execute_upgrade(command)?;
            Ok(RuleOutcome::Upgrade(change))
        }
        RuleOp::Command(BattleCommand::ToughnessRecover(command)) => Ok(managers
            .toughness
            .recover(command)
            .map(RuleOutcome::ToughnessRecovered)
            .unwrap_or(RuleOutcome::StateChanged)),
        RuleOp::Command(BattleCommand::ToughnessRecord(command)) => {
            managers.toughness.record_broken_damage(command);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::Skill(_) => Err(RuleExecutionError::UnexpectedSkill),
        RuleOp::DebitUltimate { action, cost } => {
            let changes =
                moxie_payment::pay(managers, events, action.source_uid, action.skill_id, cost)?;
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::PayDelegatedUltimate { action, cost, .. } => {
            let changes = moxie_payment::pay(
                managers,
                events,
                action.source_uid,
                action.skill_id,
                ExPointCommand::Change(cost),
            )?;
            Ok(RuleOutcome::ExPoint(changes))
        }
        RuleOp::PaySkillAction { action, cost } => {
            let changes =
                moxie_payment::pay(managers, events, action.source_uid, action.skill_id, cost)?;
            managers
                .hp
                .capture_action_start(action.source_uid, action.skill_id);
            Ok(RuleOutcome::ActionCostPaid(changes))
        }
        RuleOp::PaidSkillStarted(lifecycle) => {
            let crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action) = &lifecycle
            else {
                return Err(RuleExecutionError::UnexpectedSkill);
            };
            events.push(crate::engine::event::payload::BattleEvent::SkillAction(
                action.clone(),
            ));
            Ok(RuleOutcome::PaidSkillStarted(lifecycle))
        }
        RuleOp::BeginSkillAction { lifecycle, cost } => {
            let crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action) = &lifecycle
            else {
                return Err(RuleExecutionError::UnexpectedSkill);
            };
            let changes =
                moxie_payment::pay(managers, events, action.source_uid, action.skill_id, cost)?;
            managers
                .hp
                .capture_action_start(action.source_uid, action.skill_id);
            events.push(crate::engine::event::payload::BattleEvent::SkillAction(
                action.clone(),
            ));
            Ok(RuleOutcome::SkillActionStarted {
                lifecycle,
                cost: changes,
            })
        }
        RuleOp::SkillLifecycle(mut lifecycle) => {
            match &mut lifecycle {
                crate::engine::skill::action::SkillLifecycle::PhaseCompleted(action) => {
                    if action.phase == crate::engine::skill::action::SkillPhase::Immediate {
                        managers
                            .hp
                            .capture_action_start(action.source_uid, action.skill_id);
                    }
                    events.push(crate::engine::event::payload::BattleEvent::SkillAction(
                        action.clone(),
                    ));
                }
                crate::engine::skill::action::SkillLifecycle::ActionCompleted(action) => {
                    if managers
                        .card
                        .is_assist_action(action.source_uid, action.card_index)
                    {
                        managers
                            .card
                            .record_assist_use(action.source_uid, action.skill_id);
                    }
                    if action.judged_rank.unwrap_or(action.rank) == 0 {
                        action.ultimate_rank =
                            crate::engine::skill::buff_act::ultimate_rank::for_skill(
                                managers,
                                action.source_uid,
                                action.skill_id,
                            );
                    }
                    managers.card.record_cast_rank(action);
                    events.push(crate::engine::event::payload::BattleEvent::AllyAction(
                        action.clone(),
                    ));
                }
                crate::engine::skill::action::SkillLifecycle::EmitterAttackStarted(_)
                | crate::engine::skill::action::SkillLifecycle::EmitterSkillEnded { .. } => {}
            }
            Ok(RuleOutcome::SkillLifecycle(lifecycle))
        }
        RuleOp::BuffFeatureMarker(marker) => Ok(RuleOutcome::BuffFeatureMarker(marker)),
        RuleOp::EffectMarker(marker) => Ok(RuleOutcome::EffectMarker(marker)),
        RuleOp::CopyPreview { target_uid } => Ok(RuleOutcome::CopyPreview { target_uid }),
        RuleOp::SceneChange { scene_id } => Ok(RuleOutcome::SceneChange { scene_id }),
        RuleOp::BuffActTrigger(trigger) => Ok(RuleOutcome::BuffActTrigger(trigger)),
        RuleOp::BuffActInfoMarker(marker) => Ok(RuleOutcome::BuffActInfoMarker(marker)),
        RuleOp::MarkBuffActFired {
            owner_uid,
            buff_uid,
            key,
        } => {
            managers.mark_buff_act_fired(owner_uid, buff_uid, key);
            Ok(RuleOutcome::StateChanged)
        }
        RuleOp::ModifyActiveSkillTargets { additional_count } => {
            Ok(RuleOutcome::ActiveSkillTargetsModified(additional_count))
        }
        RuleOp::ImmediateReservePromotion => {
            unreachable!("reserve promotion is owned by the action drain")
        }
        RuleOp::ExpandActiveSkillTargets { .. } => {
            unreachable!("conditional target expansion is owned by the skill drain")
        }
        RuleOp::FreezeActiveSkillRates => unreachable!("rate freezing is owned by the skill drain"),
        RuleOp::ApplyOpeningMight { .. }
        | RuleOp::ApplyActionStartAttackAttribute { .. }
        | RuleOp::ConvertAndUse { .. }
        | RuleOp::ScheduledDot(_)
        | RuleOp::RepeatPoison(_)
        | RuleOp::HeatScaleUseSkill(_) => Err(RuleExecutionError::UnexpectedSkill),
    }
}

#[cfg(test)]
mod tests;

mod error;
pub(crate) mod outcome;

pub(crate) use error::RuleExecutionError;
pub(crate) use outcome::RuleOutcome;
