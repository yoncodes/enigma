use crate::engine::fight::rules::Side;
use crate::engine::fight::versions::FightVersion;
use std::{cmp::Reverse, collections::HashSet, fmt};

use sonettobuf::{
    AutoRoundReply, AutoRoundRequest, BeginRoundOper, CardInfo, Fight, FightDeviceOper,
};

use crate::engine::{
    diagnostics::{self, TraceArea},
    manager::{
        BattleManagers,
        card::{
            CARD_PLAY_ORIGIN, CardCommand, CardManager, CardOpType, CardPlay, CardUseUniversal,
            EnchantedType, deck::has_enchant_type,
        },
        eureka::PowerType,
    },
    round::{command::RoundCommand, state::RoundState},
    runtime::{determinism::RoundDeterminism, schedule::card_skill_is_blocked},
    skill::{
        action::SkillRequest,
        buff_act::butterfly_record_skill,
        effect::SkillEffectCatalog,
        target::{CardSelectionResolver, TargetContext, TargetPool},
    },
};

pub(crate) mod ally_aim;
mod conduit;
mod defense_setup;
mod delegated_ultimate;
mod dynamo_opening;
pub(crate) mod observed_card;
mod pursuit;
mod queue_setup;
mod sovereign;
mod tuning;
mod vulnerability_setup;

pub(crate) enum AutoBattleError {
    InvalidChoice,
    UnappliedCardObservation,
    MissingSkill(i32),
    ConduitEnergy(conduit::CardEnergyError),
}

impl fmt::Debug for AutoBattleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChoice => f.write_str("InvalidChoice"),
            Self::UnappliedCardObservation => f.write_str("UnappliedCardObservation"),
            Self::MissingSkill(id) => f.debug_tuple("MissingSkill").field(id).finish(),
            Self::ConduitEnergy(error) => f.debug_tuple("ConduitEnergy").field(error).finish(),
        }
    }
}

const HEAL_BELOW_HP_PERCENT: i64 = 80;
const URGENT_HEAL_BELOW_HP_PERCENT: i64 = 60;

#[derive(Debug, Clone)]
struct Candidate {
    card_index: usize,
    source_uid: i64,
    lineup_position: i32,
    skill_id: i32,
    target_uid: i64,
    normal_ap: i32,
    chosen_skill_id: Option<i32>,
    free: bool,
    ultimate: bool,
    fractal_attack: bool,
    sovereign_charge: bool,
    sovereign_vision: bool,
    conduit_priority: conduit::Priority,
    opening_skill_two: bool,
    first_for_owner: bool,
    defense_setup: bool,
    support: Support,
    strength: Option<(i32, i32)>,
}

enum CardPick {
    Regular(Candidate),
    Observed(Candidate),
    DelegatedUltimate(delegated_ultimate::Pick),
}

#[derive(Clone, Copy)]
pub(crate) struct RoundSnapshot<'a> {
    pub(crate) fight: &'a Fight,
    pub(crate) managers: &'a BattleManagers,
    pub(crate) catalog: &'a SkillEffectCatalog,
    pub(crate) round_state: &'a RoundState,
    pub(crate) determinism: &'a RoundDeterminism,
    pub(crate) ally_aims: &'a [ally_aim::ObservedAllyAim],
    pub(crate) card_pick: Option<&'a observed_card::ObservedCardPick>,
}

struct CardPlan {
    opers: Vec<BeginRoundOper>,
}

struct CardQueue {
    cards: CardManager,
    normal_ap: i32,
    played_owners: HashSet<i64>,
}

#[derive(Clone, Copy)]
struct CandidateContext<'a> {
    managers: &'a BattleManagers,
    pool: &'a TargetPool,
    catalog: &'a SkillEffectCatalog,
    determinism: &'a RoundDeterminism,
}

struct QueuePolicy<'a> {
    opening: bool,
    opening_after_setup: bool,
    queue_setup: bool,
    dynamo_opening: &'a mut dynamo_opening::Order,
    vision_order: Option<&'a sovereign::vision::Order>,
    card_pick: Option<&'a observed_card::ObservedCardPick>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Support {
    Unneeded,
    None,
    Needed,
    Urgent,
}

