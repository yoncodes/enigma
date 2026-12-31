use sonettobuf::{FightStep, RedealCardInfoPush, UseClothSkillReply, UseClothSkillRequest};

use crate::engine::{
    fight::rules::ATTACKER_SIDE_UID,
    fight::versions::{FightVersion, WireProfile},
    manager::card::CardChangeKind,
    round::state::continuation_round_shell,
};

use super::{BattleRuntime, change, drain, executor, project_result, record};

mod crystal;
mod device_discard;
mod upgrade;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum ClothSkillType {
    ClothSkill = 0,
    HeroUpgrade = 1,
    Rouge = 2,
    Contract = 3,
    EzioBigSkill = 4,
    AssassinBigSkill = 5,
    SelectCrystal = 6,
    Rouge2 = 7,
    BattleSelection = 8,
    ExtraRound = 9,
    TwinsSelect = 10,
    UseQteSkill = 11,
    EnterQteRound = 12,
}

impl TryFrom<i32> for ClothSkillType {
    type Error = ();

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::ClothSkill),
            1 => Ok(Self::HeroUpgrade),
            2 => Ok(Self::Rouge),
            3 => Ok(Self::Contract),
            4 => Ok(Self::EzioBigSkill),
            5 => Ok(Self::AssassinBigSkill),
            6 => Ok(Self::SelectCrystal),
            7 => Ok(Self::Rouge2),
            8 => Ok(Self::BattleSelection),
            9 => Ok(Self::ExtraRound),
            10 => Ok(Self::TwinsSelect),
            11 => Ok(Self::UseQteSkill),
            12 => Ok(Self::EnterQteRound),
            _ => Err(()),
        }
    }
}

impl BattleRuntime {
    pub fn use_cloth_skill(&mut self, request: UseClothSkillRequest) -> Option<UseClothSkillReply> {
        let mut next = self.clone();
        let reply = next.use_cloth_skill_inner(request)?;
        *self = next;
        Some(reply)
    }

