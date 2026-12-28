use sonettobuf::{
    CardInfo, Fight, FightRound, FightStatistics, HeroExAttribute, HeroSpAttribute,
    RedealCardInfoPush, UseCardStatistics,
};

use crate::{
    catalog::BattleCatalog,
    engine::{
        fight::versions::{AbsorbHurtMapLayout, FightVersion, FightWireSchema, WireProfile},
        manager::{BattleManagers, card::RefilledCardSource},
        round::{outcome::battle_outcome, state::RoundState},
        skill::effect::SkillEffectCatalog,
    },
};

use self::determinism::RoundDeterminism;

pub use crate::engine::round::outcome::BattleOutcome;

pub(crate) mod change;
pub mod cloth_skill;
pub(crate) mod conduit;
pub mod determinism;
pub(crate) mod drain;
pub(crate) mod executor;
mod objective;
mod qte;
pub(crate) mod record;
mod resync;
mod round;
mod round_end_ultimate;
pub(crate) mod schedule;
pub mod skill;
mod start;

pub use self::cloth_skill::ClothSkillType;

/// Owns one authoritative battle simulation and its deterministic round state.
///
/// Durable combat state lives in `managers`; protobuf `Fight` is synchronized
/// only at explicit response boundaries.
#[derive(Debug, Clone, Default)]
pub struct BattleRuntime {
    catalog_data: Option<BattleCatalog>,
    fight: Fight,
    wire: WireProfile,
    managers: BattleManagers,
    catalog: SkillEffectCatalog,
    round: Option<FightRound>,
    round_state: RoundState,
    determinism: RoundDeterminism,
    pending_redeal: Option<RedealCardInfoPush>,
    // These owners already ran RoundStartCondition/100 while entering the wave.
    wave_entry_condition_uids: Vec<i64>,
    cloth_redealt: bool,
    objectives: objective::ObjectiveProgress,
}

#[derive(Default)]
pub struct RuntimeOptions {
    pub ex_attributes: Vec<(i64, HeroExAttribute)>,
    pub sp_attributes: Vec<(i64, HeroSpAttribute)>,
    pub player_level: i32,
    pub wire_schema: FightWireSchema,
}

#[derive(Debug, Clone)]
pub struct AutoRoundPlanner {
    fight: Fight,
    managers: BattleManagers,
    catalog: SkillEffectCatalog,
    round_state: RoundState,
    determinism: RoundDeterminism,
    devices: Vec<sonettobuf::FightDeviceOper>,
    cloth_redealt: bool,
}

#[derive(Debug)]
pub enum AutoRoundError {
    InvalidRequest,
    Engine(String),
}

impl AutoRoundPlanner {
    pub fn plan(
        &self,
        request: &sonettobuf::AutoRoundRequest,
    ) -> Result<sonettobuf::AutoRoundReply, AutoRoundError> {
        crate::engine::auto_battle::plan(
            request,
            crate::engine::auto_battle::RoundSnapshot {
                fight: &self.fight,
                managers: &self.managers,
                catalog: &self.catalog,
                round_state: &self.round_state,
                determinism: &self.determinism,
                ally_aims: &[],
                card_pick: None,
            },
            self.devices.clone(),
            self.cloth_redealt,
        )
        .map_err(|error| match error {
            crate::engine::auto_battle::AutoBattleError::InvalidChoice => {
                AutoRoundError::InvalidRequest
            }
            error => AutoRoundError::Engine(format!("auto-battle planning failed: {error:?}")),
        })
    }
}

impl BattleRuntime {
    fn auto_round_state(&self) -> (BattleManagers, RoundState) {
        let mut round_state = self.round_state.clone();
        round_state.begin_round();
        let mut managers = self.managers.clone();
        managers.begin_action_round();
        (managers, round_state)
    }

    pub(crate) fn auto_round_planner(&self) -> AutoRoundPlanner {
        let (managers, round_state) = self.auto_round_state();
        AutoRoundPlanner {
            fight: self.fight.clone(),
            managers,
            catalog: self.catalog.clone(),
            round_state,
            determinism: self.determinism.clone(),
            devices: self.conduit_operations(),
            cloth_redealt: self.cloth_redealt,
        }
    }

    /// Plans client auto-battle operations without mutating authoritative state.
    pub fn try_plan_auto_round(
        &self,
        request: &sonettobuf::AutoRoundRequest,
    ) -> Result<sonettobuf::AutoRoundReply, String> {
        self.plan_auto_with_ally_aims(request, &[])
    }