pub(crate) fn plan(
    request: &AutoRoundRequest,
    snapshot: RoundSnapshot<'_>,
    devices_opers: Vec<FightDeviceOper>,
    redealt: bool,
) -> Result<AutoRoundReply, AutoBattleError> {
    let RoundSnapshot {
        fight,
        managers,
        catalog,
        round_state,
        determinism,
        ..
    } = snapshot;
    // Every card resolves before any skill runs, so indices, AP and readiness use round-start state.
    let pool = TargetPool::from_fight_with_catalog(managers.catalog(), fight);
    let preferred_target = request
        .to_id
        .filter(|uid| pool.entity(*uid).is_some())
        .or_else(|| {
            let model_id = managers
                .catalog()
                .battle_win_target_model(fight.battle_id?)?;
            pool.entities()
                .find(|entity| {
                    entity.model_id == model_id && Side::Defender.is(pool.team_type(entity.uid))
                })
                .map(|entity| entity.uid)
        });
    let mut missing_roots: Vec<i32> = managers
        .card
        .visible_cards()
        .filter_map(|card| card.skill_id)
        .filter(|skill_id| *skill_id > 0)
        .chain(
            managers
                .card
                .visible_cards()
                .flat_map(|card| card_choice_options(card, managers)),
        )
        .collect::<HashSet<_>>()
        .into_iter()
        .filter(|skill_id| catalog.get(*skill_id).is_none())
        .collect();
    missing_roots.sort_unstable();
    if let Some(skill_id) = missing_roots.first().copied() {
        return Err(AutoBattleError::MissingSkill(skill_id));
    }
    let context = crate::engine::skill::target::TargetContext {
        battle_id: fight.battle_id.unwrap_or_default(),
        current_round: round_state.cur_round,
        ..Default::default()
    };
    let live_pool = pool.runtime_view(managers);
    if let Some(cloth_skill) = pursuit::recommend(
        managers,
        &live_pool,
        catalog,
        context,
        preferred_target,
        request.opers.is_empty() && !redealt,
    ) {
        if snapshot.card_pick.is_some() {
            return Err(AutoBattleError::UnappliedCardObservation);
        }
        return Ok(AutoRoundReply {
            opers: Vec::new(),
            to_id: request.to_id.or(preferred_target),
            cloth_skill: Some(cloth_skill),
            devices_opers: Vec::new(),
        });
    }
    let mut devices = devices_opers;
    conduit::select_groups(managers, &pool, catalog, determinism, context, &mut devices);
    if request.opers.is_empty()
        && !redealt
        && let Some(team) = fight.attacker.as_ref()
        && let Some(skill) =
            tuning::recommend(team, managers.player.power(), &pool, managers, catalog)
    {
        if snapshot.card_pick.is_some() {
            return Err(AutoBattleError::UnappliedCardObservation);
        }
        return Ok(reply(request, Vec::new(), devices, skill));
    }
    let card_plan = match plan_cards(request, snapshot, &pool, preferred_target, &devices)? {
        Some(plan) => plan,
        None if snapshot.card_pick.is_some() => {
            return Err(AutoBattleError::UnappliedCardObservation);
        }
        None => CardPlan { opers: Vec::new() },
    };
    Ok(reply(request, card_plan.opers, devices, 0))
}

