use crate::engine::fight::versions::FightVersion;
use sonettobuf::{CardInfo, Fight};

use crate::engine::{
    event::payload::{BattleEvent, BuffExpiry},
    manager::{
        BattleManagers,
        buff::ActiveBuffFeature,
        card::{CardInstanceId, enchant::waives_hand_limit, start::hand_size_from_count},
        eureka::{EurekaState, PowerType},
        ex_point::ExPointKind,
    },
    skill::buff_act::{is_kind, registry::BuffActKind},
    skill::target::{TargetEntity, TargetPool},
};

#[derive(Debug, Clone, Default)]
pub struct CardMechanic;

pub(crate) struct RefillLimit {
    base: usize,
    buffs_by_owner: Vec<RefillBuffs>,
    skill_delta: i32,
    tuning_delta: i32,
}

#[derive(Default)]
pub(crate) struct DealLimit {
    pub(crate) hand_size: usize,
    pub(crate) skill_slots: usize,
    pub(crate) borrowed: BorrowedRefill,
}

impl DealLimit {
    pub(crate) fn round_start_hand_size(&self) -> usize {
        if self.borrowed.is_empty() {
            self.hand_size
        } else {
            self.hand_size.saturating_sub(self.skill_slots)
        }
    }

    pub(crate) fn dealt_skill_slots(&self, counted_hand: usize, ordinary_retained: usize) -> usize {
        let ordinary_hand = self
            .hand_size
            .saturating_sub(self.skill_slots)
            .max(ordinary_retained);
        self.skill_slots
            .min(counted_hand.saturating_sub(ordinary_hand))
    }
}

#[derive(Default)]
pub(crate) struct BorrowedRefill(Vec<CardInstanceId>);

impl BorrowedRefill {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn after_deal(
        managers: &BattleManagers,
        pool: &TargetPool,
        ordinary_size: usize,
    ) -> Self {
        Self(
            counted_card_ids(managers, pool)
                .skip(ordinary_size)
                .collect(),
        )
    }

    pub(crate) fn ordinary_before_deal(
        &self,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> OrdinaryRefill {
        OrdinaryRefill(
            counted_card_ids(managers, pool)
                .filter(|id| !self.0.contains(id))
                .collect(),
        )
    }
}

pub(crate) struct OrdinaryRefill(Vec<CardInstanceId>);

impl OrdinaryRefill {
    pub(crate) fn retained(&self, managers: &BattleManagers, pool: &TargetPool) -> usize {
        counted_card_ids(managers, pool)
            .filter(|id| self.0.contains(id))
            .count()
    }
}

fn counted_card_ids<'a>(
    managers: &'a BattleManagers,
    pool: &'a TargetPool,
) -> impl Iterator<Item = CardInstanceId> + 'a {
    managers
        .card
        .hand_with_ids()
        .filter(|(_, card)| CardMechanic.counts_toward_hand_limit(card, managers, pool))
        .map(|(id, _)| id)
}

struct RefillBuffs {
    owner_uid: i64,
    buffs: Vec<RefillBuff>,
}

struct RefillBuff {
    uid: Option<i64>,
    delta: i32,
}

pub(crate) struct RoundStartRefill<'a> {
    limit: &'a RefillLimit,
    base: usize,
    floor: usize,
}

impl RoundStartRefill<'_> {
    pub(crate) fn after_expiry(self, events: &[BattleEvent]) -> DealLimit {
        let buff_delta = self.limit.buff_delta(|owner_uid, buff| {
            !events.iter().any(|event| {
                matches!(event, BattleEvent::BuffRemoved(change)
                    if change.target_uid == owner_uid
                        && buff.uid == Some(change.buff_uid)
                        && matches!(change.expiry, BuffExpiry::Duration(_)))
            })
        });
        self.limit.adjusted(self.base, buff_delta, self.floor)
    }
}

impl RefillLimit {
    fn opening(&self, floor: usize) -> DealLimit {
        self.adjusted(self.base, self.buff_delta(|_, _| true), floor)
    }

    pub(crate) fn is_reduced_by_buff(&self) -> bool {
        self.buff_delta(|_, _| true) < 0
    }

    fn buff_delta(&self, retains: impl Fn(i64, &RefillBuff) -> bool) -> i32 {
        self.buffs_by_owner
            .iter()
            .map(|owner| {
                let subtotal = owner
                    .buffs
                    .iter()
                    .filter(|buff| retains(owner.owner_uid, buff))
                    .map(|buff| i64::from(buff.delta))
                    .sum::<i64>();
                subtotal.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
            })
            .fold(0_i32, i32::saturating_add)
    }