    pub(crate) fn plan_auto_with_ally_aims(
        &self,
        request: &sonettobuf::AutoRoundRequest,
        ally_aims: &[crate::engine::auto_battle::ally_aim::ObservedAllyAim],
    ) -> Result<sonettobuf::AutoRoundReply, String> {
        self.plan_auto_with_observations(request, ally_aims, None)
    }

    pub(crate) fn plan_auto_with_observations(
        &self,
        request: &sonettobuf::AutoRoundRequest,
        ally_aims: &[crate::engine::auto_battle::ally_aim::ObservedAllyAim],
        card_pick: Option<&crate::engine::auto_battle::observed_card::ObservedCardPick>,
    ) -> Result<sonettobuf::AutoRoundReply, String> {
        let (managers, round_state) = self.auto_round_state();
        crate::engine::auto_battle::plan(
            request,
            crate::engine::auto_battle::RoundSnapshot {
                fight: &self.fight,
                managers: &managers,
                catalog: &self.catalog,
                round_state: &round_state,
                determinism: &self.determinism,
                ally_aims,
                card_pick,
            },
            self.conduit_operations(),
            self.cloth_redealt,
        )
        .map_err(|error| format!("auto-battle planning failed: {error:?}"))
    }

    pub(crate) fn rolls_auto_ally_aim(&self, skill_id: i32) -> bool {
        crate::engine::auto_battle::ally_aim::uses_roll(&self.catalog, skill_id)
    }