    fn use_cloth_skill_inner(
        &mut self,
        request: UseClothSkillRequest,
    ) -> Option<UseClothSkillReply> {
        self.pending_redeal = None;
        let skill_type = ClothSkillType::try_from(request.r#type?).ok()?;
        let fight_version = self.wire.version;
        let wire = self.wire;
        let steps = match skill_type {
            ClothSkillType::ClothSkill => {
                let source_uid = request.from_id.unwrap_or_default();
                let skill_id = request.skill_id?;
                let use_count = self.managers.cloth_skill.ready_uses(skill_id)?;
                let cloth_id = self.fight.attacker.as_ref()?.cloth_id;
                let (cost, next_cost, cooldown) = self
                    .catalog_data
                    .expect("battle runtime was not constructed with a catalog")
                    .cloth_skill_terms(cloth_id, skill_id, use_count)?;
                if self.managers.player.power() < cost {
                    return None;
                }
                let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
                    self.catalog_data
                        .expect("battle runtime was not constructed with a catalog"),
                    &self.fight,
                )
                .runtime_view(&self.managers);
                let target_uid = request.to_id.unwrap_or_default();
                let catalog_data = self
                    .catalog_data
                    .expect("battle runtime was not constructed with a catalog");
                let is_device_discard =
                    catalog_data.is_device_discard_cloth_skill(cloth_id, skill_id);
                let mut result = if is_device_discard {
                    self.managers.begin_cloth_sequence();
                    device_discard::run(self, &pool, source_uid, target_uid, skill_id)?
                } else {
                    use crate::engine::skill::behavior::{classify::BehaviorKind, tuning_precast};
                    if let Some(effect) = self.catalog.get(skill_id) {
                        for slot in &effect.slots {
                            match slot.behavior.spec.kind {
                                BehaviorKind::MasterAddPower if source_uid != ATTACKER_SIDE_UID => {
                                    return None;
                                }
                                BehaviorKind::AddSkillCard => {
                                    tuning_precast::eligible_ally(&pool, source_uid, target_uid)?;
                                }
                                _ => {}
                            }
                        }
                    }
                    self.managers.begin_cloth_sequence();
                    let mut invocation = crate::engine::skill::action::SkillInvocation::from(
                        crate::engine::skill::action::SkillRequest {
                            source_uid,
                            skill_id,
                        },
                    );
                    invocation.mode = crate::engine::skill::action::SkillExecutionMode::Cloth;
                    invocation.frame_target = (target_uid != 0).then_some(target_uid);
                    drain::run_skill(
                        &mut self.managers,
                        &pool,
                        &self.catalog,
                        &mut self.determinism,
                        crate::engine::skill::target::TargetContext {
                            battle_id: self.fight.battle_id.unwrap_or_default(),
                            current_round: self.round_state.cur_round,
                            runtime_target_uid: target_uid,
                            ..Default::default()
                        },
                        invocation,
                        crate::engine::skill::action::SkillModifiers::default(),
                    )
                    .inspect_err(|error| tracing::warn!(?error, "cloth skill execution failed"))
                    .ok()?
                };
                self.managers.player.pay(cost)?;
                self.managers
                    .cloth_skill
                    .record_use(skill_id, next_cost, cooldown);
                self.objectives.record_tuning_use();
                if let Some(attacker) = self.fight.attacker.as_mut() {
                    attacker.power = Some(self.managers.player.power());
                    self.managers.cloth_skill.project(&mut attacker.skill_infos);
                }
                let redeal = result.outcomes.iter().find_map(|outcome| {
                    let executor::RuleOutcome::Card(changes) = outcome else {
                        return None;
                    };
                    (changes.kind == CardChangeKind::RedealtKeepRanks).then_some(changes)
                });
                self.cloth_redealt |= redeal.is_some();
                match fight_version {
                    FightVersion::V6 => {
                        self.pending_redeal = redeal.map(|changes| RedealCardInfoPush {
                            card_group: changes.after.clone(),
                            deal_card_group: Vec::new(),
                        });
                    }
                    FightVersion::V7 => {
                        if redeal.is_some()
                            || result.outcomes.iter().any(|outcome| {
                                matches!(outcome, executor::RuleOutcome::Card(changes)
                                    if matches!(changes.kind, CardChangeKind::UniversalAdded | CardChangeKind::TuningRemoved | CardChangeKind::TuningPrecastAdded | CardChangeKind::PrecastTemporaryAdded | CardChangeKind::DeviceCardDiscarded | CardChangeKind::DeviceDiscardCardAdded))
                            })
                        {
                            let snapshot = self.managers.card.visible_state_snapshot(1);
                            result.frames.push(record::SemanticFrame {
                                owner: record::FrameOwner::Command,
                                trigger: record::FrameTrigger::Active,
                                items: vec![record::FrameItem::Change(Box::new(
                                    change::BattleChange::CardStateSnapshot(snapshot),
                                ))],
                            });
                        }
                    }
                }
                project_result(result, wire)
                    .inspect_err(|error| tracing::warn!(%error, "cloth skill projection failed"))
                    .ok()?
            }
            ClothSkillType::HeroUpgrade => upgrade::apply(self, &request)?,
            ClothSkillType::Contract => {
                if request.skill_id.unwrap_or_default() != 0 {
                    return None;
                }
                let owner_uid = request.from_id?;
                let bound_uid = request.to_id?;
                let origin = self
                    .managers
                    .contract
                    .selection_origin(owner_uid, bound_uid)?;
                let owner = self.managers.entity_snapshot(owner_uid)?;
                let bound = self.managers.entity_snapshot(bound_uid)?;
                let (owner_buff_id, bound_buff_id) =
                    self.managers.catalog().contract_binding_buffs(
                        owner.ex_skill_level.unwrap_or_default(),
                        bound.career?,
                    )?;
                let owner_buff = self
                    .managers
                    .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
                        crate::engine::manager::buff::BuffGrant {
                            origin,
                            source_uid: owner_uid,
                            target_uid: owner_uid,
                            buff_id: owner_buff_id,
                            amount: None,
                            occurrences: 1,
                            child_uid_reservations: 0,
                        },
                    ))
                    .ok()?;
                let owner_selected = self
                    .managers
                    .contract
                    .execute(
                        crate::engine::manager::contract::ContractCommand::SelectOwner {
                            owner_uid,
                            bound_uid,
                        },
                    )
                    .ok()?;
                let bound_moxie = self.managers.ex_point.get(bound_uid);
                let transferred_moxie = (bound_moxie > 0)
                    .then(|| {
                        self.managers
                            .execute_ex_point(
                                crate::engine::manager::ex_point::ExPointCommand::Transfer(
                                    crate::engine::manager::ex_point::ExPointTransfer {
                                        origin,
                                        source_uid: owner_uid,
                                        from_uid: bound_uid,
                                        to_uid: owner_uid,
                                        amount: bound_moxie,
                                        config_effect: 0,
                                        effect_type:
                                            sonettobuf::effect_type_enum::EffectType::Expointchange
                                                as i32,
                                    },
                                ),
                                false,
                            )
                            .ok()
                    })
                    .flatten();
                let bound_buff = self
                    .managers
                    .execute_buff(crate::engine::manager::buff::BuffCommand::Grant(
                        crate::engine::manager::buff::BuffGrant {
                            origin,
                            source_uid: owner_uid,
                            target_uid: bound_uid,
                            buff_id: bound_buff_id,
                            amount: None,
                            occurrences: 1,
                            child_uid_reservations: 0,
                        },
                    ))
                    .ok()?;
                let bound_selected = self
                    .managers
                    .contract
                    .execute(
                        crate::engine::manager::contract::ContractCommand::SelectBound {
                            owner_uid,
                            bound_uid,
                        },
                    )
                    .ok()?;
                let mut items = vec![
                    record::FrameItem::Change(Box::new(change::BattleChange::Buff(Box::new(
                        owner_buff,
                    )))),
                    record::FrameItem::Change(Box::new(change::BattleChange::Contract(
                        owner_selected,
                    ))),
                ];
                if let Some(transferred) = transferred_moxie {
                    items.push(record::FrameItem::Change(Box::new(
                        change::BattleChange::ExPoint(transferred),
                    )));
                }
                items.push(record::FrameItem::Change(Box::new(
                    change::BattleChange::Buff(Box::new(bound_buff)),
                )));
                items.push(record::FrameItem::Change(Box::new(
                    change::BattleChange::Contract(bound_selected),
                )));
                let mut frames = vec![record::SemanticFrame {
                    owner: record::FrameOwner::EventEffect {
                        source_uid: owner_uid,
                        target_uid: 0,
                    },
                    trigger: record::FrameTrigger::Active,
                    items,
                }];
                if fight_version == FightVersion::V7 {
                    let snapshot = self.managers.card.visible_state_snapshot(1);
                    frames.push(record::SemanticFrame {
                        owner: record::FrameOwner::Command,
                        trigger: record::FrameTrigger::Active,
                        items: vec![record::FrameItem::Change(Box::new(
                            change::BattleChange::CardStateSnapshot(snapshot),
                        ))],
                    });
                }
                crate::engine::packet::timeline::project(&frames, wire)
                    .inspect_err(|error| {
                        tracing::warn!(?error, "contract selection projection failed")
                    })
                    .ok()?
            }
            ClothSkillType::SelectCrystal => self.select_crystal(&request)?,
            ClothSkillType::BattleSelection => {
                let selection_id = request.skill_id.filter(|id| *id > 0)?;
                let owner_uid = request.from_id?;
                let feature = self
                    .managers
                    .buff
                    .active_features(&self.managers.hp)
                    .into_iter()
                    .find(|feature| {
                        feature.owner_uid == owner_uid
                            && crate::engine::skill::buff_act::is_kind(
                                feature,
                                crate::engine::skill::buff_act::registry::BuffActKind::BattleSelection,
                            )
                            && feature
                                .values
                                .get(1..)
                                .is_some_and(|options| options.contains(&selection_id))
                    })?;
                let act_id = feature.act_id()?;
                let mut buff = self.managers.buff.snapshot(owner_uid, feature.buff_uid)?;
                if buff
                    .act_info
                    .iter()
                    .any(|info| info.act_id == Some(act_id) && info.param.last() == Some(&1))
                {
                    return None;
                }
                let skill_id = self
                    .managers
                    .catalog()
                    .battle_selection_skill_id(selection_id)?;
                let origin = crate::engine::skill::buff_act::feature_command_origin(&feature)?;
                let card = self
                    .managers
                    .execute_card(
                        crate::engine::manager::card::CardCommand::AddBattleSelectionCard(
                            crate::engine::manager::card::CardAddPrecast {
                                origin,
                                card: crate::engine::manager::card::battle_selection_card(skill_id),
                            },
                        ),
                    )
                    .ok()?;
                let params = vec![selection_id, 1];
                if let Some(info) = buff
                    .act_info
                    .iter_mut()
                    .find(|info| info.act_id == Some(act_id))
                {
                    info.param = params.clone();
                    info.str_param = Some(String::new());
                } else {
                    buff.act_info.push(sonettobuf::BuffActInfo {
                        act_id: Some(act_id),
                        param: params.clone(),
                        str_param: Some(String::new()),
                    });
                }
                let state = self
                    .managers
                    .execute_buff(crate::engine::manager::buff::BuffCommand::SetInternalState(
                        crate::engine::manager::buff::BuffSetState {
                            origin,
                            target_uid: owner_uid,
                            buff_uid: feature.buff_uid,
                            ex_info: None,
                            params: None,
                            act_info: Some(buff.act_info),
                        },
                    ))
                    .ok()?;
                let deck_team_type = if feature.team_type != 0 {
                    feature.team_type
                } else {
                    1
                };
                let frames = [
                    record::SemanticFrame {
                        owner: record::FrameOwner::EventEffect {
                            source_uid: owner_uid,
                            target_uid: 0,
                        },
                        trigger: record::FrameTrigger::Active,
                        items: vec![
                            record::FrameItem::Change(Box::new(change::BattleChange::Card(
                                Box::new(card),
                            ))),
                            record::FrameItem::Change(Box::new(change::BattleChange::Buff(
                                Box::new(state),
                            ))),
                            record::FrameItem::Change(Box::new(
                                change::BattleChange::BuffActInfoMarker(
                                    crate::engine::manager::buff::BuffActInfoMarkerResult {
                                        target_uid: owner_uid,
                                        buff_uid: feature.buff_uid,
                                        act_id,
                                        params,
                                        str_param: Some(String::new()),
                                        team_type: 0,
                                    },
                                ),
                            )),
                        ],
                    },
                    record::SemanticFrame {
                        owner: record::FrameOwner::Command,
                        trigger: record::FrameTrigger::Active,
                        items: vec![
                            record::FrameItem::Cue(record::RoundCue::RedealHandSync {
                                cards: self.managers.card.hand().to_vec(),
                            }),
                            record::FrameItem::Cue(record::RoundCue::DeckCount {
                                count: self.managers.card.deck_num(),
                                team_type: deck_team_type,
                            }),
                        ],
                    },
                ];
                crate::engine::packet::timeline::project(&frames, wire)
                    .inspect_err(|error| {
                        tracing::warn!(?error, "battle selection projection failed")
                    })
                    .ok()?
            }
            ClothSkillType::TwinsSelect => {
                if request.skill_id.unwrap_or_default() != 0 {
                    return None;
                }
                let owner_uid = request.from_id?;
                let packed = i32::try_from(request.to_id?).ok()?;
                let feature = self
                    .managers
                    .buff
                    .active_features(&self.managers.hp)
                    .into_iter()
                    .find(|feature| {
                        feature.owner_uid == owner_uid
                            && crate::engine::skill::buff_act::is_kind(
                                feature,
                                crate::engine::skill::buff_act::registry::BuffActKind::ConduitCardSelection,
                            )
                    })?;
                let act_id = feature.act_id()?;
                let mut buff = self.managers.buff.snapshot(owner_uid, feature.buff_uid)?;
                if buff.act_info.iter().any(|info| {
                    info.act_id == Some(act_id)
                        && info.param.first().is_some_and(|selected| *selected != 0)
                }) {
                    return None;
                }
                let (skill_ids, params) = crate::engine::skill::buff_act::conduit_select::select(
                    feature.values.get(1..)?,
                    packed,
                )?;
                let origin = crate::engine::skill::buff_act::feature_command_origin(&feature)?;
                let hero_id = self.managers.entity.model_id(owner_uid)?;
                let mut changes = Vec::with_capacity(skill_ids.len() + 2);
                for skill_id in skill_ids {
                    let card = self
                        .managers
                        .execute_card(
                            crate::engine::manager::card::CardCommand::AddSelectedPrecast(
                                crate::engine::manager::card::CardAddPrecast {
                                    origin,
                                    card: crate::engine::manager::card::selected_precast_card(
                                        owner_uid, hero_id, skill_id,
                                    ),
                                },
                            ),
                        )
                        .ok()?;
                    changes.push(change::BattleChange::Card(Box::new(card)));
                }
                if let Some(info) = buff
                    .act_info
                    .iter_mut()
                    .find(|info| info.act_id == Some(act_id))
                {
                    info.param = params.clone();
                } else {
                    buff.act_info.push(sonettobuf::BuffActInfo {
                        act_id: Some(act_id),
                        param: params.clone(),
                        str_param: Some(String::new()),
                    });
                }
                let state = self
                    .managers
                    .execute_buff(crate::engine::manager::buff::BuffCommand::SetInternalState(
                        crate::engine::manager::buff::BuffSetState {
                            origin,
                            target_uid: owner_uid,
                            buff_uid: feature.buff_uid,
                            ex_info: None,
                            params: None,
                            act_info: Some(buff.act_info),
                        },
                    ))
                    .ok()?;
                changes.push(change::BattleChange::Buff(Box::new(state)));
                changes.push(change::BattleChange::BuffActInfoMarker(
                    crate::engine::manager::buff::BuffActInfoMarkerResult {
                        target_uid: owner_uid,
                        buff_uid: feature.buff_uid,
                        act_id,
                        params,
                        str_param: Some(String::new()),
                        team_type: feature.team_type,
                    },
                ));
                let completed = self
                    .managers
                    .execute_buff(
                        crate::engine::manager::buff::BuffCommand::CompleteSelection(
                            crate::engine::manager::buff::BuffRemove {
                                origin,
                                target_uid: owner_uid,
                                selector: crate::engine::manager::buff::BuffRemoveSelector::Uid(
                                    feature.buff_uid,
                                ),
                            },
                        ),
                    )
                    .ok()?;
                changes.push(change::BattleChange::Buff(Box::new(completed)));
                let frames = [
                    record::SemanticFrame {
                        owner: record::FrameOwner::EventEffect {
                            source_uid: owner_uid,
                            target_uid: 0,
                        },
                        trigger: record::FrameTrigger::Active,
                        items: changes
                            .into_iter()
                            .map(|change| record::FrameItem::Change(Box::new(change)))
                            .collect(),
                    },
                    record::SemanticFrame {
                        owner: record::FrameOwner::Command,
                        trigger: record::FrameTrigger::Active,
                        items: vec![
                            record::FrameItem::Cue(record::RoundCue::RedealHandSync {
                                cards: self.managers.card.hand().to_vec(),
                            }),
                            record::FrameItem::Cue(record::RoundCue::DeckCount {
                                count: self.managers.card.deck_num(),
                                team_type: feature.team_type,
                            }),
                        ],
                    },
                ];
                crate::engine::packet::timeline::project(&frames, wire)
                    .inspect_err(|error| {
                        tracing::warn!(?error, "conduit selection projection failed")
                    })
                    .ok()?
            }
            ClothSkillType::ExtraRound => {
                if request.skill_id.unwrap_or_default() != 0
                    || request.to_id.unwrap_or_default() != 0
                {
                    return None;
                }
                let owner_uid = request.from_id?;
                let granted =
                    crate::engine::mechanic::extra_round::grant(&mut self.managers, owner_uid)?;
                self.round_state.grant_extra_round(granted.grant);
                self.round_state.record_extra_round_flag_increment();
                let team_type = granted.team_type;
                let frames = [
                    record::SemanticFrame {
                        owner: record::FrameOwner::EventEffect {
                            source_uid: owner_uid,
                            target_uid: 0,
                        },
                        trigger: record::FrameTrigger::Active,
                        items: vec![
                            record::FrameItem::Change(Box::new(change::BattleChange::Buff(
                                Box::new(granted.buff),
                            ))),
                            record::FrameItem::Change(Box::new(
                                change::BattleChange::BuffActInfoMarker(granted.marker),
                            )),
                            record::FrameItem::Cue(record::RoundCue::ExtraRoundGranted),
                        ],
                    },
                    record::SemanticFrame {
                        owner: record::FrameOwner::Command,
                        trigger: record::FrameTrigger::Active,
                        items: vec![
                            record::FrameItem::Cue(record::RoundCue::RedealHandSync {
                                cards: granted.cards,
                            }),
                            record::FrameItem::Cue(record::RoundCue::DeckCount {
                                count: granted.deck_count,
                                team_type,
                            }),
                        ],
                    },
                ];
                crate::engine::packet::timeline::project(&frames, wire)
                    .inspect_err(|error| tracing::warn!(?error, "extra round projection failed"))
                    .ok()?
            }
            ClothSkillType::EzioBigSkill => {
                let owner_uid = request.from_id?;
                let target_uid = request.to_id?;
                let definition = self
                    .managers
                    .ex_point
                    .synchronization_definition(owner_uid)?;
                let skill_id = match request.skill_id? {
                    1 => definition.skills[0],
                    2 => definition.skills[1],
                    _ => return None,
                };
                let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
                    self.catalog_data
                        .expect("battle runtime was not constructed with a catalog"),
                    &self.fight,
                )
                .runtime_view(&self.managers);
                if !self.managers.buff.has_buff_act_kind(
                    owner_uid,
                    crate::engine::skill::buff_act::registry::BuffActKind::EzioBigSkill,
                ) || !pool
                    .enemies(owner_uid, false)
                    .iter()
                    .any(|target| target.uid == target_uid)
                {
                    return None;
                }
                let progress = self.managers.ex_point.synchronization_progress(owner_uid)?;
                if progress.completed_actions == 0
                    && self.managers.ex_point.get(owner_uid) < definition.threshold
                {
                    return None;
                }
                self.managers.begin_cloth_sequence();
                let mut invocation: crate::engine::skill::action::SkillInvocation =
                    crate::engine::skill::action::SkillRequest {
                        source_uid: owner_uid,
                        skill_id,
                    }
                    .into();
                invocation.target = crate::engine::skill::action::SkillTarget::Explicit(target_uid);
                invocation.mode = crate::engine::skill::action::SkillExecutionMode::Synchronization;
                let result = drain::run_skill(
                    &mut self.managers,
                    &pool,
                    &self.catalog,
                    &mut self.determinism,
                    crate::engine::skill::target::TargetContext {
                        battle_id: self.fight.battle_id.unwrap_or_default(),
                        current_round: self.round_state.cur_round,
                        runtime_target_uid: target_uid,
                        ..Default::default()
                    },
                    invocation,
                    crate::engine::skill::action::SkillModifiers::default(),
                )
                .inspect_err(|error| tracing::warn!(?error, "cloth skill execution failed"))
                .ok()?;
                project_result(result, wire)
                    .inspect_err(|error| tracing::warn!(%error, "cloth skill projection failed"))
                    .ok()?
            }
            _ => return None,
        };
        let mut round = continuation_round_shell(
            &self.fight,
            &self.round_state,
            self.managers.card.ai_queue(),
            self.managers.player.power(),
        );
        self.managers.sync_entities(&mut self.fight);
        if skill_type == ClothSkillType::ClothSkill {
            round.ex_point_info = self.managers.ex_point_info(&self.fight);
        }
        let hero_sp_attributes = self
            .managers
            .hero_sp_attributes(&self.fight, self.wire.schema);
        let tuning_snapshot =
            skill_type == ClothSkillType::ClothSkill && fight_version == FightVersion::V7;
        if tuning_snapshot {
            self.round_state.hero_sp_attributes = hero_sp_attributes.clone();
            round.hero_sp_attributes.extend(hero_sp_attributes);
            let buffs = self.managers.buff.layer_halo_sync();
            if !buffs.is_empty() {
                let mut sync = drain::DrainResult::default();
                sync.frames.push(record::SemanticFrame {
                    owner: record::FrameOwner::Command,
                    trigger: record::FrameTrigger::Active,
                    items: vec![record::FrameItem::Cue(record::RoundCue::LayerHaloSync {
                        buffs,
                    })],
                });
                round.next_round_begin_step = project_result(sync, wire)
                    .inspect_err(|error| {
                        tracing::warn!(%error, "cloth skill layer halo sync projection failed")
                    })
                    .ok()?;
            }
        } else if hero_sp_attributes != self.round_state.hero_sp_attributes {
            self.round_state.hero_sp_attributes = hero_sp_attributes.clone();
            round.hero_sp_attributes = hero_sp_attributes;
        } else {
            round.hero_sp_attributes.clear();
        }
        round.fight_step = steps;
        self.round = Some(round.clone());
        Some(UseClothSkillReply { round: Some(round) })
    }

    pub fn take_redeal_card_push(&mut self) -> Option<RedealCardInfoPush> {
        self.pending_redeal.take()
    }
}

fn project_changes(
    changes: impl IntoIterator<Item = change::BattleChange>,
    wire: WireProfile,
) -> Result<Vec<FightStep>, String> {
    let frame = record::SemanticFrame {
        owner: record::FrameOwner::Command,
        trigger: record::FrameTrigger::Active,
        items: changes
            .into_iter()
            .map(|change| record::FrameItem::Change(Box::new(change)))
            .collect(),
    };
    crate::engine::packet::timeline::project(&[frame], wire).map_err(|error| format!("{error:?}"))
}

#[cfg(test)]
mod tests;