fn plan_cards(
    request: &AutoRoundRequest,
    snapshot: RoundSnapshot<'_>,
    pool: &TargetPool,
    preferred_target: Option<i64>,
    planned_devices: &[FightDeviceOper],
) -> Result<Option<CardPlan>, AutoBattleError> {
    let RoundSnapshot {
        fight,
        managers,
        catalog,
        round_state,
        determinism,
        ally_aims,
        mut card_pick,
    } = snapshot;
    let cards = managers.card.clone();
    let mut choice_determinism = determinism.clone();
    let mut aim_determinism = determinism.clone();
    let mut queue = CardQueue {
        cards,
        normal_ap: round_state.act_point.max(0),
        played_owners: HashSet::new(),
    };
    let live_pool = pool.runtime_view(managers);
    let ordinary_hand = planned_devices.is_empty()
        && fight.attacker.as_ref().is_some_and(|team| {
            team.device_area
                .as_ref()
                .is_none_or(|area| area.devices.is_empty() && area.powers.is_empty())
        });
    let preparation_aim = !request.opers.is_empty()
        && ordinary_hand
        && dynamo_opening::opens(fight)
        && dynamo_opening::has_channel(
            &queue.cards,
            managers,
            &live_pool,
            catalog,
            queue.normal_ap,
        );
    let prefix = apply_prefix(
        &mut queue,
        &request.opers,
        managers,
        catalog,
        &live_pool,
        determinism,
        preparation_aim,
    );
    if !matches!(prefix, Ok(true)) {
        conduit::demand::unavailable(round_state.cur_round, planned_devices, "prefix rejected");
        return prefix.map(|_| None);
    }
    let ordinary_queue = request.opers.is_empty() && ordinary_hand;
    let basic_opening = fight.cur_round == Some(1)
        && ordinary_queue
        && queue.cards.visible_cards().all(|card| {
            !card.temp_card.unwrap_or_default()
                && card_choice_options(card, managers).is_empty()
                && card_identity(card, None).is_some_and(|(uid, skill_id)| {
                    matches!(live_pool.skill_slot(managers, uid, skill_id), 1 | 2)
                })
        });
    let mut dynamo_opening = dynamo_opening::Order::new(fight, ordinary_queue);
    let selected_power_types = conduit::selected_power_types(managers, planned_devices);
    let mut opers = assist_boss_operation(
        fight,
        managers,
        &live_pool,
        catalog,
        determinism,
        preferred_target,
        &request.opers,
    )
    .into_iter()
    .collect::<Vec<_>>();
    let queue_setup = ordinary_queue;
    let mut vision_order =
        (queue_setup && opers.is_empty()).then(sovereign::vision::Order::default);
    let mut opening_setup = basic_opening
        && opers.is_empty()
        && queue
            .cards
            .visible_cards()
            .all(|card| card.energy.unwrap_or_default() == 0);
    let mut reported_unsupported = HashSet::new();
    let context = CandidateContext {
        managers,
        pool: &live_pool,
        catalog,
        determinism,
    };
    let trace = diagnostics::enabled(TraceArea::Auto);
    if trace {
        eprintln!(
            "auto plan round={} action_clock={}",
            fight.cur_round.unwrap_or(1),
            round_state.cur_round
        );
    }
    loop {
        let choices = queue
            .cards
            .visible_cards()
            .map(|card| {
                queue
                    .cards
                    .can_use_card(card)
                    .then(|| random_card_choice(card, managers, &mut choice_determinism))
                    .flatten()
            })
            .collect::<Vec<_>>();
        let Some(pick) = best_candidate(
            &queue,
            &choices,
            preferred_target,
            context,
            &selected_power_types,
            &mut reported_unsupported,
            QueuePolicy {
                opening: basic_opening && opers.is_empty(),
                opening_after_setup: opening_setup && !opers.is_empty(),
                queue_setup,
                dynamo_opening: &mut dynamo_opening,
                vision_order: vision_order.as_ref(),
                card_pick: card_pick.filter(|pick| {
                    request.opers.is_empty()
                        && planned_devices.is_empty()
                        && pick.follows(&opers, &queue.cards)
                }),
            },
        )?
        else {
            break;
        };
        let (candidate, observed) = match pick {
            CardPick::Regular(candidate) => (candidate, false),
            CardPick::Observed(candidate) => (candidate, true),
            CardPick::DelegatedUltimate(pick) => {
                let operation = play_operation(pick.card_index, pick.target_uid, None, None);
                let play = CardPlay {
                    origin: CARD_PLAY_ORIGIN,
                    hand_index: pick.card_index,
                    target_uid: Some(pick.target_uid),
                    chosen_skill_id: None,
                    choice: None,
                    recorded_skill: None,
                };
                if !play_card(&mut queue.cards, play) {
                    break;
                }
                opening_setup = false;
                opers.push(operation);
                continue;
            }
        };
        let recorded_skill = butterfly_record_skill::auto_record(
            managers,
            catalog,
            queue.cards.hand(),
            SkillRequest {
                source_uid: candidate.source_uid,
                skill_id: candidate.skill_id,
            },
        );
        let target_uid = ally_aim::pick(
            &candidate,
            context,
            preferred_target,
            opers.len(),
            ally_aims,
            &mut aim_determinism,
        )
        .unwrap_or(candidate.target_uid);
        let play = CardPlay {
            origin: CARD_PLAY_ORIGIN,
            hand_index: candidate.card_index,
            target_uid: Some(target_uid),
            chosen_skill_id: candidate.chosen_skill_id,
            choice: None,
            recorded_skill,
        };
        let operation = play_operation(
            candidate.card_index,
            target_uid,
            candidate.chosen_skill_id,
            recorded_skill,
        );
        if !play_card(&mut queue.cards, play) {
            break;
        }
        if observed {
            card_pick = None;
        }
        if let Some(order) = &mut vision_order {
            order.record(&candidate);
        }
        opening_setup &= candidate.normal_ap > 0
            && candidate.strength.is_some_and(|(rate, _)| rate == 0)
            && candidate.support != Support::Unneeded
            && catalog.effect_tag(candidate.skill_id)
                == crate::engine::skill::effect::catalog::SkillEffectTag::Buff as i32;
        queue.normal_ap = queue.normal_ap.saturating_sub(candidate.normal_ap);
        if candidate.normal_ap > 0 {
            queue.played_owners.insert(candidate.source_uid);
        }
        opers.push(operation);
    }
    if card_pick.is_some() {
        return Err(AutoBattleError::UnappliedCardObservation);
    }
    conduit::demand::trace(
        managers,
        &live_pool,
        catalog,
        determinism,
        TargetContext {
            battle_id: fight.battle_id.unwrap_or_default(),
            current_round: round_state.cur_round,
            ..Default::default()
        },
        conduit::demand::PlannedOperations {
            devices: planned_devices,
            prefix: &request.opers,
            played: queue.cards.played(),
        },
    );
    if trace {
        eprintln!("auto planned operations={opers:?}");
    }
    Ok(Some(CardPlan { opers }))
}

fn card_choice_options(card: &CardInfo, managers: &BattleManagers) -> Vec<i32> {
    card.skill_id
        .map(|skill_id| managers.catalog().card_choice_skills(skill_id))
        .unwrap_or_default()
}

// Cards with a `fight_card_choice` row get one of their options at random.
fn random_card_choice(
    card: &CardInfo,
    managers: &BattleManagers,
    determinism: &mut RoundDeterminism,
) -> Option<i32> {
    let options = card_choice_options(card, managers);
    options
        .get(determinism.card_random_index(options.len())?)
        .copied()
}
fn reply(
    request: &AutoRoundRequest,
    opers: Vec<BeginRoundOper>,
    devices_opers: Vec<FightDeviceOper>,
    cloth_skill: i32,
) -> AutoRoundReply {
    AutoRoundReply {
        opers,
        to_id: request.to_id,
        cloth_skill: Some(sonettobuf::ClothSkillInfo {
            skill_id: Some(cloth_skill),
            from_id: Some(0),
            to_id: Some(0),
            r#type: Some(0),
        }),
        devices_opers,
    }
}