    pub(crate) fn active_skill_slot(&self, source_uid: i64, skill_id: i32, device: bool) -> i32 {
        let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
            self.catalog_data
                .expect("battle runtime was not constructed with a catalog"),
            &self.fight,
        );
        let mode = if device {
            crate::engine::skill::action::SkillExecutionMode::Device
        } else {
            crate::engine::skill::action::SkillExecutionMode::Active
        };
        skill::active_skill_slot(&self.managers, &pool, source_uid, skill_id, mode)
    }

    #[cfg(test)]
    pub fn plan_auto_round(
        &self,
        request: &sonettobuf::AutoRoundRequest,
    ) -> sonettobuf::AutoRoundReply {
        let mut fixture = self.clone();
        fixture.extend_current_card_skill_roots();
        fixture
            .try_plan_auto_round(request)
            .expect("auto-battle fixture should have valid conduit state")
    }

    /// Evaluates the current terminal or wave outcome from manager-owned state.
    pub fn outcome(&self) -> BattleOutcome {
        let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
            self.catalog_data
                .expect("battle runtime was not constructed with a catalog"),
            &self.fight,
        );
        battle_outcome(&self.fight, &pool, &self.managers)
    }

    pub fn current_round(&self) -> i32 {
        self.round_state.cur_round
    }

    pub fn current_wave(&self) -> i32 {
        self.managers.wave.current_wave()
    }

    pub(crate) fn fight_version(&self) -> FightVersion {
        self.wire.version
    }

    pub fn uses_absolute_round_numbers(&self) -> bool {
        self.wire.version.uses_absolute_round_numbers()
    }

    pub fn uses_current_round_setup(&self) -> bool {
        self.wire.version == FightVersion::V7
    }

    /// Preserves the absorb-map schema already established by an authoritative opening round.
    pub fn inherit_absorb_hurt_map_layout(&mut self, round: &FightRound) -> Result<(), String> {
        if let Some(layout) = observed_absorb_hurt_map_layout(round)? {
            self.wire.absorb = layout;
        }
        Ok(())
    }

    pub fn reconnect_state(&self) -> (Fight, Option<FightRound>) {
        let mut fight = self.fight.clone();
        self.managers.sync_reconnect_fight(&mut fight);
        if self.round.is_some() {
            fight.cur_round = Some(self.round_state.cur_round);
            fight.is_finish = Some(self.round_state.is_finish);
            if let Some(uid) = self.round_state.last_change_hero_uid {
                fight.last_change_hero_uid = Some(uid);
            }
        }
        let last_round = self.round.as_ref().map(|last| FightRound {
            fight_step: Vec::new(),
            act_point: Some(self.round_state.act_point),
            is_finish: Some(self.round_state.is_finish),
            move_num: Some(self.round_state.move_num),
            ex_point_info: self.managers.ex_point_info(&fight),
            ai_use_cards: self.managers.card.ai_queue().to_vec(),
            power: Some(self.managers.player.power()),
            skill_infos: fight
                .attacker
                .as_ref()
                .map(|team| team.skill_infos.clone())
                .unwrap_or_default(),
            before_cards1: Vec::new(),
            team_a_cards1: Vec::new(),
            before_cards2: Vec::new(),
            team_a_cards2: Vec::new(),
            next_round_begin_step: Vec::new(),
            use_card_list: Vec::new(),
            cur_round: Some(self.round_state.cur_round),
            hero_sp_attributes: self.managers.hero_sp_attributes(&fight, self.wire.schema),
            last_change_hero_uid: self.round_state.last_change_hero_uid,
            total_step: None,
            fight_step_bytes: None,
            qte_total_hurt: last.qte_total_hurt,
        });
        (fight, last_round)
    }

    pub fn reconnect_card_info_push(&self) -> sonettobuf::CardInfoPush {
        let cards = self
            .managers
            .card
            .hand()
            .iter()
            .chain(self.managers.card.team_cards())
            .cloned()
            .collect();
        sonettobuf::CardInfoPush {
            card_group: cards,
            act_point: Some(self.round_state.act_point),
            move_num: Some(self.round_state.move_num),
            before_cards: Vec::new(),
            deal_card_group: Vec::new(),
            extra_move_act: Some(0),
            is_gm: Some(false),
        }
    }

    pub fn dead_attacker_count(&self) -> usize {
        self.fight
            .attacker
            .iter()
            .flat_map(|team| team.entitys.iter())
            .filter_map(|entity| entity.uid)
            .filter(|uid| self.managers.hp.current(*uid) <= 0)
            .count()
    }

    pub fn defeated_defender_count(&self) -> usize {
        self.managers
            .entity
            .defeated_combatant_count(2, &self.managers.hp)
    }

    pub fn battle_seed(&self) -> u64 {
        self.fight.battle_id.unwrap_or_default().max(0) as u64
    }

    pub fn card_hand(&self) -> &[CardInfo] {
        self.managers.card.hand()
    }

    pub fn card_deck(&self, team_type: i32) -> Option<&[CardInfo]> {
        match team_type {
            0 => Some(self.managers.card.draw_pile()),
            1 => Some(self.managers.card.ai_queue()),
            _ => None,
        }
    }

    /// Seeds externally observed random draws without bypassing legal draw candidates.
    /// Each round's seeds replace any the previous round left unused.
    pub fn seed_card_draws(&mut self, cards: Vec<CardInfo>) {
        self.determinism.clear_card_draws();
        self.determinism.enqueue_card_draws(cards);
    }

    pub fn seed_spellbox_draws(&mut self, cards: &[CardInfo]) {
        self.determinism
            .replace_spellbox_draws(self.managers.card.observed_spellbox_draws(cards));
    }

    pub(crate) fn seed_observed_redeal(&mut self, hand: &[CardInfo]) -> Result<(), String> {
        let pool = crate::engine::skill::target::TargetPool::from_fight_with_catalog(
            self.catalog_data
                .expect("battle runtime was not constructed with a catalog"),
            &self.fight,
        );
        let candidates =
            crate::engine::mechanic::card::CardMechanic.redeal_candidates(&self.managers);
        let basics =
            crate::engine::mechanic::card::CardMechanic.redeal_basics(&self.managers, &pool);
        let draws = self
            .managers
            .card
            .observed_redeal_draws_from(hand, &candidates, &basics)
            .map_err(|reason| format!("captured redeal is not reachable: {reason}"))?;
        self.seed_card_draws(draws);
        Ok(())
    }

    pub fn seed_next_ai_cards(&mut self, cards: Vec<CardInfo>) {
        self.determinism.enqueue_next_ai_card_snapshot(cards);
    }

    pub fn seed_opening_ai_hand(&mut self, cards: Vec<CardInfo>) {
        self.determinism.enqueue_opening_ai_hand(cards);
    }

    pub fn seed_ai_card_draws(&mut self, cards: impl IntoIterator<Item = CardInfo>) {
        self.determinism.replace_ai_card_draws(cards);
    }

    pub fn seed_ai_play_indices(&mut self, indices: Vec<Option<usize>>) {
        self.determinism.replace_ai_play_indices(indices);
    }

    pub fn seed_crystal_cards(&mut self, cards: impl IntoIterator<Item = CardInfo>) {
        self.determinism.enqueue_crystal_cards(cards);
    }

    pub fn seed_skill_targets(
        &mut self,
        choices: impl IntoIterator<Item = determinism::SkillTargetChoice>,
    ) {
        self.determinism.replace_skill_target_choices(choices);
    }

    pub fn seed_confused_targets(
        &mut self,
        choices: impl IntoIterator<Item = determinism::ConfusedTargetChoice>,
    ) {
        self.determinism.replace_confused_targets(choices);
    }

    pub fn seed_conduit_aims(
        &mut self,
        choices: impl IntoIterator<Item = determinism::ConduitAimChoice>,
    ) {
        self.determinism.replace_conduit_aims(choices);
    }

    pub fn seed_hidden_crits(
        &mut self,
        skill_id: i32,
        source_uid: i64,
        choices: impl IntoIterator<Item = bool>,
    ) {
        self.determinism
            .enqueue_hidden_crits(skill_id, source_uid, choices);
    }

    /// Seeds observed crit outcomes per rolling skill or buff and source, in roll order.
    /// Each round's seeds replace any the previous round left unused.
    pub fn seed_crits(
        &mut self,
        hidden: impl IntoIterator<Item = ((i32, i64), bool)>,
        additional: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
        indirect_heals: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
    ) {
        self.determinism.clear_crit_choices();
        for ((skill_id, source_uid), crit) in hidden {
            self.determinism
                .enqueue_hidden_crits(skill_id, source_uid, [crit]);
        }
        for ((skill_id, source_uid, target_uid), crit) in additional {
            self.determinism
                .enqueue_additional_crits(skill_id, source_uid, target_uid, [crit]);
        }
        self.determinism.enqueue_indirect_heal_crits(indirect_heals);
    }

    pub fn seed_periodic_origin_crits(
        &mut self,
        choices: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
    ) {
        self.determinism.replace_periodic_origin_crits(choices);
    }

    pub fn seed_scheduled_dot_crits(
        &mut self,
        choices: impl IntoIterator<Item = ((i32, i64, i64), bool)>,
    ) {
        self.determinism.replace_scheduled_dot_crits(choices);
    }

    /// Seeds observed hands after weighted card-energy allocations; each round replaces the last.
    pub fn seed_card_energy_allocations(&mut self, hands: impl IntoIterator<Item = Vec<CardInfo>>) {
        self.determinism.replace_card_energy_allocations(hands);
    }

    pub fn seed_clue_positions(
        &mut self,
        positions: impl IntoIterator<Item = (i32, i64, i32, i32)>,
    ) {
        self.determinism.replace_clue_positions(positions);
    }

    pub fn seed_random_skills(&mut self, skills: impl IntoIterator<Item = i32>) {
        self.determinism.enqueue_random_skills(skills);
    }

    pub fn seed_random_buff_pools(
        &mut self,
        choices: impl IntoIterator<Item = determinism::RandomBuffChoice>,
    ) {
        self.determinism.replace_random_buff_pools(choices);
    }

    pub fn seed_random_buff_copies(
        &mut self,
        choices: impl IntoIterator<Item = determinism::RandomBuffCopyChoice>,
    ) {
        self.determinism.replace_random_buff_copies(choices);
    }

    pub fn seed_catapult_choices(&mut self, choices: Vec<determinism::CatapultChoice>) {
        self.determinism.replace_catapult_choices(choices);
    }

    pub fn seed_refill_conversion_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::RefillConversionChoice>,
    ) {
        self.determinism.replace_refill_conversion_choices(choices);
    }

    pub fn observed_refill_sources(
        &self,
        before: &[CardInfo],
        drawn: &[CardInfo],
        raw_compositions: usize,
    ) -> Option<Vec<(usize, RefilledCardSource)>> {
        self.managers
            .card
            .observed_refill_sources(before, drawn, raw_compositions)
    }

    pub fn seed_hand_rank_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::HandRankChoice>,
    ) {
        self.determinism.replace_hand_rank_choices(choices);
    }

    pub fn seed_hand_card_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::HandCardChoice>,
    ) {
        self.determinism.replace_hand_card_choices(choices);
    }

    pub fn seed_paid_card_ranks(
        &mut self,
        ranks: impl IntoIterator<Item = determinism::PaidCardRankChoice>,
    ) {
        self.determinism.replace_paid_card_ranks(ranks);
    }

    pub fn seed_shell_moxie_choices(&mut self, choices: impl IntoIterator<Item = bool>) {
        self.determinism.replace_shell_moxie_choices(choices);
    }

    pub fn seed_status_grants(&mut self, choices: Vec<determinism::StatusGrantObservation>) {
        self.determinism.replace_status_grants(choices);
    }

    pub fn seed_ultimate_repeat_targets(
        &mut self,
        choices: Vec<determinism::UltimateRepeatTargets>,
    ) {
        self.determinism.replace_ultimate_repeat_targets(choices);
    }

    /// Seeds observed outcomes of random skill conditions per skill and source, in roll order.
    /// Each round's seeds replace any the previous round left unused.
    pub fn seed_condition_random_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::ConditionRandomChoice>,
    ) {
        self.determinism.replace_condition_random_choices(choices);
    }

    pub fn seed_bullet_condition_rolls(
        &mut self,
        rolls: impl IntoIterator<Item = determinism::BulletConditionRoll>,
    ) {
        self.determinism.replace_bullet_condition_rolls(rolls);
    }

    pub fn seed_conduit_condition_rolls(
        &mut self,
        rolls: impl IntoIterator<Item = determinism::ConduitConditionRoll>,
    ) {
        self.determinism.replace_conduit_condition_rolls(rolls);
    }

    pub fn seed_previous_card_repeat_rolls(
        &mut self,
        rolls: impl IntoIterator<Item = determinism::PreviousCardRepeatRoll>,
    ) {
        self.determinism.replace_previous_card_repeat_rolls(rolls);
    }

    pub fn seed_condition_outcomes(&mut self, outcomes: Vec<determinism::ConditionOutcomes>) {
        self.determinism.replace_condition_outcomes(outcomes);
    }

    pub fn seed_delegated_caster_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::DelegatedCasterChoice>,
    ) {
        self.determinism.replace_delegated_caster_choices(choices);
    }

    pub fn seed_crystal_reuse_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::CrystalReuseChoice>,
    ) {
        self.determinism.replace_crystal_reuse_choices(choices);
    }

    pub fn seed_qte_ally_buff_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::QteAllyBuffChoice>,
    ) {
        self.determinism.replace_qte_ally_buff_choices(choices);
    }

    pub fn active_qte_ally_buff_carriers(&self, actor_uid: i64) -> Vec<(i64, i32)> {
        let owners = self.managers.entity.alive_combatants(1, &self.managers.hp);
        crate::engine::skill::subscriber::active_buffs_for_owners(
            &self.managers,
            crate::engine::event::kind::EventKind::AllyAction,
            &owners,
        )
        .into_iter()
        .filter(|subscriber| {
            subscriber.owner_uid != actor_uid
                && crate::engine::skill::buff_act::subscriber_is_kind(
                    subscriber,
                    crate::engine::skill::buff_act::registry::BuffActKind::QteAllyAddBuff,
                )
        })
        .filter_map(|subscriber| {
            let [_, _, buff_id] = subscriber.args.as_slice() else {
                return None;
            };
            (*buff_id > 0).then_some((subscriber.owner_uid, *buff_id))
        })
        .collect()
    }

    pub fn active_status_grant_carriers(&self, actor_uid: i64) -> Vec<(i64, i32, Vec<i32>)> {
        crate::engine::skill::subscriber::active_buffs_for_owners(
            &self.managers,
            crate::engine::event::kind::EventKind::AllyAction,
            &[actor_uid],
        )
        .into_iter()
        .filter(|subscriber| {
            crate::engine::skill::buff_act::subscriber_is_kind(
                subscriber,
                crate::engine::skill::buff_act::registry::BuffActKind::ProbabilityStatusGrant,
            )
        })
        .filter_map(|subscriber| {
            let [_, _, categories @ ..] = subscriber.args.as_slice() else {
                return None;
            };
            (!categories.is_empty()).then(|| {
                (
                    subscriber.source_uid,
                    subscriber.buff_id,
                    categories.to_vec(),
                )
            })
        })
        .collect()
    }

    pub fn buff_at_layer_limit(&self, owner_uid: i64, buff_id: i32) -> bool {
        let limit = self
            .managers
            .buff
            .granted_stack_limit(owner_uid, owner_uid, buff_id);
        limit > 0 && self.managers.buff.buff_id_amount(owner_uid, buff_id) >= limit
    }

    pub fn seed_moxie_reduction_resistance_choices(
        &mut self,
        choices: impl IntoIterator<Item = determinism::MoxieReductionResistanceChoice>,
    ) {
        self.determinism
            .replace_moxie_reduction_resistance_choices(choices);
    }

    pub fn conduit_operations(&self) -> Vec<sonettobuf::FightDeviceOper> {
        self.managers
            .conduit
            .selections()
            .into_iter()
            .map(|(uid, index)| sonettobuf::FightDeviceOper {
                uid: Some(uid),
                index: Some(index),
            })
            .collect()
    }

    pub fn entity_info(&self, uid: i64) -> Option<sonettobuf::FightEntityInfo> {
        self.managers.entity_snapshot(uid)
    }

    pub fn ex_point_maximum(&self, uid: i64) -> Option<i32> {
        self.managers.ex_point.maximum(uid)
    }

    pub(crate) fn loaded_passive_skills(&self, uid: i64) -> &[i32] {
        self.managers.entity.passive_skills(uid).unwrap_or_default()
    }

    pub fn indicator_total(
        &self,
        indicator_id: crate::engine::manager::indicator::IndicatorId,
    ) -> i32 {
        self.managers.indicator.total(indicator_id)
    }

    pub fn activity_score(&self) -> i32 {
        self.managers.indicator.activity_score()
    }

    pub fn attack_statistics(&self) -> Vec<FightStatistics> {
        use crate::engine::fight::rules::ATTACKER_SIDE_UID;

        let attackers = self
            .fight
            .attacker
            .iter()
            .flat_map(|team| team.entitys.iter().chain(&team.sub_entitys))
            .filter_map(|entity| entity.uid);
        let version_seven = self.fight_version() == FightVersion::V7;
        let assist_boss = self
            .fight
            .attacker
            .as_ref()
            .filter(|_| version_seven)
            .and_then(|team| team.assist_boss.as_ref()?.uid)
            .filter(|&uid| {
                uid != ATTACKER_SIDE_UID && !attackers.clone().any(|actor| actor == uid)
            });
        let side_with_history = version_seven
            && !self
                .managers
                .buff
                .added_history_for_owner(ATTACKER_SIDE_UID)
                .is_empty()
            && !attackers.clone().any(|uid| uid == ATTACKER_SIDE_UID);

        attackers
            .chain(assist_boss)
            .chain(side_with_history.then_some(ATTACKER_SIDE_UID))
            .map(|hero_uid| FightStatistics {
                hero_uid: Some(hero_uid),
                harm: Some(self.managers.hp.total_damage_dealt(hero_uid)),
                hurt: Some(self.managers.hp.total_damage_taken(hero_uid)),
                heal: Some(self.managers.hp.total_healing_done(hero_uid)),
                cards: self
                    .managers
                    .card
                    .played_skill_counts(hero_uid)
                    .into_iter()
                    .map(|(skill_id, use_count)| UseCardStatistics {
                        skill_id: Some(skill_id),
                        use_count: Some(use_count),
                    })
                    .collect(),
                get_buffs: self
                    .managers
                    .buff
                    .added_history_for_owner(hero_uid)
                    .to_vec(),
                qte_skill_use_count: {
                    let count = self.managers.entity.qte_skill_use_count(hero_uid);
                    (count > 0).then_some(count)
                },
            })
            .collect()
    }

    pub fn extend_battle_rule_skills(
        &mut self,
        skills: impl IntoIterator<Item = crate::engine::fight::rules::OwnedBattleSkill>,
    ) {
        let skills = skills.into_iter().collect::<Vec<_>>();
        self.catalog_data
            .expect("battle runtime was not constructed with a catalog")
            .extend_skill_roots(
                &mut self.catalog,
                skills.iter().map(|skill| skill.skill_id),
                std::iter::empty(),
            );
        self.managers.battle_rule.extend_owned_skills(skills);
    }

    pub fn extend_tower_rules(&mut self, rules: crate::tower::ExtraRules) {
        self.extend_battle_rule_skills(rules.side_skills);
        if !rules.defender_passives.is_empty() {
            self.catalog_data
                .expect("battle runtime was not constructed with a catalog")
                .extend_skill_roots(
                    &mut self.catalog,
                    rules.defender_passives.iter().copied(),
                    std::iter::empty(),
                );
            self.managers.entity.extend_battle_rule_passives(
                crate::engine::fight::rules::Side::Defender,
                rules.defender_passives,
            );
        }
    }

    /// Seeds managers and the exact skill catalog from a fight.
    pub fn new(
        catalog: BattleCatalog,
        fight: Fight,
        options: RuntimeOptions,
    ) -> Result<Self, String> {
        let RuntimeOptions {
            ex_attributes,
            sp_attributes,
            player_level,
            wire_schema,
        } = options;
        let wire = fight.version.ok_or_else(|| "FightVersion(0)".to_owned())?;
        let fight_version = FightVersion::try_from(wire).map_err(|error| error.to_string())?;
        let mut managers = BattleManagers::seeded_with_catalog(catalog, &fight, fight_version)
            .map_err(|error| format!("{error:#}"))?;
        managers.player.set_level(player_level);
        if let Some(target_model_ids) = catalog.boss_rush_target_models(
            fight.episode_id.unwrap_or_default(),
            fight.battle_id.unwrap_or_default(),
        ) && let Some(target_uid) = fight.defender.as_ref().and_then(|team| {
            team.entitys
                .iter()
                .chain(&team.sub_entitys)
                .find(|entity| {
                    entity
                        .model_id
                        .is_some_and(|model_id| target_model_ids.contains(&model_id))
                })
                .and_then(|entity| entity.uid)
        }) {
            managers.indicator.track_damage(
                crate::engine::manager::indicator::IndicatorId::BossRushScore,
                target_uid,
            );
        }
        for (uid, attributes) in ex_attributes {
            managers.attribute.override_ex(uid, &attributes);
        }
        for (uid, attributes) in sp_attributes {
            managers.attribute.override_sp(uid, &attributes);
        }
        managers.attribute.sync_emitter_average(&fight);
        let round_state = RoundState::start(&fight);
        let determinism =
            RoundDeterminism::with_seed(fight.battle_id.unwrap_or_default().max(0) as u64);
        let skill_catalog = catalog.skill_effects_for_fight(&fight);

        Ok(Self {
            catalog_data: Some(catalog),
            fight,
            wire: WireProfile {
                version: fight_version,
                absorb: fight_version.default_absorb_layout(),
                schema: wire_schema,
            },
            managers,
            catalog: skill_catalog,
            round: None,
            round_state,
            determinism,
            pending_redeal: None,
            wave_entry_condition_uids: Vec::new(),
            cloth_redealt: false,
            objectives: Default::default(),
        })
    }
}

