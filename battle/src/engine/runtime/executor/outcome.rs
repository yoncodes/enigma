use super::*;

pub(crate) mod hp_changes;

pub(crate) enum RuleOutcome {
    PublishedEvent,
    SkillLifecycle(crate::engine::skill::action::SkillLifecycle),
    DeathSettlement(crate::engine::manager::hp::PendingDeath),
    SkillActionStarted {
        lifecycle: crate::engine::skill::action::SkillLifecycle,
        cost: ExPointChanges,
    },
    ActionCostPaid(ExPointChanges),
    PaidSkillStarted(crate::engine::skill::action::SkillLifecycle),
    ActionHandSettlement(Box<ActionHandSettlement>),
    Buff(Box<BuffChanges>),
    BuffBatch(Vec<BuffChanges>),
    BuffFeatureMarker(crate::engine::manager::buff::BuffMarkerResult),
    EffectMarker(crate::engine::skill::rule::output::EffectMarker),
    EffectMarkers(Vec<crate::engine::skill::rule::output::EffectMarker>),
    CopyPreview {
        target_uid: i64,
    },
    SceneChange {
        scene_id: i32,
    },
    BuffActTrigger(crate::engine::manager::buff::BuffActTriggerResult),
    BuffActInfoMarker(crate::engine::manager::buff::BuffActInfoMarkerResult),
    StateChanged,
    NuoDiKaHit(crate::engine::mechanic::nuo_di_ka::NuoDiKaHit),
    Hp(Box<HpExecution>),
    HpBatch(Vec<HpExecution>),
    Injury(crate::engine::manager::injury::InjuryChange),
    Revive(Box<crate::engine::manager::revive::ReviveChanges>),
    Shield(Box<ShieldChanges>),
    ExPoint(ExPointChanges),
    BloodPoolMoxie(BloodPoolMoxieSettlement),
    HitMoxieAward(HitMoxieSettlement),
    Eureka(EurekaChanges),
    AssistCooldown(i32),
    AssistBossChange(Box<crate::engine::mechanic::assist_boss_change::AssistBossChangeChanges>),
    AssistBossSkillChange(Box<crate::engine::manager::assist_cooldown::AssistBossSkillChange>),
    Gauge(GaugeChange),
    RawGaugeContribution,
    RawGaugeBatch(GaugeBatchChanges),
    BloodtitheSpend(Box<crate::engine::mechanic::bloodtithe::spend::SpendChanges>),
    NuoDiKa(crate::engine::mechanic::nuo_di_ka::NuoDiKaChange),
    Emitter(EmitterChange),
    ReserveCycleCommitted,
    ReservesCleared(crate::engine::fight::reserve::ReservesCleared),
    Entity(Box<EntityChanges>),
    MoveFront(MoveFrontChanges),
    MoveBack(MoveBackChanges),
    MonsterChange(Box<MonsterChangeChanges>),
    MonsterChangeCleanup(Box<crate::engine::mechanic::monster_change::MonsterChangeCleanupChanges>),
    Card(Box<CardChanges>),
    BuffPrecast(Box<BuffPrecastChanges>),
    HedoneStartingCharge(Box<HedoneStartingChargeChanges>),
    Conduit(ConduitChange),
    Contract(ContractChange),
    Qte(QteChange),
    Clue {
        clues: crate::engine::manager::clue::ClueChanges,
        ex_point: Option<ExPointChanges>,
    },
    Field(FieldChange),
    FightProgress(FightProgressChange),
    FightProgressValue(FightProgressValueChange),
    LegacyProgressDelta(crate::engine::manager::fight_progress::LegacyProgressDelta),
    FieldTransfer(Box<FieldTransferChanges>),
    MagicCircleLevel(Box<MagicCircleLevelChanges>),
    FocusAllEntityBuff(Box<FocusAllEntityBuffChanges>),
    Shell(Box<ShellChanges>),
    RaspberryCapacity(Box<CapacityResult>),
    RaspberryFeastGrant(Box<crate::engine::skill::buff_act::raspberry::FeastGrantChanges>),
    Summon(SummonChanges),
    Upgrade(UpgradeChange),
    ToughnessRecovered(crate::engine::manager::toughness::ToughnessRecovery),
    ThresholdSkills(Vec<crate::engine::skill::action::SkillInvocation>),
    ActiveSkillTargetsModified(i32),
}