fn assist_boss_operation(
    fight: &Fight,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
    preferred_target: Option<i64>,
    prefix: &[BeginRoundOper],
) -> Option<BeginRoundOper> {
    let team = fight.attacker.as_ref()?;
    let source_uid = team.assist_boss.as_ref()?.uid?;
    let info = managers
        .assist_cooldown
        .info()
        .or(team.assist_boss_info.as_ref())?;
    let used = prefix
        .iter()
        .filter_map(RoundCommand::from_oper)
        .filter(|command| matches!(command, RoundCommand::UseAssistBoss { .. }))
        .count() as i32;
    let available = if managers.fight_version() == FightVersion::V7 {
        managers.assist_cooldown.can_queue(used > 0)
    } else {
        info.curr_cd.unwrap_or_default() <= 0
    };
    if !available {
        return None;
    }
    if info
        .round_use_limit
        .is_some_and(|limit| limit > 0 && used >= limit)
    {
        return None;
    }
    let power = managers
        .eureka
        .get(source_uid, PowerType::AssistBoss.id())
        .current;
    info.skills.iter().find_map(|skill| {
        let skill_id = skill.skill_id.filter(|skill_id| *skill_id > 0)?;
        let cost = skill.need_power.unwrap_or_default().max(0);
        if power < cost
            || skill.power_low.is_some_and(|low| power < low)
            || skill.power_high.is_some_and(|high| power > high)
            || catalog.get(skill_id).is_none()
            || !catalog.issues(skill_id).is_empty()
            || card_skill_is_blocked(managers, catalog, source_uid, skill_id)
        {
            return None;
        }
        let targets = target_options(
            source_uid,
            skill_id,
            preferred_target,
            managers,
            pool,
            catalog,
            determinism,
        );
        let buffs = certain_buffs(skill_id, catalog);
        let target_uid = choose_target(
            targets,
            skill_id,
            preferred_target,
            &buffs,
            managers,
            pool,
            catalog,
        )?;
        Some(BeginRoundOper {
            oper_type: Some(CardOpType::AssistBoss.id()),
            param1: Some(skill_id),
            to_id: Some(target_uid),
            ..Default::default()
        })
    })
}

fn play_operation(
    card_index: usize,
    target_uid: i64,
    chosen_skill_id: Option<i32>,
    recorded_skill: Option<SkillRequest>,
) -> BeginRoundOper {
    BeginRoundOper {
        oper_type: Some(CardOpType::PlayCard.id()),
        param1: Some(card_index as i32 + 1),
        to_id: Some(target_uid),
        param3: chosen_skill_id,
        card_param1: recorded_skill
            .map(|recorded| format!("{}#{}", recorded.skill_id, recorded.source_uid)),
        ..Default::default()
    }
}

fn play_card(cards: &mut CardManager, play: CardPlay) -> bool {
    cards.execute_command(CardCommand::Play(play)).is_ok()
        && cards
            .execute_command(CardCommand::ComposeAdjacent {
                origin: CARD_PLAY_ORIGIN,
            })
            .is_ok()
}