    fn adjusted(&self, base: usize, buff_delta: i32, floor: usize) -> DealLimit {
        let base = (base as i32)
            .saturating_add(self.tuning_delta)
            .saturating_add(buff_delta);
        let hand_size = (base.saturating_add(self.skill_delta).max(0) as usize).max(floor);
        let base_without_skill = (base.max(0) as usize).max(floor);
        DealLimit {
            hand_size,
            skill_slots: hand_size.saturating_sub(base_without_skill),
            borrowed: BorrowedRefill::default(),
        }
    }

    pub(crate) fn current(&self, fight: &Fight, managers: &BattleManagers) -> DealLimit {
        self.adjusted(
            self.roster_base(fight, managers),
            self.buff_delta(|_, _| true),
            managers.card.refill_floor(),
        )
    }

    pub(crate) fn round_start(
        &self,
        fight: &Fight,
        managers: &BattleManagers,
    ) -> RoundStartRefill<'_> {
        RoundStartRefill {
            limit: self,
            base: self.roster_base(fight, managers),
            floor: managers.card.refill_floor(),
        }
    }

    fn roster_base(&self, fight: &Fight, managers: &BattleManagers) -> usize {
        let version = managers.fight_version();
        if version != FightVersion::V7
            || fight
                .attacker
                .as_ref()
                .is_none_or(|team| team.entitys.len() != 4)
        {
            return self.base;
        }
        let active = managers.entity.alive_combatants(1, &managers.hp).len();
        match active {
            1 | 2 if !managers.entity.has_reserve_roster(1) => {
                self.base.min(hand_size_from_count(active, version))
            }
            3 if !managers.entity.team_has_pending_promotion(1, &managers.hp) => active * 2,
            _ => self.base,
        }
    }
}

impl CardMechanic {
    fn is_free_side_card(
        &self,
        managers: &BattleManagers,
        card: &CardInfo,
        owner_uid: i64,
        skill_id: i32,
    ) -> bool {
        crate::engine::fight::rules::is_side_uid(owner_uid)
            && crate::engine::manager::card::UniversalCardSkill::try_from(skill_id).is_err()
            && !self.is_device_card(managers, card)
            && !matches!(
                card.card_type,
                Some(kind)
                    if kind == sonettobuf::card_info::CardType::RougeSp as i32
                        || kind == sonettobuf::card_info::CardType::CardDeckUseActPoint as i32
            )
    }

    pub(crate) fn uses_action_point(
        &self,
        card: &CardInfo,
        owner_uid: i64,
        skill_id: i32,
        managers: &BattleManagers,
        catalog: &crate::engine::skill::effect::catalog::SkillEffectCatalog,
    ) -> bool {
        if self.is_free_side_card(managers, card, owner_uid, skill_id) {
            return false;
        }
        crate::engine::manager::card::consumes_action_point(card)
            && !crate::engine::manager::card::deck::has_enchant_type(
                card,
                crate::engine::manager::card::EnchantedType::Lorenz,
            )
            && crate::engine::skill::buff_act::action_point::skill_uses_action_point(
                &managers.buff.active_features(&managers.hp),
                owner_uid,
                catalog.is_big_skill(skill_id),
            )
    }

    pub fn boss_ultimate_power(
        &self,
        managers: &BattleManagers,
        owner_uid: i64,
    ) -> Option<EurekaState> {
        let state = managers
            .eureka
            .get(owner_uid, PowerType::ZongMaoBossEnergy.id());
        (state.max > 0).then_some(state)
    }