fn transform_cleanup_changes(
    toughness: Option<crate::engine::manager::toughness::ToughnessReset>,
    cards: Option<&CardChanges>,
) -> Vec<(OutputOwner, BattleChange)> {
    toughness
        .into_iter()
        .map(|toughness| {
            (
                OutputOwner::NestedLifecycleMechanic,
                BattleChange::ToughnessReset(toughness),
            )
        })
        .chain(cards.map(|cards| {
            (
                OutputOwner::Skill,
                BattleChange::Card(Box::new(cards.clone())),
            )
        }))
        .collect()
}

impl RuleOutcome {
    pub(crate) fn followups(&self) -> Vec<(RuleOp, OutputOwner)> {
        match self {
            Self::Card(changes) => changes
                .stored_precasts
                .iter()
                .map(|(_, reward)| {
                    let command = crate::engine::manager::ex_point::ExPointCommand::Change(*reward);
                    (
                        RuleOp::Command(BattleCommand::ExPoint(command)),
                        OutputOwner::Skill,
                    )
                })
                .collect(),
            Self::MonsterChange(changes) => changes
                .pending_cleanup
                .into_iter()
                .map(|cleanup| {
                    (
                        RuleOp::Command(BattleCommand::MonsterChangeCleanup(cleanup)),
                        OutputOwner::Skill,
                    )
                })
                .collect(),
            Self::Shell(changes) => changes
                .skills
                .iter()
                .cloned()
                .map(|skill| (RuleOp::Skill(skill), OutputOwner::Skill))
                .collect(),
            Self::ThresholdSkills(skills) => skills
                .iter()
                .cloned()
                .map(|skill| (RuleOp::Skill(skill), OutputOwner::Skill))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn owned_changes(&self) -> Vec<(OutputOwner, BattleChange)> {
        match self {
            Self::Card(changes)
                if changes.kind
                    == crate::engine::manager::card::CardChangeKind::InitialSovereignBoost =>
            {
                vec![(
                    OutputOwner::InitialSovereignBoost,
                    BattleChange::Card(changes.clone()),
                )]
            }
            Self::BloodtitheSpend(changes) => vec![
                (OutputOwner::Parent, BattleChange::Gauge(changes.gauge)),
                (
                    OutputOwner::Skill,
                    BattleChange::Buff(Box::new(changes.buff.clone())),
                ),
            ],
            Self::MonsterChange(changes) => {
                transform_cleanup_changes(changes.toughness, changes.cards.as_ref())
            }
            Self::MonsterChangeCleanup(changes) => {
                transform_cleanup_changes(Some(changes.toughness), changes.cards.as_ref())
            }
            Self::Hp(execution) => parent_hp_markers(std::slice::from_ref(execution.as_ref())),
            Self::HpBatch(executions) => parent_hp_markers(executions),
            _ => Vec::new(),
        }
    }

    pub(crate) fn applied_damage(&self) -> i32 {
        let primary_damage = |execution: &HpExecution| {
            let damage_from = execution
                .changes
                .damage
                .as_ref()
                .map(|damage| damage.hurt.damage_from)
                .or_else(|| {
                    execution
                        .changes
                        .hp
                        .as_ref()
                        .and_then(|hp| hp.hurt)
                        .map(|hurt| hurt.damage_from)
                });
            if damage_from == Some(crate::engine::manager::hp::HurtDamageFromType::AbsorbHurt) {
                0
            } else {
                execution.changes.applied_damage()
            }
        };
        match self {
            Self::Hp(execution) => primary_damage(execution),
            Self::HpBatch(changes) => changes.iter().map(primary_damage).sum(),
            _ => 0,
        }
    }

    pub(crate) fn death_count(&self) -> i32 {
        let deaths = |changes: &HpChanges| {
            changes
                .with_shares()
                .filter(|change| change.caused_death())
                .count() as i32
        };
        match self {
            Self::Hp(execution) => execution.parts().map(|hit| deaths(&hit.changes)).sum(),
            Self::HpBatch(changes) => changes
                .iter()
                .map(|execution| deaths(&execution.changes))
                .sum(),
            _ => 0,
        }
    }

    pub(crate) fn guard_break_count(&self) -> i32 {
        let broke =
            |change: &HpChanges| i32::from(change.toughness.is_some_and(|change| change.broke));
        match self {
            Self::Hp(execution) => broke(&execution.changes),
            Self::HpBatch(changes) => changes
                .iter()
                .map(|execution| broke(&execution.changes))
                .sum(),
            _ => 0,
        }
    }

    pub(crate) fn take_deaths(&mut self) -> Vec<crate::engine::manager::hp::PendingDeath> {
        match self {
            Self::Hp(execution) => execution.take_deaths(),
            Self::HpBatch(changes) => changes
                .iter_mut()
                .flat_map(|execution| execution.changes.take_deaths_with_shares())
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn settles_death_immediately(&self) -> bool {
        let immediate = |changes: &HpChanges| match changes.origin.domain {
            crate::engine::skill::rule::RuleDomain::Behavior => {
                crate::engine::skill::behavior::registry::find_key(
                    changes.origin.key.opcode,
                    changes.origin.key.type_name,
                )
                .is_some_and(|definition| {
                    definition.death_settlement
                        == crate::engine::skill::behavior::registry::DeathSettlement::Immediate
                })
            }
            crate::engine::skill::rule::RuleDomain::BuffAct => {
                crate::engine::skill::buff_act::registry::find(
                    changes.origin.key.opcode,
                    changes.origin.key.type_name,
                )
                .is_some_and(|definition| {
                    definition.kind
                        == crate::engine::skill::buff_act::registry::BuffActKind::RepeatPoison
                })
            }
            _ => false,
        };
        match self {
            Self::Hp(execution) => immediate(&execution.changes),
            Self::HpBatch(changes) => changes
                .iter()
                .any(|execution| immediate(&execution.changes)),
            _ => false,
        }
    }

    pub(crate) fn injured_targets(&self) -> Vec<i64> {
        let injured =
            |change: &HpChanges| change.hp.filter(|hp| hp.is_loss()).map(|hp| hp.target_uid);
        match self {
            Self::Hp(execution) => execution
                .parts()
                .flat_map(|hit| hit.changes.with_shares().filter_map(injured))
                .collect(),
            Self::HpBatch(changes) => changes
                .iter()
                .flat_map(|execution| execution.changes.with_shares().filter_map(injured))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn changes(&self) -> Vec<BattleChange> {
        match self {
            Self::PublishedEvent => Vec::new(),
            Self::SkillLifecycle(change) => vec![BattleChange::SkillLifecycle(change.clone())],
            Self::PaidSkillStarted(change) => vec![BattleChange::SkillLifecycle(change.clone())],
            Self::ActionCostPaid(change) => vec![BattleChange::ExPoint(*change)],
            Self::DeathSettlement(_) => Vec::new(),
            Self::SkillActionStarted { lifecycle, cost } => vec![
                BattleChange::SkillLifecycle(lifecycle.clone()),
                BattleChange::ExPoint(*cost),
            ],
            Self::ActionHandSettlement(settlement) => settlement
                .rewards
                .iter()
                .copied()
                .map(BattleChange::ExPoint)
                .chain(std::iter::once(BattleChange::Card(Box::new(
                    settlement.composition.clone(),
                ))))
                .collect(),
            Self::Buff(change) => std::iter::once(BattleChange::Buff(change.clone()))
                .chain(
                    change
                        .act_info_markers
                        .iter()
                        .cloned()
                        .map(BattleChange::BuffActInfoMarker),
                )
                .collect(),
            Self::BuffBatch(changes) => changes
                .iter()
                .flat_map(|change| {
                    std::iter::once(BattleChange::Buff(Box::new(change.clone()))).chain(
                        change
                            .act_info_markers
                            .iter()
                            .cloned()
                            .map(BattleChange::BuffActInfoMarker),
                    )
                })
                .collect(),
            Self::BuffFeatureMarker(change) => vec![BattleChange::BuffFeatureMarker(*change)],
            Self::EffectMarker(change) => vec![BattleChange::EffectMarker(change.clone())],
            Self::EffectMarkers(changes) => changes
                .iter()
                .cloned()
                .map(BattleChange::EffectMarker)
                .collect(),
            Self::CopyPreview { target_uid } => vec![BattleChange::CopyPreview {
                target_uid: *target_uid,
            }],
            Self::SceneChange { scene_id } => vec![BattleChange::SceneChange {
                scene_id: *scene_id,
            }],
            Self::BuffActTrigger(change) => vec![BattleChange::BuffActTrigger(*change)],
            Self::BuffActInfoMarker(change) => {
                vec![BattleChange::BuffActInfoMarker(change.clone())]
            }
            Self::StateChanged | Self::ReserveCycleCommitted => Vec::new(),
            Self::NuoDiKaHit(hit) => vec![BattleChange::NuoDiKaHit(*hit)],
            Self::Hp(execution) => hp_changes::committed(execution).collect(),
            Self::HpBatch(changes) => changes.iter().flat_map(hp_changes::committed).collect(),
            Self::Injury(change) => vec![BattleChange::Injury(change.clone())],
            Self::Revive(changes) => {
                if changes.buff_frame.is_some() {
                    changes
                        .activation
                        .into_iter()
                        .map(BattleChange::BuffFeatureMarker)
                        .chain(
                            changes
                                .hp
                                .iter()
                                .map(|change| BattleChange::Hp(change.clone())),
                        )
                        .collect()
                } else {
                    changes
                        .hp
                        .iter()
                        .map(|change| BattleChange::Hp(change.clone()))
                        .chain(
                            changes
                                .buffs
                                .iter()
                                .cloned()
                                .map(|change| BattleChange::Buff(Box::new(change))),
                        )
                        .collect()
                }
            }
            Self::Shield(changes) => vec![BattleChange::Shield(changes.clone())],
            Self::ExPoint(change) => vec![BattleChange::ExPoint(*change)],
            Self::HitMoxieAward(settlement) => settlement
                .marker
                .into_iter()
                .map(BattleChange::BuffFeatureMarker)
                .chain(std::iter::once(BattleChange::ExPoint(settlement.change)))
                .collect(),
            Self::BloodPoolMoxie(settlement) => settlement
                .marker
                .into_iter()
                .map(BattleChange::BuffFeatureMarker)
                .chain(std::iter::once(BattleChange::ExPoint(settlement.change)))
                .collect(),
            Self::Eureka(change) => vec![BattleChange::Eureka(change.clone())],
            Self::AssistCooldown(remaining) => vec![BattleChange::AssistCooldown(*remaining)],
            Self::AssistBossChange(change) => {
                vec![BattleChange::AssistBossChange(change.clone())]
            }
            Self::AssistBossSkillChange(change) => {
                vec![BattleChange::AssistBossSkillChange(change.clone())]
            }
            Self::Gauge(change) => vec![BattleChange::Gauge(*change)],
            Self::RawGaugeContribution => Vec::new(),
            Self::RawGaugeBatch(changes) => vec![BattleChange::Gauge(changes.combined)],
            Self::BloodtitheSpend(_) => Vec::new(),
            Self::NuoDiKa(change) => vec![BattleChange::NuoDiKa(*change)],
            Self::Emitter(change) => vec![BattleChange::Emitter(*change)],
            Self::ReservesCleared(change) => vec![BattleChange::ReservesCleared(change.clone())],
            Self::Entity(change) => vec![BattleChange::Entity(change.clone())],
            Self::MoveFront(change) => vec![BattleChange::MoveFront(change.clone())],
            Self::MoveBack(change) => vec![BattleChange::MoveBack(change.clone())],
            Self::MonsterChange(changes) => {
                vec![BattleChange::Entity(Box::new(changes.entity.clone()))]
            }
            Self::MonsterChangeCleanup(_) => Vec::new(),
            Self::Card(change)
                if matches!(
                    change.kind,
                    crate::engine::manager::card::CardChangeKind::InitialSovereignBoost
                        | crate::engine::manager::card::CardChangeKind::HeroCardAppended
                ) =>
            {
                Vec::new()
            }
            Self::Card(change) => vec![BattleChange::Card(change.clone())],
            Self::BuffPrecast(changes) => vec![
                BattleChange::Buff(Box::new(changes.buff.clone())),
                BattleChange::Card(Box::new(changes.card.clone())),
            ],
            Self::HedoneStartingCharge(changes) => vec![
                BattleChange::Card(Box::new(changes.card.clone())),
                BattleChange::Buff(Box::new(changes.buff.clone())),
                BattleChange::BuffActInfoMarker(changes.marker.clone()),
            ],
            Self::Conduit(change) => vec![BattleChange::Conduit(change.clone())],
            Self::Contract(change) => vec![BattleChange::Contract(change.clone())],
            Self::Qte(change) => vec![BattleChange::Qte(change.clone())],
            Self::Clue { clues, ex_point } => {
                let mut changes = vec![BattleChange::Clue(clues.clone())];
                if let Some(ex_point) = ex_point {
                    changes.push(BattleChange::ExPoint(*ex_point));
                }
                changes
            }
            Self::Field(change) => vec![BattleChange::Field(*change)],
            Self::FightProgress(change) => vec![BattleChange::FightProgress(*change)],
            Self::FightProgressValue(change) => vec![BattleChange::FightProgressValue(*change)],
            Self::LegacyProgressDelta(change) => vec![BattleChange::LegacyProgressDelta(*change)],
            Self::FieldTransfer(changes) => changes
                .buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .chain(std::iter::once(BattleChange::Field(changes.field)))
                .collect(),
            Self::MagicCircleLevel(changes) => changes
                .removed_buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .chain(std::iter::once(BattleChange::Field(changes.removed_field)))
                .chain(
                    changes
                        .added_buffs
                        .iter()
                        .cloned()
                        .map(|change| BattleChange::Buff(Box::new(change))),
                )
                .chain(std::iter::once(BattleChange::Field(changes.added_field)))
                .collect(),
            Self::FocusAllEntityBuff(changes) => changes
                .buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .chain(std::iter::once(BattleChange::EffectMarker(
                    changes.marker.clone(),
                )))
                .collect(),
            Self::Shell(changes) => changes
                .buffs
                .iter()
                .cloned()
                .map(|change| BattleChange::Buff(Box::new(change)))
                .collect(),
            Self::RaspberryCapacity(result) => {
                let ex_point = match result.as_ref() {
                    CapacityResult::Applied(changes) => changes.ex_point,
                    CapacityResult::AtCap(_) => None,
                };
                ex_point
                    .map(BattleChange::ExPoint)
                    .into_iter()
                    .chain(std::iter::once(BattleChange::RaspberryCapacity(
                        result.clone(),
                    )))
                    .collect()
            }
            Self::RaspberryFeastGrant(changes) => {
                vec![BattleChange::RaspberryFeastGrant(changes.clone())]
            }
            Self::Summon(change) => vec![BattleChange::Summon(change.clone())],
            Self::Upgrade(change) => vec![BattleChange::Upgrade(change.clone())],
            Self::ToughnessRecovered(change) => vec![BattleChange::ToughnessRecovered(*change)],
            Self::ThresholdSkills(_) => Vec::new(),
            Self::ActiveSkillTargetsModified(_) => Vec::new(),
        }
    }
}

fn parent_hp_markers(executions: &[HpExecution]) -> Vec<(OutputOwner, BattleChange)> {
    executions
        .iter()
        .flat_map(HpExecution::parts)
        .flat_map(|part| &part.parent_after_hp_markers)
        .map(|marker| {
            (
                OutputOwner::Parent,
                BattleChange::BuffActInfoMarker(marker.clone()),
            )
        })
        .collect()
}