fn apply_prefix(
    queue: &mut CardQueue,
    opers: &[BeginRoundOper],
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
    pool: &TargetPool,
    determinism: &RoundDeterminism,
    preparation_aim: bool,
) -> Result<bool, AutoBattleError> {
    let CardQueue {
        cards,
        normal_ap,
        played_owners,
    } = queue;
    let mut assist_queued = false;
    for oper in opers {
        let Some(command) = RoundCommand::from_oper(oper) else {
            return Ok(false);
        };
        if matches!(command, RoundCommand::UseAssistBoss { .. }) {
            if !managers.assist_cooldown.can_queue(assist_queued) {
                return Ok(false);
            }
            assist_queued = true;
            continue;
        }
        let mut played = None;
        let (card_command, ap_cost) = match command {
            RoundCommand::MoveCard {
                from_index,
                to_index,
            } => (
                CardCommand::Move {
                    origin: CARD_PLAY_ORIGIN,
                    from_index,
                    to_index,
                },
                1,
            ),
            RoundCommand::UseUniversal {
                universal_index,
                target_index,
            } => (
                CardCommand::UseUniversal(CardUseUniversal {
                    origin: CARD_PLAY_ORIGIN,
                    universal_index,
                    target_index,
                }),
                0,
            ),
            RoundCommand::DissolveCard { card_index } => (
                CardCommand::Dissolve {
                    origin: CARD_PLAY_ORIGIN,
                    card_index,
                },
                0,
            ),
            RoundCommand::UseAssistBoss { .. } => unreachable!("handled before card commands"),
            RoundCommand::PlayCard {
                card_index,
                target_uid,
                chosen_skill_id,
                recorded_skill,
            } => {
                let Some(card) = cards.visible_card(card_index) else {
                    return Ok(false);
                };
                let identity = card_identity(card, chosen_skill_id).or_else(|| {
                    delegated_ultimate::skill(card, catalog)
                        .map(|skill| (crate::engine::fight::rules::ATTACKER_SIDE_UID, skill))
                });
                let Some((source_uid, skill_id)) = identity else {
                    return Ok(false);
                };
                CardPlay::check_choice(card, chosen_skill_id, managers.catalog())
                    .map_err(|_| AutoBattleError::InvalidChoice)?;
                if catalog.get(skill_id).is_none() {
                    return Err(AutoBattleError::MissingSkill(skill_id));
                }
                let setup_aim = preparation_aim
                    && dynamo_opening::allows_aim(
                        card, skill_id, target_uid, pool, managers, catalog,
                    );
                let legal_target = setup_aim
                    || legal_target(
                        source_uid,
                        skill_id,
                        target_uid,
                        managers,
                        pool,
                        catalog,
                        determinism,
                    );
                if card_skill_is_blocked(managers, catalog, source_uid, skill_id) || !legal_target {
                    return Ok(false);
                }
                let ap_cost = action_point_cost(card, source_uid, skill_id, managers, catalog);
                let play = CardPlay {
                    origin: CARD_PLAY_ORIGIN,
                    hand_index: card_index,
                    target_uid,
                    chosen_skill_id,
                    choice: None,
                    recorded_skill,
                };
                played = Some(source_uid);
                (CardCommand::Play(play), ap_cost)
            }
        };
        if ap_cost > *normal_ap || cards.execute_command(card_command).is_err() {
            return Ok(false);
        }
        *normal_ap = normal_ap.saturating_sub(ap_cost);
        if cards
            .execute_command(CardCommand::ComposeAdjacent {
                origin: CARD_PLAY_ORIGIN,
            })
            .is_err()
        {
            return Ok(false);
        }
        if let Some(source_uid) = played
            && ap_cost > 0
        {
            played_owners.insert(source_uid);
        }
    }
    Ok(true)
}

