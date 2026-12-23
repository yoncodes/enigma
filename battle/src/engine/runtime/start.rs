use crate::engine::fight::versions::WireProfile;
use crate::engine::runtime::drain::BattleAccess;
use sonettobuf::{CardInfo, CardInfoPush, Fight, FightRound, FightStep};

use crate::engine::{
    manager::{
        BattleManagers,
        card::{CardCommand, CardSetAiQueue, CardSetup},
    },
    skill::{
        effect::SkillEffectCatalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
    },
};

use super::{BattleRuntime, determinism::RoundDeterminism, schedule};

fn run_start_schedule(
    fight: &Fight,
    managers: &mut BattleManagers,
    catalog: &SkillEffectCatalog,
    cards: schedule::OpeningSource,
    determinism: &mut RoundDeterminism,
    hand_size: usize,
    wire: WireProfile,
) -> Result<(Vec<FightStep>, Vec<CardInfo>), String> {
    let battle_catalog = managers.catalog();
    let pool =
        crate::engine::skill::target::TargetPool::from_fight_with_catalog(battle_catalog, fight);
    let context = crate::engine::skill::target::TargetContext {
        battle_id: fight.battle_id.unwrap_or_default(),
        current_round: 1,
        ..Default::default()
    };
    let (result, visible_cards) = schedule::run_start(
        battle_catalog,
        BattleAccess::new(managers, &pool, catalog, determinism, context),
        cards,
        hand_size,
    )
    .map_err(|error| format!("{error:?}"))?;
    let steps = crate::engine::packet::timeline::project(&result.frames, wire)
        .map_err(|error| format!("{error:?}"))?;
    Ok((steps, visible_cards))
}

impl BattleRuntime {
    pub(super) fn extend_current_card_skill_roots(&mut self) {
        let skill_ids = self
            .managers
            .card
            .hand()
            .iter()
            .chain(self.managers.card.draw_pile())
            .chain(self.managers.card.team_cards())
            .chain(self.managers.card.ai_queue())
            .filter_map(|card| card.skill_id)
            .filter(|skill_id| *skill_id > 0)
            .collect::<Vec<_>>();

        self.catalog_data
            .expect("battle runtime was not constructed with a catalog")
            .extend_skill_roots(&mut self.catalog, skill_ids, std::iter::empty());
    }

    pub fn start_round(
        &mut self,
        determinism: Option<RoundDeterminism>,
    ) -> Result<FightRound, String> {
        if let Some(determinism) = determinism {
            self.determinism = determinism;
        }
        let round = self.build_start_round_from_schedule()?;
        self.round = Some(round.clone());
        Ok(round)
    }

    pub(crate) fn start_state(&self) -> (&Fight, Option<&FightRound>) {
        (&self.fight, self.round.as_ref())
    }

    pub fn build_start_steps(&mut self, cards: CardSetup) -> Result<Vec<FightStep>, String> {
        self.build_start_schedule(cards).map(|(steps, _)| steps)
    }

    fn build_start_schedule(
        &mut self,
        cards: impl Into<schedule::OpeningSource>,
    ) -> Result<(Vec<FightStep>, Vec<CardInfo>), String> {
        let hand_size =
            crate::engine::manager::card::start::hand_size(&self.fight, self.wire.version);
        run_start_schedule(
            &self.fight,
            &mut self.managers,
            &self.catalog,
            cards.into(),
            &mut self.determinism,
            hand_size,
            self.wire,
        )
    }