fn project_result(
    result: drain::DrainResult,
    wire: WireProfile,
) -> Result<Vec<sonettobuf::FightStep>, String> {
    crate::engine::packet::timeline::project(&result.frames, wire)
        .map_err(|error| format!("{error:?}"))
}

fn observed_absorb_hurt_map_layout(
    round: &FightRound,
) -> Result<Option<AbsorbHurtMapLayout>, String> {
    fn visit(
        steps: &[sonettobuf::FightStep],
        observed: &mut Option<AbsorbHurtMapLayout>,
    ) -> Result<(), String> {
        for step in steps {
            for effect in &step.act_effect {
                if let Some(param) = effect
                    .hurt_info
                    .as_ref()
                    .and_then(|hurt| hurt.absorb_hurt_param.as_deref())
                {
                    let map =
                        serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(param)
                            .map_err(|error| format!("invalid absorbHurtParam: {error}"))?;
                    let has_string =
                        |key| matches!(map.get(key), Some(serde_json::Value::String(_)));
                    let layout = match map.len() {
                        2 if has_string("reduceTeamShareShieldBuffMap")
                            && has_string("reduceShieldBuffMap") =>
                        {
                            AbsorbHurtMapLayout::TwoMaps
                        }
                        3 if has_string("reduceTeamShareShieldBuffMap")
                            && has_string("reduceShieldBuffMap")
                            && has_string("consumeFakeHpBuffMap") =>
                        {
                            AbsorbHurtMapLayout::ThreeMaps
                        }
                        _ => return Err("absorbHurtParam has an unsupported map layout".into()),
                    };
                    if observed.is_some_and(|current| current != layout) {
                        return Err("opening round mixes absorbHurtParam layouts".into());
                    }
                    *observed = Some(layout);
                }
                if let Some(child) = effect.fight_step.as_ref() {
                    visit(std::slice::from_ref(child), observed)?;
                }
            }
        }
        Ok(())
    }

    let mut observed = None;
    visit(&round.fight_step, &mut observed)?;
    Ok(observed)
}

#[cfg(test)]
mod tests;