fn best_candidate(
    queue: &CardQueue,
    choices: &[Option<i32>],
    preferred_target: Option<i64>,
    context: CandidateContext<'_>,
    selected_power_types: &HashSet<(i32, i32)>,
    reported_unsupported: &mut HashSet<i32>,
    policy: QueuePolicy<'_>,
) -> Result<Option<CardPick>, AutoBattleError> {
    let CandidateContext {
        managers,
        pool,
        catalog,
        determinism,
    } = context;
    let QueuePolicy {
        opening,
        opening_after_setup,
        queue_setup,
        dynamo_opening,
        vision_order,
        card_pick,
    } = policy;
    let cards = &queue.cards;
    let candidates = cards
        .visible_cards()
        .enumerate()
        .filter_map(|(card_index, card)| {
            if !cards.can_use_card(card) {
                return None;
            }
            let chosen_skill_id = choices.get(card_index).copied().flatten();
            let (source_uid, skill_id) = card_identity(card, chosen_skill_id)?;
            let normal_ap_cost = action_point_cost(card, source_uid, skill_id, managers, catalog);
            if normal_ap_cost > queue.normal_ap {
                return None;
            }
            let issues = catalog.issues(skill_id);
            if catalog.get(skill_id).is_none() || !issues.is_empty() {
                if reported_unsupported.insert(skill_id) {
                    tracing::warn!(skill_id, ?issues, "auto-battle skipped unsupported skill");
                }
                return None;
            }
            if card_skill_is_blocked(managers, catalog, source_uid, skill_id) {
                return None;
            }
            let source = pool.entity(source_uid)?;
            let temporary = card.temp_card.unwrap_or_default();
            let device = crate::engine::mechanic::card::CardMechanic.is_device_card(managers, card);
            // Stage-rule temporary cards are left for the player.
            if temporary
                && card.hero_id != Some(source.model_id)
                && managers.catalog().skill_hero_id(skill_id) != Some(source.model_id)
                && !device
            {
                return None;
            }
            let ultimate = crate::engine::mechanic::card::CardMechanic
                .is_ultimate_skill(managers, skill_id, source);
            if ultimate
                && !crate::engine::mechanic::card::CardMechanic
                    .ultimate_skill_ready(managers, source, skill_id)
            {
                return None;
            }
            let targets = target_options(
                source_uid,
                skill_id,
                preferred_target,
                managers,
                pool,
                catalog,
                determinism,
            );
            let buffs = certain_buffs(skill_id, catalog);
            let effect_tag = catalog.effect_tag(skill_id);
            let energy = match conduit::card_energy(
                cards,
                managers,
                pool,
                catalog,
                SkillRequest {
                    source_uid,
                    skill_id,
                },
                temporary,
                selected_power_types,
            ) {
                Ok(energy) => energy,
                Err(error) => return Some(Err(AutoBattleError::ConduitEnergy(error))),
            };
            if energy.is_some_and(|energy| !energy.selectable()) {
                return None;
            }
            // An enemy's debuff may come from a passive, so debuff cards never count as redundant.
            let may_be_redundant = !catalog.is_attack(skill_id)
                && effect_tag
                    != crate::engine::skill::effect::catalog::SkillEffectTag::Debuff as i32;
            let setup = effect_tag
                == crate::engine::skill::effect::catalog::SkillEffectTag::CounterSpell as i32
                || catalog.get(skill_id).is_some_and(|effect| {
                    effect.slots.iter().any(|slot| {
                        slot.behavior.spec.kind
                            == crate::engine::skill::behavior::classify::BehaviorKind::AverageLife
                    })
                });
            let support = support_need(
                effect_tag == crate::engine::skill::effect::catalog::SkillEffectTag::Heal as i32,
                setup,
                if may_be_redundant { &buffs } else { &[] },
                &targets,
                managers,
                pool,
            );
            let damage_rate = catalog.damage_rate(skill_id);
            let first_for_owner = energy.is_none()
                && !queue.played_owners.contains(&source_uid)
                && support != Support::Unneeded;
            let defense_setup = opening_after_setup
                && first_for_owner
                && normal_ap_cost > 0
                && !ultimate
                && damage_rate == 0
                && effect_tag
                    == crate::engine::skill::effect::catalog::SkillEffectTag::Debuff as i32
                && defense_setup::available(
                    catalog.logic_target(skill_id),
                    &targets,
                    &buffs,
                    managers,
                );
            let live_preferred_target = catalog
                .is_attack(skill_id)
                .then(|| {
                    target_options(
                        source_uid,
                        skill_id,
                        preferred_target,
                        managers,
                        pool,
                        catalog,
                        determinism,
                    )
                })
                .and_then(|targets| preferred_target.filter(|uid| targets.contains(uid)));
            let resolved_target_uid = live_preferred_target.or_else(|| {
                choose_target(
                    targets,
                    skill_id,
                    preferred_target,
                    &buffs,
                    managers,
                    pool,
                    catalog,
                )
            })?;
            let target_uid = energy
                .is_some()
                .then(|| {
                    card_selection_target_options(
                        source_uid,
                        skill_id,
                        preferred_target,
                        managers,
                        pool,
                        catalog,
                        determinism,
                    )
                    .into_iter()
                    .min_by_key(|uid| {
                        let target = pool.entity(*uid);
                        (
                            preferred_target != Some(*uid),
                            target.map(|target| target.current_hp).unwrap_or(i32::MAX),
                            target.map(|target| target.position).unwrap_or(i32::MAX),
                            *uid,
                        )
                    })
                })
                .flatten()
                .or_else(|| {
                    if energy.is_some() || device {
                        return None;
                    }
                    CardSelectionResolver::source_aim(
                        catalog,
                        skill_id,
                        source_uid,
                        pool,
                        preferred_target,
                        managers,
                    )
                })
                .unwrap_or(resolved_target_uid);
            Some(Ok(Candidate {
                card_index,
                source_uid,
                lineup_position: source.position,
                skill_id,
                target_uid,
                normal_ap: normal_ap_cost,
                chosen_skill_id,
                free: normal_ap_cost == 0,
                ultimate,
                fractal_attack: temporary
                    && !ultimate
                    && !device
                    && damage_rate > 0
                    && has_enchant_type(card, EnchantedType::Lorenz),
                sovereign_charge: sovereign::is_charge(card, skill_id, catalog),
                sovereign_vision: vision_order.is_some()
                    && normal_ap_cost == 0
                    && sovereign::vision::is_vision(card, source_uid, skill_id, managers, catalog),
                conduit_priority: conduit::Priority::new(
                    energy,
                    device,
                    temporary,
                    source.position,
                ),
                opening_skill_two: opening && pool.skill_slot(managers, source_uid, skill_id) == 2,
                first_for_owner,
                defense_setup,
                support,
                strength: (!ultimate && !device)
                    .then(|| (damage_rate, managers.catalog().card_skill_rank(card))),
            }))
        })
        .collect::<Result<Vec<Candidate>, AutoBattleError>>()?;
    let has_paid_ultimate = candidates
        .iter()
        .any(|candidate| candidate.ultimate && !candidate.free);
    let sovereign_order = sovereign::Order::new(&candidates);
    let precast = delegated_ultimate::pick(cards, context, preferred_target);
    let has_precast = precast.is_some();
    let sovereign_waits = |candidate: &Candidate| {
        has_precast
            && cards
                .visible_card(candidate.card_index)
                .is_some_and(CardManager::is_sovereign)
    };
    let rank = |candidate: &Candidate| {
        // Official auto casts ready ultimates left to right.
        let deferred_free = (has_paid_ultimate && candidate.fractal_attack)
            || sovereign_order.holds_charge(candidate)
            || vision_order.is_some_and(|order| order.waits_for_ultimate(candidate, &candidates));
        (
            !sovereign_waits(candidate),
            (
                candidate.free && !deferred_free,
                candidate.ultimate && !sovereign_order.holds_ultimate(candidate),
                candidate.support == Support::Urgent,
                candidate.conduit_priority,
                // Give every hero a card before any hero plays a second one when utility is equal.
                candidate.first_for_owner,
                candidate.support,
                candidate.opening_skill_two,
                candidate.strength,
                Reverse(candidate.lineup_position),
                Reverse(candidate.card_index),
                Reverse(candidate.source_uid),
                Reverse(candidate.skill_id),
            ),
        )
    };
    let best = candidates.iter().max_by_key(|candidate| rank(candidate));
    if diagnostics::enabled(TraceArea::Auto) {
        let pick_number = queue.cards.played().len() + 1;
        let rank_leader = best.map(|candidate| candidate.card_index + 1);
        eprintln!(
            "auto pick={pick_number} ap={} requested_aim={preferred_target:?} rank_leader={rank_leader:?}",
            queue.normal_ap
        );
        for candidate in &candidates {
            eprintln!(
                "auto pick={pick_number} hand_slot={} resource_kind={} resource={} rank={:?} {candidate:?}",
                candidate.card_index + 1,
                managers.ex_point.kind(candidate.source_uid),
                managers.ex_point.get(candidate.source_uid),
                rank(candidate)
            );
        }
    }
    if let Some(pick) = precast
        && best.is_none_or(|candidate| {
            sovereign_waits(candidate) || (!candidate.ultimate && !candidate.free)
        })
    {
        return Ok(Some(CardPick::DelegatedUltimate(pick)));
    }
    if let Some(preparation) = dynamo_opening.pick(&candidates, best, cards, catalog) {
        return Ok(Some(CardPick::Regular(dynamo_opening::aim(
            preparation,
            pool,
            preferred_target,
        ))));
    }
    if let Some(best) = best.filter(|candidate| {
        candidate.first_for_owner
            && !candidate.free
            && candidate.support == Support::None
            && candidate.strength.is_some_and(|(rate, _)| rate > 0)
    }) {
        if let Some(preparation) = candidates
            .iter()
            .filter(|candidate| candidate.defense_setup)
            .max_by_key(|candidate| rank(candidate))
            .or_else(|| {
                let equal_rank_paid = best.strength.is_some_and(|(_, rank)| rank == 1)
                    && cards.visible_card(best.card_index).is_some_and(|card| {
                        !card.temp_card.unwrap_or_default() && card.energy.unwrap_or_default() == 0
                    });
                if !queue_setup || !equal_rank_paid {
                    return None;
                }
                candidates
                    .iter()
                    .filter(|candidate| {
                        queue_setup::available(
                            candidate,
                            cards,
                            managers,
                            catalog,
                            pool,
                            determinism,
                        )
                    })
                    .max_by_key(|candidate| rank(candidate))
            })
            .or_else(|| {
                candidates
                    .iter()
                    .filter(|candidate| {
                        vulnerability_setup::precedes(candidate, best, queue, context)
                    })
                    .max_by_key(|candidate| rank(candidate))
            })
        {
            return Ok(Some(CardPick::Regular(preparation.clone())));
        }
        if let Some(observed) = card_pick.and_then(|pick| pick.select(best, &candidates, cards)) {
            return Ok(Some(CardPick::Observed(observed.clone())));
        }
        return Ok(Some(CardPick::Regular(best.clone())));
    }
    Ok(best.cloned().map(CardPick::Regular))
}

