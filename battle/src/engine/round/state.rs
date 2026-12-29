use std::collections::VecDeque;

use sonettobuf::{CardInfo, Fight, FightHeroSpAttributeInfo, FightRound};

use crate::engine::{
    manager::BattleManagers,
    mechanic::extra_round::ExtraRoundGrant,
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::add_action_point,
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool},
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundCardSnapshotPolicy {
    All,
    CurrentOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ActionRound {
    Standard,
    AlliedExtra(ExtraRoundGrant),
}

#[derive(Debug, Clone, Default)]
pub struct RoundState {
    pub act_point: i32,
    pub move_num: i32,
    pub is_finish: bool,
    pub cur_round: i32,
    pub hero_sp_attributes: Vec<FightHeroSpAttributeInfo>,
    pub last_change_hero_uid: Option<i64>,
    pub(crate) extra_rounds: VecDeque<ExtraRoundGrant>,
    pub(crate) cur_extra_round_flag: i32,
    pub(crate) defender_starts: i32,
}

impl RoundState {
    pub(crate) fn start(fight: &Fight) -> Self {
        Self {
            act_point: attacker_main_count(fight),
            move_num: 0,
            is_finish: fight.is_finish.unwrap_or(false),
            cur_round: fight.cur_round.unwrap_or(1),
            last_change_hero_uid: fight.last_change_hero_uid,
            ..Default::default()
        }
    }

    pub(crate) fn grant_extra_round(&mut self, grant: ExtraRoundGrant) {
        self.extra_rounds.push_back(grant);
    }

    pub(crate) fn record_extra_round_flag_increment(&mut self) {
        self.cur_extra_round_flag = self.cur_extra_round_flag.saturating_add(1);
    }

    pub(crate) fn take_extra_round_flag_clear(&mut self) -> Option<i32> {
        let current = std::mem::take(&mut self.cur_extra_round_flag);
        (current > 0).then_some(-current)
    }

    pub(crate) fn next_round_number(&self) -> i32 {
        if self.extra_rounds.is_empty() {
            self.cur_round.saturating_add(1)
        } else {
            self.cur_round
        }
    }

    pub(crate) fn begin_round(&mut self) -> ActionRound {
        self.cur_round = self.next_round_number();
        self.extra_rounds
            .pop_front()
            .map_or(ActionRound::Standard, ActionRound::AlliedExtra)
    }

    pub(crate) fn start_defender_round(&mut self) -> i32 {
        self.defender_starts = self.defender_starts.saturating_add(1);
        self.defender_starts
    }
}

pub fn attacker_main_count(fight: &Fight) -> i32 {
    fight
        .attacker
        .as_ref()
        .map(|team| team.entitys.len() as i32)
        .unwrap_or(3)
}

pub fn next_action_points(
    fight: &Fight,
    pool: &TargetPool,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
) -> i32 {
    let alive_attackers = fight
        .attacker
        .as_ref()
        .map(|team| {
            team.entitys
                .iter()
                .filter(|entity| entity.uid.is_some_and(|uid| managers.hp.current(uid) > 0))
                .count() as i32
        })
        .unwrap_or(3);
    let buff_bonus = add_action_point::team_bonus(managers, 1);
    let rule_bonus =
        super::modifier::action_point_bonus(pool, managers, catalog, determinism, context);

    alive_attackers + buff_bonus + rule_bonus
}

pub fn next_round_shell(
    mut round: FightRound,
    card_snapshots: RoundCardSnapshotPolicy,
    current_hand: &[CardInfo],
    current_team_cards: &[CardInfo],
    phase_two_cards: Option<(&[CardInfo], &[CardInfo])>,
) -> FightRound {
    round.before_cards1 = if card_snapshots == RoundCardSnapshotPolicy::All {
        round_before_cards1(current_hand)
    } else {
        Vec::new()
    };
    round.team_a_cards1 = if card_snapshots == RoundCardSnapshotPolicy::All {
        round_field_cards(current_team_cards)
    } else {
        Vec::new()
    };
    let (before_cards2, team_a_cards2) = phase_two_cards.unwrap_or((&[], &[]));
    round.before_cards2 = before_cards2
        .iter()
        .filter(|card| !card.temp_card.unwrap_or_default())
        .map(round_field_card)
        .collect();
    round.team_a_cards2 = round_field_cards(team_a_cards2);
    round
}

pub fn continuation_round_shell(
    fight: &Fight,
    state: &RoundState,
    ai_queue: &[CardInfo],
    power: i32,
) -> FightRound {
    let attacker = fight.attacker.as_ref();
    FightRound {
        act_point: Some(state.act_point),
        is_finish: Some(state.is_finish),
        move_num: Some(state.move_num),
        ai_use_cards: ai_queue.to_vec(),
        power: Some(power),
        skill_infos: attacker
            .map(|team| team.skill_infos.clone())
            .unwrap_or_default(),
        next_round_begin_step: Vec::new(),
        use_card_list: Vec::new(),
        cur_round: Some(state.cur_round),
        hero_sp_attributes: state.hero_sp_attributes.clone(),
        last_change_hero_uid: fight.last_change_hero_uid.or(state.last_change_hero_uid),
        ..Default::default()
    }
}

pub(super) fn round_field_cards(cards: &[CardInfo]) -> Vec<CardInfo> {
    cards.iter().map(round_field_card).collect()
}

fn round_before_cards1(cards: &[CardInfo]) -> Vec<CardInfo> {
    cards
        .iter()
        .filter(|card| !is_owner_bound_generic_temp(card))
        .map(round_field_card)
        .collect()
}

fn is_owner_bound_generic_temp(card: &CardInfo) -> bool {
    card.temp_card.unwrap_or_default()
        && card.uid.unwrap_or_default() != 0
        && card.card_type.unwrap_or_default() == 0
}

fn round_field_card(card: &CardInfo) -> CardInfo {
    CardInfo {
        energy: Some(0),
        ..card.clone()
    }
}

#[cfg(test)]
mod tests;