    pub fn normal_hand_limit(
        &self,
        base: usize,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> usize {
        self.opening_deal_limit(base, managers, pool).hand_size
    }

    pub(crate) fn opening_deal_limit(
        &self,
        base: usize,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> DealLimit {
        self.refill_limit(base, managers, pool)
            .opening(managers.card.refill_floor())
    }

    pub(crate) fn tuning_hand_limit(
        &self,
        base: usize,
        managers: &BattleManagers,
        pool: &TargetPool,
        delta: i32,
    ) -> usize {
        let mut limit = self.refill_limit(base, managers, pool);
        limit.tuning_delta = delta;
        limit.opening(managers.card.refill_floor()).hand_size
    }

    pub(crate) fn refill_limit(
        &self,
        base: usize,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> RefillLimit {
        let buffs_by_owner = pool
            .attacker_main
            .iter()
            .filter(|entity| managers.hp.current(entity.uid) > 0)
            .filter_map(|entity| {
                let buffs: Vec<_> = managers
                    .buff
                    .buff_act_argument_by_instance(entity.uid, BuffActKind::CardLimitAdd, 0)
                    .map(|(uid, delta)| RefillBuff { uid, delta })
                    .collect();
                (!buffs.is_empty()).then_some(RefillBuffs {
                    owner_uid: entity.uid,
                    buffs,
                })
            })
            .collect();
        RefillLimit {
            base,
            buffs_by_owner,
            skill_delta: managers.card.hand_limit_bonus(),
            tuning_delta: managers.card.tuning_hand_limit_bonus(),
        }
    }

    pub fn ultimate_cost_offset(&self, managers: &BattleManagers, owner_uid: i64) -> i32 {
        if ExPointKind::from_wire(managers.ex_point.kind(owner_uid)) != ExPointKind::Common {
            return 0;
        }
        managers
            .buff
            .buff_act_scalar(
                owner_uid,
                crate::engine::skill::buff_act::registry::BuffActKind::ExSkillPointChange,
            )
            .saturating_add(managers.buff.buff_act_argument_scalar(
                owner_uid,
                crate::engine::skill::buff_act::registry::BuffActKind::SpExPointMaxAdd,
                1,
            ))
    }

    pub(crate) fn redeal_candidates(&self, managers: &BattleManagers) -> Vec<CardInfo> {
        let pool = managers.card.redeal_pool();
        let filtered = pool
            .iter()
            .filter(|card| {
                !card.uid.is_some_and(|uid| {
                    managers
                        .buff
                        .has_buff_act_kind(uid, BuffActKind::ReDealCardExclude)
                })
            })
            .cloned()
            .collect::<Vec<_>>();
        if filtered.is_empty() { pool } else { filtered }
    }

    pub(crate) fn redeal_basics(
        &self,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> Vec<CardInfo> {
        let current_pool = pool.runtime_view(managers);
        let eligible = current_pool
            .attacker_main
            .iter()
            .filter(|entity| {
                !managers
                    .buff
                    .has_buff_act_kind(entity.uid, BuffActKind::ReDealCardExclude)
            })
            .cloned()
            .collect::<Vec<_>>();
        let source = if eligible.is_empty() {
            &current_pool.attacker_main
        } else {
            &eligible
        };
        let basics = crate::engine::manager::card::pool::target_basic_candidate_pool(source);
        if basics.len() == source.len().saturating_mul(2) {
            basics
        } else {
            Vec::new()
        }
    }

    pub fn required_ultimate_cost(&self, managers: &BattleManagers, entity: &TargetEntity) -> i32 {
        if ExPointKind::from_wire(managers.ex_point.kind(entity.uid)) != ExPointKind::Common {
            return managers
                .catalog()
                .skill_big_skill_point(entity.ex_skill)
                .max(0);
        }
        managers
            .ex_point
            .base_maximum(entity.uid)
            .filter(|&maximum| maximum > 0)
            .unwrap_or_else(|| ExPointKind::Common.default_max())
            .saturating_add(self.ultimate_cost_offset(managers, entity.uid))
            .max(0)
    }

    pub fn ultimate_ready(&self, managers: &BattleManagers, entity: &TargetEntity) -> bool {
        if entity.ex_skill <= 0 {
            return false;
        }
        self.ultimate_resource_ready(managers, entity)
    }

    pub(crate) fn ultimate_skill_ready(
        &self,
        managers: &BattleManagers,
        entity: &TargetEntity,
        skill_id: i32,
    ) -> bool {
        entity.ex_skill > 0
            && self.ultimate_resource_ready_with(managers, entity, |kind| match kind {
                ExPointKind::Common => {
                    crate::engine::skill::cost::moxie(managers, entity, skill_id)
                }
                _ => self.required_ultimate_cost(managers, entity),
            })
    }

    pub fn ultimate_resource_ready(
        &self,
        managers: &BattleManagers,
        entity: &TargetEntity,
    ) -> bool {
        self.ultimate_resource_ready_with(managers, entity, |_| {
            self.required_ultimate_cost(managers, entity)
        })
    }

    fn ultimate_resource_ready_with(
        &self,
        managers: &BattleManagers,
        entity: &TargetEntity,
        required_cost: impl FnOnce(ExPointKind) -> i32,
    ) -> bool {
        if let Some(power) = self.boss_ultimate_power(managers, entity.uid) {
            return power.is_full() && !managers.buff.blocks_ex_skill_gain(entity.uid);
        }
        let kind = ExPointKind::from_wire(managers.ex_point.kind(entity.uid));
        if kind == ExPointKind::Clue {
            return false;
        }
        let required = required_cost(kind);
        let resource_ready = if kind == ExPointKind::Common || required > 0 {
            managers.ex_point.get(entity.uid) >= required
        } else {
            managers.ex_point.is_full(entity.uid)
        };
        resource_ready && !managers.buff.blocks_ex_skill_gain(entity.uid)
    }

    pub fn is_ultimate(
        &self,
        managers: &BattleManagers,
        card: &CardInfo,
        entity: &TargetEntity,
    ) -> bool {
        card.uid == Some(entity.uid)
            && card
                .skill_id
                .is_some_and(|skill_id| self.is_ultimate_skill(managers, skill_id, entity))
    }

    pub(crate) fn is_dealt_ultimate(
        &self,
        managers: &BattleManagers,
        card: &CardInfo,
        entity: &TargetEntity,
    ) -> bool {
        !crate::engine::manager::card::CardManager::is_sovereign(card)
            && self.is_ultimate(managers, card, entity)
    }

    pub fn is_ultimate_skill(
        &self,
        managers: &BattleManagers,
        skill_id: i32,
        entity: &TargetEntity,
    ) -> bool {
        skill_id == entity.ex_skill
            || managers
                .catalog()
                .skill_is_ultimate_for_model(skill_id, entity.model_id)
            || managers
                .ex_point
                .synchronization_definition(entity.uid)
                .is_some_and(|definition| definition.skills.contains(&skill_id))
    }

    pub fn can_add_normal_ultimate(
        &self,
        managers: &BattleManagers,
        entity: &TargetEntity,
    ) -> bool {
        self.ultimate_ready(managers, entity)
            && !self.ultimate_ignores_limit(managers, entity.uid, entity.ex_skill)
            && !managers
                .card
                .hand()
                .iter()
                .chain(managers.card.team_cards())
                .any(|card| self.is_dealt_ultimate(managers, card, entity))
    }

    pub fn refill_hand_len(&self, managers: &BattleManagers, pool: &TargetPool) -> usize {
        managers
            .card
            .hand()
            .iter()
            .filter(|card| self.counts_toward_hand_limit(card, managers, pool))
            .count()
    }

    pub fn counts_toward_hand_limit(
        &self,
        card: &CardInfo,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> bool {
        !waives_hand_limit(card)
            && (!card.temp_card.unwrap_or_default() || self.is_device_card(managers, card))
            && pool
                .entity(card.uid.unwrap_or_default())
                .is_none_or(|entity| {
                    !self.skill_ignores_limit(
                        managers,
                        entity.uid,
                        card.skill_id.unwrap_or_default(),
                        self.is_ultimate(managers, card, entity),
                    )
                })
    }

    pub fn is_device_card(&self, managers: &BattleManagers, card: &CardInfo) -> bool {
        card.skill_id.is_some_and(|skill_id| {
            managers.catalog().skill_effect_tag(skill_id)
                == crate::engine::skill::effect::catalog::SkillEffectTag::Device as i32
        })
    }

    pub fn normal_ultimate_cards(
        &self,
        pool: &TargetPool,
        managers: &BattleManagers,
    ) -> Vec<CardInfo> {
        pool.attacker_main
            .iter()
            .filter(|entity| managers.hp.current(entity.uid) > 0)
            .filter(|entity| self.can_add_normal_ultimate(managers, entity))
            .filter_map(|entity| {
                managers
                    .card
                    .draw_pile()
                    .iter()
                    .find(|card| self.is_ultimate(managers, card, entity))
                    .cloned()
                    .or_else(|| {
                        crate::engine::manager::card::pool::card_for_target(entity, entity.ex_skill)
                    })
            })
            .collect()
    }

    pub fn ultimate_ignores_limit(
        &self,
        managers: &BattleManagers,
        owner_uid: i64,
        skill_id: i32,
    ) -> bool {
        self.skill_ignores_limit(managers, owner_uid, skill_id, true)
    }

    pub(crate) fn entity_ultimate_ignores_limit(
        &self,
        managers: &BattleManagers,
        pool: &TargetPool,
        card: &CardInfo,
    ) -> bool {
        pool.entity(card.uid.unwrap_or_default())
            .is_some_and(|entity| {
                managers
                    .buff
                    .has_buff_act_kind(entity.uid, BuffActKind::EntityExSkillNotCalSize)
                    && self.is_ultimate(managers, card, entity)
            })
    }

    pub(crate) fn carried_team_cards(
        &self,
        managers: &BattleManagers,
        pool: &TargetPool,
    ) -> Vec<(i64, i32)> {
        let team_cards = managers.card.team_cards();
        if team_cards.is_empty() {
            return Vec::new();
        }
        let ignores_draw_limit = self.round_draw_waiver(managers, pool);
        team_cards
            .iter()
            .filter(|card| ignores_draw_limit(card))
            .filter_map(|card| card.uid.zip(card.skill_id))
            .collect()
    }

    pub(crate) fn round_draw_waiver<'a>(
        &self,
        managers: &'a BattleManagers,
        pool: &'a TargetPool,
    ) -> impl Fn(&CardInfo) -> bool + 'a {
        let waiver = V7DrawWaiver::new(managers);
        move |card| waives_hand_limit(card) || waiver.waives_card(managers, pool, card)
    }

    fn skill_ignores_limit(
        &self,
        managers: &BattleManagers,
        owner_uid: i64,
        skill_id: i32,
        is_ultimate: bool,
    ) -> bool {
        managers
            .buff
            .active_features(&managers.hp)
            .iter()
            .any(|feature| {
                feature.owner_uid == owner_uid
                    && (card_ignores_limit(feature, skill_id)
                        || (is_ultimate && is_kind(feature, BuffActKind::EntityExSkillNotCalSize)))
            })
    }

    pub fn special_team_cards(
        &self,
        pool: &TargetPool,
        managers: &BattleManagers,
        before_hand: &[CardInfo],
    ) -> Vec<CardInfo> {
        pool.attacker_main
            .iter()
            .filter(|entity| managers.hp.current(entity.uid) > 0)
            .filter_map(|entity| {
                let uid = entity.uid;
                let skill_id = entity.ex_skill;
                (self.ultimate_ready(managers, entity)
                    && !before_hand
                        .iter()
                        .any(|card| self.is_dealt_ultimate(managers, card, entity))
                    && self.ultimate_ignores_limit(managers, uid, skill_id))
                .then(|| crate::engine::manager::card::pool::card_for_target(entity, skill_id))
                .flatten()
            })
            .collect()
    }
}

struct V7DrawWaiver {
    features: Vec<ActiveBuffFeature>,
}

impl V7DrawWaiver {
    fn new(managers: &BattleManagers) -> Self {
        use crate::engine::skill::buff_act::registry;

        let features = if managers.fight_version() == FightVersion::V7 {
            managers
                .buff
                .active_features_where(&managers.hp, |opcode, name, _| {
                    matches!(
                        opcode.and_then(|opcode| registry::kind(opcode, name)),
                        Some(BuffActKind::CardNotCalSize | BuffActKind::EntityExSkillNotCalSize)
                    )
                })
        } else {
            Vec::new()
        };
        Self { features }
    }

    fn waives_card(&self, managers: &BattleManagers, pool: &TargetPool, card: &CardInfo) -> bool {
        card.uid
            .zip(card.skill_id)
            .is_some_and(|(owner_uid, skill_id)| {
                self.features.iter().any(|feature| {
                    Self::feature_waives(managers, pool, feature, owner_uid, skill_id, card)
                })
            })
    }

    fn feature_waives(
        managers: &BattleManagers,
        pool: &TargetPool,
        feature: &ActiveBuffFeature,
        owner_uid: i64,
        skill_id: i32,
        card: &CardInfo,
    ) -> bool {
        feature.owner_uid == owner_uid
            && (card_ignores_limit(feature, skill_id)
                || (is_kind(feature, BuffActKind::EntityExSkillNotCalSize)
                    && pool
                        .entity(owner_uid)
                        .is_some_and(|entity| CardMechanic.is_ultimate(managers, card, entity))))
    }
}

fn card_ignores_limit(feature: &ActiveBuffFeature, skill_id: i32) -> bool {
    is_kind(feature, BuffActKind::CardNotCalSize)
        && feature.values.iter().skip(1).any(|id| *id == skill_id)
}

#[cfg(test)]
mod tests;