// Only unconditional `AddBuff` slots aimed at the card's own target count.
fn certain_buffs(skill_id: i32, catalog: &SkillEffectCatalog) -> Vec<i32> {
    catalog
        .get(skill_id)
        .into_iter()
        .flat_map(|effect| &effect.slots)
        .filter(|slot| {
            slot.behavior.spec.kind
                == crate::engine::skill::behavior::classify::BehaviorKind::AddBuff
                && (slot.target.code == 0 || slot.target.code == catalog.logic_target(skill_id))
                && slot.conditions.iter().all(|condition| {
                    matches!(
                        condition.kind,
                        crate::engine::skill::condition::parse::ParsedConditionKind::None(_)
                    )
                })
        })
        .filter_map(|slot| slot.behavior.args.first().copied())
        .collect()
}

fn support_need(
    heal: bool,
    setup: bool,
    buffs: &[i32],
    targets: &[i64],
    managers: &BattleManagers,
    pool: &TargetPool,
) -> Support {
    if heal {
        let lowest = targets
            .iter()
            .filter_map(|uid| pool.entity(*uid))
            .map(|target| i64::from(target.current_hp) * 100 / i64::from(target.max_hp.max(1)))
            .min();
        return match lowest {
            Some(percent) if percent < URGENT_HEAL_BELOW_HP_PERCENT => Support::Urgent,
            Some(percent) if percent < HEAL_BELOW_HP_PERCENT => Support::Needed,
            _ => Support::Unneeded,
        };
    }
    if !buffs.is_empty()
        && targets.iter().all(|uid| {
            buffs
                .iter()
                .all(|buff_id| buff_held(*uid, *buff_id, managers))
        })
    {
        Support::Unneeded
    } else if setup && !buffs.is_empty() {
        Support::Needed
    } else {
        Support::None
    }
}