    pub(super) fn build_start_round_from_schedule(&mut self) -> Result<FightRound, String> {
        let battle_id = self.fight.battle_id.unwrap_or_default();
        let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
            self.catalog_data
                .expect("battle runtime was not constructed with a catalog"),
            &self.fight,
        );
        let context = crate::engine::skill::target::TargetContext {
            battle_id,
            current_round: self.round_state.cur_round,
            ..Default::default()
        };
        let extra_ai_actions = crate::engine::round::modifier::ai_action_bonus(
            &pool,
            &self.managers,
            &self.catalog,
            &mut self.determinism,
            context,
        );
        let (captured, captured_draws) = self
            .determinism
            .take_start_decks()
            .map(|(ai, player, draws, reserved_ultimate_slots)| {
                (
                    Some(
                        crate::engine::manager::card::start::CapturedDeckSeed::Opening {
                            ai,
                            player,
                            reserved_ultimate_slots,
                        },
                    ),
                    draws,
                )
            })
            .unwrap_or_default();
        let decks = crate::engine::manager::card::start::configured_start_decks(
            &self.fight,
            &self.managers,
            &self.catalog,
            &self.determinism,
            extra_ai_actions,
            battle_id,
            captured,
        )?;
        let used_capture = decks.used_capture;
        if used_capture {
            self.determinism.enqueue_card_draws(captured_draws);
        }
        let ai_deck = decks.ai;
        let player_deck = decks.player;
        self.catalog_data
            .expect("battle runtime was not constructed with a catalog")
            .extend_skill_roots(
                &mut self.catalog,
                ai_deck.iter().filter_map(|card| card.skill_id),
                std::iter::empty(),
            );
        let opening_hand_size = player_deck
            .iter()
            .filter(|card| !card.temp_card.unwrap_or_default())
            .count();
        let (opening_deal, configured_deal) = if let Some(configured) =
            crate::engine::manager::card::start::opening_deal(
                self.managers.catalog(),
                &self.fight,
                self.wire.version,
            )? {
            (configured, true)
        } else {
            let basics = if used_capture {
                Vec::new()
            } else {
                crate::engine::manager::card::start::generated_deal_basics(
                    &self.fight,
                    self.wire.version,
                )
            };
            let drawn = self.determinism.deal_cards(
                &available_player_cards(self.managers.catalog(), &self.fight),
                &basics,
                opening_hand_size,
            );
            if drawn.len() == opening_hand_size {
                (drawn, false)
            } else {
                (player_deck.clone(), false)
            }
        };
        self.determinism
            .enqueue_card_draws(crate::engine::manager::card::start::refill_draws(
                self.managers.catalog(),
                &self.fight,
                self.wire.version,
            )?);
        let draw_pile = crate::engine::manager::card::start::configured_draw_bag(
            self.managers.catalog(),
            &self.fight,
        );
        let deck_num = crate::engine::manager::card::start::deck_size(&self.fight);
        let ai_hand = crate::engine::manager::card::ai::deal_opening_ai_hand(
            &self.fight,
            &self.managers,
            &ai_deck,
            &mut self.determinism,
        );
        if !ai_hand.is_empty() {
            self.managers
                .execute_card(CardCommand::DealAiHand(
                    crate::engine::manager::card::CardDealAiHand {
                        origin: CommandOrigin {
                            domain: RuleDomain::Lifecycle,
                            key: DefinitionKey::new(0, "OpeningAiHand"),
                        },
                        cards: ai_hand,
                    },
                ))
                .map_err(|error| format!("{error:?}"))?;
        }
        self.managers
            .execute_card(CardCommand::SetAiQueue(CardSetAiQueue {
                origin: CommandOrigin {
                    domain: RuleDomain::Lifecycle,
                    key: DefinitionKey::new(0, "OpeningAiQueue"),
                },
                cards: ai_deck,
            }))
            .map_err(|error| format!("{error:?}"))?;
        if let Some(indices) = self.determinism.take_ai_play_indices() {
            self.managers
                .execute_card(CardCommand::CommitAiQueueSlots(
                    crate::engine::manager::card::CardCommitAiQueueSlots {
                        origin: CommandOrigin {
                            domain: RuleDomain::Lifecycle,
                            key: DefinitionKey::new(0, "OpeningAiQueueSlots"),
                        },
                        indices,
                    },
                ))
                .map_err(|error| format!("{error:?}"))?;
        }
        let setup = CardSetup {
            hand: opening_deal,
            draw_pile,
            deck_num,
        };
        let opening = if configured_deal {
            schedule::OpeningSource::Configured(setup)
        } else {
            schedule::OpeningSource::Standard(setup)
        };
        let (steps, mut visible_cards) = self.build_start_schedule(opening)?;
        if configured_deal {
            self.managers
                .execute_card(CardCommand::PreserveRefillFloor)
                .map_err(|error| format!("{error:?}"))?;
        }
        if configured_deal
            || self
                .managers
                .catalog()
                .is_mechanic_tutorial(self.fight.episode_id.unwrap_or_default())
        {
            self.managers
                .execute_card(CardCommand::PreserveDeckCount)
                .map_err(|error| format!("{error:?}"))?;
        }
        visible_cards.extend_from_slice(self.managers.card.team_cards());
        self.round_state.act_point = crate::engine::round::state::next_action_points(
            &self.fight,
            &pool,
            &self.managers,
            &self.catalog,
            &mut self.determinism,
            context,
        );
        self.round_state.hero_sp_attributes = self
            .managers
            .hero_sp_attributes(&self.fight, self.wire.schema);
        self.round_state.last_change_hero_uid = self.fight.last_change_hero_uid.or(Some(0));
        self.extend_current_card_skill_roots();
        let attacker = self.fight.attacker.as_ref();
        Ok(FightRound {
            act_point: Some(self.round_state.act_point),
            is_finish: Some(self.round_state.is_finish),
            move_num: Some(self.round_state.move_num),
            ai_use_cards: self.managers.card.ai_queue().to_vec(),
            power: Some(self.managers.player.power()),
            skill_infos: attacker
                .map(|team| team.skill_infos.clone())
                .unwrap_or_default(),
            before_cards1: Vec::new(),
            team_a_cards1: visible_cards,
            before_cards2: Vec::new(),
            team_a_cards2: Vec::new(),
            next_round_begin_step: Vec::new(),
            use_card_list: Vec::new(),
            cur_round: Some(self.round_state.cur_round),
            hero_sp_attributes: self.round_state.hero_sp_attributes.clone(),
            last_change_hero_uid: self.round_state.last_change_hero_uid,
            ex_point_info: self.managers.ex_point_info(&self.fight),
            fight_step: steps,
            total_step: None,
            fight_step_bytes: None,
            qte_total_hurt: None,
        })
    }

    pub fn card_info_push(&self) -> CardInfoPush {
        let cards = self
            .managers
            .card
            .hand()
            .iter()
            .chain(self.managers.card.team_cards())
            .cloned()
            .collect::<Vec<_>>();
        let mut deal_cards = if let Some(opening_deal) = self.managers.card.opening_deal() {
            opening_deal
                .iter()
                .chain(self.managers.card.team_cards())
                .cloned()
                .collect()
        } else {
            cards.clone()
        };
        for card in &mut deal_cards {
            card.energy = Some(0);
            card.extra_infos.clear();
        }
        CardInfoPush {
            card_group: cards,
            act_point: Some(self.round_state.act_point),
            move_num: Some(0),
            before_cards: Vec::new(),
            deal_card_group: deal_cards,
            extra_move_act: Some(0),
            is_gm: Some(false),
        }
    }
}

pub(super) fn available_player_cards(
    catalog: crate::catalog::BattleCatalog,
    fight: &Fight,
) -> Vec<CardInfo> {
    crate::engine::manager::card::pool::player_candidate_pool_from(
        fight,
        |_| false,
        |entity| catalog.device_card_weights(entity),
    )
}