// Shields stack, so they never count as held.
fn buff_held(uid: i64, buff_id: i32, managers: &BattleManagers) -> bool {
    !is_shield_buff(buff_id, managers)
        && managers
            .buff
            .buff_family_carrier_uid(uid, buff_id)
            .and_then(|buff_uid| managers.buff.snapshot(uid, buff_uid))
            .is_some_and(|buff| buff.duration.is_none_or(|duration| duration > 1))
}

fn is_shield_buff(buff_id: i32, managers: &BattleManagers) -> bool {
    use crate::engine::skill::buff_act::registry::{self, BuffActKind};
    managers
        .buff
        .definition_features(buff_id)
        .into_iter()
        .any(|feature| {
            feature
                .act_id()
                .and_then(|act_id| registry::find(act_id, &feature.act_type))
                .is_some_and(|definition| {
                    matches!(
                        definition.kind,
                        BuffActKind::Shield
                            | BuffActKind::ShieldByBuffLayer
                            | BuffActKind::TeamShareShield
                    )
                })
        })
}

fn card_identity(card: &CardInfo, chosen_skill_id: Option<i32>) -> Option<(i64, i32)> {
    let source_uid = card.uid?;
    let skill_id = chosen_skill_id.or(card.skill_id)?;
    (source_uid != 0 && skill_id > 0).then_some((source_uid, skill_id))
}

fn action_point_cost(
    card: &CardInfo,
    source_uid: i64,
    skill_id: i32,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
) -> i32 {
    i32::from(
        crate::engine::mechanic::card::CardMechanic
            .uses_action_point(card, source_uid, skill_id, managers, catalog),
    )
}

fn legal_target(
    source_uid: i64,
    skill_id: i32,
    requested_target: Option<i64>,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
) -> bool {
    let Some(target_uid) = requested_target else {
        return !card_selection_target_options(
            source_uid,
            skill_id,
            None,
            managers,
            pool,
            catalog,
            determinism,
        )
        .is_empty();
    };
    card_selection_target_options(
        source_uid,
        skill_id,
        Some(target_uid),
        managers,
        pool,
        catalog,
        determinism,
    )
    .contains(&target_uid)
}

fn choose_target(
    targets: Vec<i64>,
    skill_id: i32,
    preferred_target: Option<i64>,
    buffs: &[i32],
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
) -> Option<i64> {
    let attack = catalog.is_attack(skill_id);
    targets.into_iter().min_by_key(|target_uid| {
        let target = pool.entity(*target_uid);
        let preferred = preferred_target == Some(*target_uid);
        let already_buffed = buffs
            .iter()
            .any(|buff_id| buff_held(*target_uid, *buff_id, managers));
        let hp_priority = target
            .map(|target| {
                if attack {
                    target.current_hp as i64
                } else {
                    i64::from(target.current_hp) * 1_000 / i64::from(target.max_hp.max(1))
                }
            })
            .unwrap_or(i64::MAX);
        (
            !preferred,
            already_buffed,
            hp_priority,
            target.map(|target| target.position).unwrap_or(i32::MAX),
            *target_uid,
        )
    })
}

fn target_options(
    source_uid: i64,
    skill_id: i32,
    preferred_target: Option<i64>,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
) -> Vec<i64> {
    let request = catalog.logic_request(skill_id);
    let code = request.code;
    let attack = catalog.is_attack(skill_id);
    let context = TargetContext {
        runtime_target_uid: preferred_target.unwrap_or_default(),
        active_skill_id: skill_id,
        active_skill_source_uid: source_uid,
        active_skill_is_attack: attack,
        active_skill_rank: managers.catalog().skill_rank(skill_id),
        active_skill_type: managers.catalog().damage_target_count_kind(code),
        active_skill_effect_tag: catalog.effect_tag(skill_id),
        damage_target_count_kind: managers.catalog().damage_target_count_kind(code),
        ..Default::default()
    };
    crate::engine::skill::target::TargetResolver::resolve_primary_candidates(
        request,
        skill_id,
        source_uid,
        pool,
        determinism,
        Some(managers),
        context,
    )
}

fn card_selection_target_options(
    source_uid: i64,
    skill_id: i32,
    preferred_target: Option<i64>,
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &RoundDeterminism,
) -> Vec<i64> {
    let request = catalog.logic_request(skill_id);
    let code = request.code;
    CardSelectionResolver::candidates(
        request,
        SkillRequest {
            skill_id,
            source_uid,
        },
        pool,
        catalog,
        determinism,
        Some(managers),
        TargetContext {
            runtime_target_uid: preferred_target.unwrap_or_default(),
            active_skill_id: skill_id,
            active_skill_source_uid: source_uid,
            active_skill_is_attack: catalog.is_attack(skill_id),
            active_skill_rank: managers.catalog().skill_rank(skill_id),
            active_skill_type: managers.catalog().damage_target_count_kind(code),
            active_skill_effect_tag: catalog.effect_tag(skill_id),
            damage_target_count_kind: managers.catalog().damage_target_count_kind(code),
            ..Default::default()
        },
    )
}
