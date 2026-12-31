use battle::tooling::{
    moxie_down_resistance_attribute_id, opening_hand_size,
    replay::{
        ConfusedTargetChoice, CrystalReuseChoice, HandRankChoice, MoxieReductionResistanceChoice,
        ReplayBattle, RoundDeterminism, SkillTargetChoice,
    },
    scan::SkillEffectCatalog,
    ultimate_ignores_limit,
};
use sonettobuf::{CardInfo, Fight, FightRound, FightStep};

mod active_use_chance;
mod ai_hand;
mod bullet_chance;
mod catapult;
mod conduit_aim;
mod conduit_chance;
mod conduit_ex_point_rolls;
mod delegated_ultimate;
mod opening_buffs;
mod opening_direct_target;
mod opening_enchant;
mod periodic_origin_crit;
mod power_card_rank;
mod previous_card_repeat;
mod random_arsenal;
mod random_buff;
mod random_dispel;
mod random_grant_target;
mod random_position_shift;
mod refill_conversion;
mod ritual_echo;
mod round_end_ultimate;
mod scheduled_dot_crit;
mod shell_moxie;
mod shown_cast_rolls;
mod status_grant;

pub use ai_hand::{
    AiHandReplayPlan, solve as solve_ai_hand, solve_opening_only as solve_opening_ai_hand,
};

/// Imports observed random choices while leaving card construction and validation to the engine.
pub fn opening_determinism(
    game_data: &'static config::GameDB,
    fight: &Fight,
    round: &FightRound,
) -> Result<RoundDeterminism, String> {
    let mut determinism =
        RoundDeterminism::with_seed(fight.battle_id.unwrap_or_default().max(0) as u64);
    let catalog = SkillEffectCatalog::from_fight(game_data, fight);
    determinism.replace_random_buff_pools(
        random_buff::choices(&catalog, round)
            .into_iter()
            .chain(random_arsenal::choices(&catalog, round))
            .chain(random_dispel::choices(game_data, &catalog, round)),
    );
    determinism.replace_random_buff_copies(random_buff::copy_choices(&catalog, round));
    determinism.enqueue_hand_enchants(opening_enchant::choices(&catalog, round));
    determinism.enqueue_hand_card_choices(opening_enchant::remove_buff_to_enchant_choices(
        &catalog,
        &round.fight_step,
    ));
    let limit_fight = opening_buffs::before_deal(fight, round);
    if battle::tooling::replay::uses_current_round_setup(fight.version) {
        determinism.replace_condition_outcomes(conduit_ex_point_rolls::opening_outcomes(
            &catalog,
            &limit_fight,
            round,
        ));
        determinism.enqueue_skill_target_choices(
            random_grant_target::opening_choices(&catalog, round)
                .into_iter()
                .chain(random_grant_target::choices(&catalog, round)),
        );
    } else {
        determinism.enqueue_condition_random_choices(conduit_ex_point_rolls::opening_choices(
            &catalog, round,
        ));
    }
    determinism
        .enqueue_skill_target_choices(opening_direct_target::choices(&catalog, fight, round));
    determinism.enqueue_hand_rank_choices(opening_hand_rank_choices(game_data, fight, round));
    determinism.enqueue_hand_rank_choices(card_level_add_choices(round));
    determinism.replace_paid_card_ranks(power_card_rank::choices(&catalog, &round.fight_step));
    determinism.replace_card_energy_allocations(card_energy_allocations(round));
    determinism.replace_clue_positions(clue_positions(round));
    let (hidden, additional, indirect_heals) = crit_choices(game_data, round);
    for ((skill_id, source_uid), crit) in hidden {
        determinism.enqueue_hidden_crits(skill_id, source_uid, [crit]);
    }
    for ((skill_id, source_uid, target_uid), crit) in additional {
        determinism.enqueue_additional_crits(skill_id, source_uid, target_uid, [crit]);
    }
    determinism.enqueue_indirect_heal_crits(indirect_heals);
    let draws = round
        .team_a_cards1
        .iter()
        .filter(|card| !card.temp_card.unwrap_or_default())
        .cloned()
        .collect::<Vec<_>>();
    let ultimate_identities = fight
        .attacker
        .iter()
        .flat_map(|team| &team.entitys)
        .filter_map(|entity| Some((entity.uid?, entity.ex_skill?)))
        .collect::<std::collections::HashSet<_>>();
    let reserved_ultimate_slots = draws
        .iter()
        .filter(|card| {
            card.uid
                .zip(card.skill_id)
                .is_some_and(|identity| ultimate_identities.contains(&identity))
        })
        .try_fold(0, |count, card| {
            let ignores_limit = ultimate_ignores_limit(
                battle::catalog::BattleCatalog::new(game_data),
                &limit_fight,
                card.uid.unwrap_or_default(),
                card.skill_id.unwrap_or_default(),
            )?;
            Ok::<_, String>(count + usize::from(!ignores_limit))
        })
        .map_err(|error| format!("prepare opening hand for replay setup: {error}"))?;
    let normal_draws = draws
        .into_iter()
        .filter(|card| {
            !card
                .uid
                .zip(card.skill_id)
                .is_some_and(|identity| ultimate_identities.contains(&identity))
        })
        .collect::<Vec<CardInfo>>();
    let player_seed_len = opening_hand_size(fight).saturating_sub(reserved_ultimate_slots);

    if normal_draws.len() >= player_seed_len {
        determinism.enqueue_opening_seed(
            round.ai_use_cards.clone(),
            normal_draws.iter().take(player_seed_len).cloned().collect(),
            normal_draws,
            reserved_ultimate_slots,
        );
    }
    Ok(determinism)
}

pub fn seed_round_determinism(
    runtime: &mut ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
    earlier: &[FightRound],
) {
    // The deal after actions draws teamACards2; the round-start refill then draws teamACards1.
    runtime.seed_card_draws(captured_round_draws(round));
    runtime.seed_refill_conversion_choices(refill_conversion::choices(runtime, round));
    runtime.seed_crystal_cards(
        round
            .before_cards1
            .iter()
            .filter(|card| card.temp_card.unwrap_or_default())
            .cloned(),
    );
    if runtime.uses_current_round_setup() {
        runtime.seed_next_ai_cards(round.ai_use_cards.clone());
    }
    let harmonization =
        conduit_ex_point_rolls::round_start_outcomes(runtime, catalog, round, earlier);
    runtime.seed_condition_outcomes(harmonization);
    let bullet_rolls = bullet_chance::choices(runtime, catalog, round);
    runtime.seed_bullet_condition_rolls(bullet_rolls);
    if runtime.uses_current_round_setup() {
        let previous_card_repeats = previous_card_repeat::choices(runtime, catalog, round);
        runtime.seed_previous_card_repeat_rolls(previous_card_repeats);
    }
    let round_end_ultimates = round_end_ultimate::replay_choices(runtime, catalog, round);
    let active_use_rolls = active_use_chance::choices(runtime, catalog, round);
    runtime.seed_condition_random_choices(
        shown_cast_rolls::choices(catalog, round)
            .into_iter()
            .chain(round_end_ultimates)
            .chain(active_use_rolls),
    );
    runtime.seed_card_energy_allocations(card_energy_allocations(round));
    runtime.seed_clue_positions(clue_positions(round));
    seed_action_determinism(runtime, catalog, round);
    let position_shifts = random_position_shift::choices(catalog, earlier, round);
    if !position_shifts.is_empty() {
        runtime.seed_skill_targets(
            skill_target_choices(catalog, round)
                .into_iter()
                .chain(position_shifts),
        );
    }
}

pub fn seed_action_determinism(
    runtime: &mut ReplayBattle,
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) {
    runtime.seed_spellbox_draws(&round.team_a_cards2);
    runtime.seed_catapult_choices(catapult::choices(catalog, round));
    runtime.seed_random_buff_pools(
        random_buff::choices(catalog, round)
            .into_iter()
            .chain(random_arsenal::choices(catalog, round))
            .chain(random_dispel::choices(
                config::configs::get(),
                catalog,
                round,
            )),
    );
    runtime.seed_random_buff_copies(random_buff::copy_choices(catalog, round));
    runtime.seed_hand_rank_choices(
        card_level_add_choices(round)
            .into_iter()
            .chain(round_card_level_choices(catalog, round)),
    );
    runtime.seed_hand_card_choices(
        opening_enchant::remove_buff_to_enchant_choices(catalog, &round.fight_step)
            .into_iter()
            .chain(opening_enchant::remove_buff_to_enchant_choices(
                catalog,
                &round.next_round_begin_step,
            )),
    );
    runtime.seed_paid_card_ranks(power_card_rank::choices(
        catalog,
        &round.next_round_begin_step,
    ));
    runtime.seed_skill_targets(skill_target_choices(catalog, round));
    runtime.seed_confused_targets(confused_target_choices(round));
    runtime.seed_ultimate_repeat_targets(ritual_echo::choices(runtime, catalog, round));
    runtime.seed_status_grants(status_grant::choices(
        runtime,
        config::configs::get(),
        round,
    ));
    if runtime.uses_current_round_setup() {
        runtime.seed_conduit_aims(conduit_aim::choices(round));
        runtime.seed_conduit_condition_rolls(conduit_chance::choices(catalog, round));
    }
    runtime.seed_random_skills(random_skill_choices(catalog, round));
    runtime.seed_shell_moxie_choices(shell_moxie::choices(config::configs::get(), round));
    runtime.seed_crystal_reuse_choices(crystal_reuse_choices(catalog, round));
    runtime.seed_delegated_caster_choices(delegated_ultimate::choices(catalog, round));
    runtime.seed_moxie_reduction_resistance_choices(moxie_reduction_resistance_choices(
        catalog, round,
    ));
    let (hidden, additional, indirect_heals) = crit_choices(config::configs::get(), round);
    runtime.seed_crits(hidden, additional, indirect_heals);
    runtime
        .seed_periodic_origin_crits(periodic_origin_crit::choices(config::configs::get(), round));
    runtime.seed_scheduled_dot_crits(scheduled_dot_crit::choices(
        runtime,
        config::configs::get(),
        round,
    ));
}

fn confused_target_choices(round: &FightRound) -> Vec<ConfusedTargetChoice> {
    round
        .fight_step
        .iter()
        .filter(|step| step.act_type == Some(1) && step.card_index.unwrap_or_default() > 0)
        .filter_map(|step| {
            Some(ConfusedTargetChoice {
                source_uid: step.from_id?,
                skill_id: step.act_id?,
                card_index: step.card_index?,
                target_uid: step.to_id?,
            })
        })
        .collect()
}

fn card_energy_allocations(round: &FightRound) -> Vec<Vec<CardInfo>> {
    fn visit(step: &FightStep, hands: &mut Vec<Vec<CardInfo>>) {
        for effect in &step.act_effect {
            if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Allocatecardenergy as i32)
                && effect.effect_num1 == Some(1)
            {
                hands.push(effect.card_info_list.clone());
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                visit(nested, hands);
            }
        }
    }

    let mut hands = Vec::new();
    for step in round.fight_step.iter().chain(&round.next_round_begin_step) {
        visit(step, &mut hands);
    }
    hands
}

fn clue_positions(round: &FightRound) -> Vec<(i32, i64, i32, i32)> {
    fn visit(step: &FightStep, positions: &mut Vec<(i32, i64, i32, i32)>) {
        for effect in &step.act_effect {
            if effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Clueadd as i32)
                && let Some(clue_position) = effect.clue_position.as_ref()
                && let Some(position) = clue_position.position
            {
                let team_type = effect.team_type.unwrap_or(1);
                for clue in &clue_position.clues {
                    if let (Some(entity_uid), Some(clue_id)) = (clue.entity_uid, clue.clue_id) {
                        positions.push((team_type, entity_uid, clue_id, position));
                    }
                }
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                visit(nested, positions);
            }
        }
    }

    let mut positions = Vec::new();
    for step in round.fight_step.iter().chain(&round.next_round_begin_step) {
        visit(step, &mut positions);
    }
    positions
}

fn card_level_add_choices(round: &FightRound) -> Vec<HandRankChoice> {
    use sonettobuf::effect_type_enum::EffectType;
    const CARD_LEVEL_ADD: i32 = 701;

    fn visit(step: &FightStep, choices: &mut Vec<HandRankChoice>) {
        for pair in step.act_effect.windows(2) {
            let [added, changed] = pair else { continue };
            if added.effect_type == Some(EffectType::Cardleveladd as i32)
                && added.buff_act_id == Some(CARD_LEVEL_ADD)
                && changed.effect_type == Some(EffectType::Cardlevelchange as i32)
                && let Some(owner_uid) = changed.entity.as_ref().and_then(|entity| entity.uid)
                && let Some(hand_index) = changed
                    .target_id
                    .and_then(|target| target.checked_sub(1))
                    .and_then(|index| usize::try_from(index).ok())
            {
                choices.push(HandRankChoice {
                    opcode: CARD_LEVEL_ADD,
                    owner_uid,
                    hand_index,
                });
            }
        }
        for nested in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(nested, choices);
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(step, &mut choices);
    }
    choices
}

fn captured_round_draws(round: &FightRound) -> Vec<CardInfo> {
    fn visit(step: &FightStep, hand: &mut Option<Vec<CardInfo>>) {
        for effect in &step.act_effect {
            if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Cardspush as i32)
            {
                *hand = Some(effect.card_info_list.clone());
            }
            if effect.effect_type
                == Some(sonettobuf::effect_type_enum::EffectType::Cardremove as i32)
                && let Some(cards) = hand.as_mut()
            {
                let mut indices = effect
                    .reserve_str
                    .as_deref()
                    .unwrap_or_default()
                    .split('#')
                    .filter_map(|index| index.parse::<usize>().ok()?.checked_sub(1))
                    .collect::<Vec<_>>();
                indices.sort_unstable();
                indices.dedup();
                for index in indices.into_iter().rev() {
                    if index < cards.len() {
                        cards.remove(index);
                    }
                }
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                visit(nested, hand);
            }
        }
    }

    let mut before_refill = None;
    for step in &round.fight_step {
        visit(step, &mut before_refill);
    }
    let mut existing_temporary = before_refill
        .unwrap_or_default()
        .into_iter()
        .filter(|card| card.temp_card.unwrap_or_default())
        .collect::<Vec<_>>();
    let after_actions = round.team_a_cards2.iter().filter(|card| {
        let Some(index) = existing_temporary
            .iter()
            .position(|existing| existing.uid == card.uid && existing.skill_id == card.skill_id)
        else {
            return !card.temp_card.unwrap_or_default();
        };
        existing_temporary.remove(index);
        false
    });

    after_actions
        .chain(
            round
                .team_a_cards1
                .iter()
                .filter(|card| !card.temp_card.unwrap_or_default()),
        )
        .cloned()
        .collect()
}

fn moxie_reduction_resistance_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<MoxieReductionResistanceChoice> {
    use sonettobuf::{effect_type_enum::EffectType, fight_hurt_info::DamageFromType};

    fn visit(
        catalog: &SkillEffectCatalog,
        step: &FightStep,
        choices: &mut Vec<MoxieReductionResistanceChoice>,
    ) {
        let actor = step
            .act_id
            .and_then(|skill_id| {
                catalog.get(skill_id).and_then(|effect| {
                    effect.slots.iter().find_map(|slot| {
                        (slot.behavior.spec.key.opcode == 30001
                            && slot.behavior.spec.key.type_name == "DelExPoint"
                            && slot.conditions.iter().any(|condition| {
                                condition.opcode == 30208 && condition.type_name == "AttackCrit"
                            }))
                        .then_some(slot.behavior.spec.key.opcode)
                    })
                })
            })
            .zip(step.from_id.filter(|source_uid| *source_uid != 0));
        if let Some((producer_id, source_uid)) = actor {
            let crit_targets = step.act_effect.iter().filter_map(|effect| {
                (effect.effect_type == Some(EffectType::Crit as i32)
                    && effect.hurt_info.as_ref().is_some_and(|hurt| {
                        hurt.damage_from_type == Some(DamageFromType::Skill as i32)
                    }))
                .then_some(effect.target_id)
                .flatten()
            });
            for target_uid in crit_targets {
                let resisted = step.act_effect.iter().any(|effect| {
                    effect.target_id == Some(target_uid)
                        && effect.effect_type == Some(EffectType::Resistances as i32)
                        && effect.effect_num == Some(moxie_down_resistance_attribute_id())
                });
                let reduced = step.act_effect.iter().any(|effect| {
                    effect.target_id == Some(target_uid)
                        && effect.effect_type == Some(EffectType::Expointchange as i32)
                        && effect.effect_num.is_some_and(|amount| amount < 0)
                });
                if resisted || reduced {
                    choices.push(MoxieReductionResistanceChoice {
                        producer_id,
                        source_uid,
                        target_uid,
                        resisted,
                    });
                }
            }
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(catalog, child, choices);
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices
}

fn consume_buff_use_skill_random_target_code(
    catalog: &SkillEffectCatalog,
    skill_id: i32,
) -> Option<i32> {
    use battle::tooling::scan::{
        behavior::classify::BehaviorKind, is_random_ally_by_rng, is_random_enemy_by_rng,
    };

    let mut target_codes = catalog.get(skill_id)?.slots.iter().filter_map(|slot| {
        (slot.behavior.spec.kind == BehaviorKind::ConsumeBuffUseSkill2
            && (is_random_enemy_by_rng(slot.target.code)
                || is_random_ally_by_rng(slot.target.code)))
        .then_some(slot.target.code)
    });
    let target_code = target_codes.next()?;
    target_codes
        .all(|candidate| candidate == target_code)
        .then_some(target_code)
}

fn skill_target_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<SkillTargetChoice> {
    use sonettobuf::{effect_type_enum::EffectType, fight_hurt_info::DamageFromType};

    fn push_unique(targets: &mut Vec<i64>, target_uid: i64) {
        if target_uid != 0 && !targets.contains(&target_uid) {
            targets.push(target_uid);
        }
    }

    fn visit(catalog: &SkillEffectCatalog, step: &FightStep, choices: &mut Vec<SkillTargetChoice>) {
        let actor = step
            .act_id
            .filter(|skill_id| *skill_id > 0)
            .zip(step.from_id.filter(|source_uid| *source_uid != 0));
        if let Some((skill_id, source_uid)) = actor {
            let mut choice = SkillTargetChoice {
                skill_id,
                source_uid,
                target_code: catalog.logic_target(skill_id),
                targets: Vec::new(),
                additional_targets: Vec::new(),
                crit_targets: Vec::new(),
                additional_crit_targets: Vec::new(),
            };
            let mut nuodika_targets = Vec::new();
            for effect in &step.act_effect {
                if effect.effect_type == Some(EffectType::Nuodikarandomattack as i32)
                    && let Some(target_uid) = effect.target_id.filter(|uid| *uid != 0)
                {
                    nuodika_targets.push(target_uid);
                }
                let Some(hurt) = effect.hurt_info.as_ref() else {
                    continue;
                };
                let target_uid = effect.target_id.unwrap_or_default();
                match hurt.damage_from_type {
                    Some(kind) if kind == DamageFromType::Skill as i32 => {
                        push_unique(&mut choice.targets, target_uid);
                        if effect.effect_type == Some(EffectType::Crit as i32) {
                            push_unique(&mut choice.crit_targets, target_uid);
                        }
                    }
                    Some(kind) if kind == DamageFromType::SkillEffect as i32 => {
                        push_unique(&mut choice.additional_targets, target_uid);
                        if effect.effect_type == Some(EffectType::Origincrit as i32) {
                            push_unique(&mut choice.additional_crit_targets, target_uid);
                        }
                    }
                    _ => {}
                }
            }
            if !choice.targets.is_empty() || !choice.additional_targets.is_empty() {
                choices.push(choice);
            }
            if !nuodika_targets.is_empty() {
                choices.push(SkillTargetChoice {
                    skill_id,
                    source_uid,
                    target_code: 0,
                    targets: nuodika_targets,
                    additional_targets: Vec::new(),
                    crit_targets: Vec::new(),
                    additional_crit_targets: Vec::new(),
                });
            }
            for child in step
                .act_effect
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
            {
                let Some((child_skill_id, target_uid)) = child
                    .act_id
                    .filter(|child_skill_id| *child_skill_id > 0)
                    .zip(child.to_id.filter(|target_uid| *target_uid != 0))
                else {
                    continue;
                };
                let Some(target_code) = catalog
                    .direct_skill_target_code_for_child(skill_id, child_skill_id)
                    .or_else(|| consume_buff_use_skill_random_target_code(catalog, skill_id))
                else {
                    continue;
                };
                choices.push(SkillTargetChoice {
                    skill_id,
                    source_uid,
                    target_code,
                    targets: vec![target_uid],
                    additional_targets: Vec::new(),
                    crit_targets: Vec::new(),
                    additional_crit_targets: Vec::new(),
                });
            }
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(catalog, child, choices);
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices.extend(random_grant_target::choices(catalog, round));
    choices.extend(random_grant_target::round_start_choices(catalog, round));
    choices
}

type HiddenCrit = ((i32, i64), bool);
type AdditionalCrit = ((i32, i64, i64), bool);
type IndirectHealCrit = ((i32, i64, i64), bool);

// Each effect the engine rolls a crit for is rolled under its own step's skill (or buff) and
// source, in step order. Config effects name the rolling source: skill row damage (-1), healing
// behaviors 20001/90001/60179, Spirit Shell heals (0), and crit-capable origin damage 30015/60127.
fn crit_choices(
    game_data: &'static config::GameDB,
    round: &FightRound,
) -> (Vec<HiddenCrit>, Vec<AdditionalCrit>, Vec<IndirectHealCrit>) {
    use sonettobuf::effect_type_enum::EffectType;

    fn visit(
        game_data: &'static config::GameDB,
        step: &FightStep,
        hidden: &mut Vec<HiddenCrit>,
        additional: &mut Vec<AdditionalCrit>,
        indirect_heals: &mut Vec<IndirectHealCrit>,
    ) {
        let key = step
            .act_id
            .filter(|act_id| *act_id > 0)
            .zip(step.from_id.filter(|from_id| *from_id != 0));
        let mut shell_heal_source = None;
        let mut shell_healing_started = false;
        for effect in &step.act_effect {
            let heal_crit = [
                (EffectType::Heal as i32, false),
                (EffectType::Healcrit as i32, true),
            ]
            .into_iter()
            .find_map(|(kind, is_crit)| (effect.effect_type == Some(kind)).then_some(is_crit));
            if shell_healing_started && heal_crit.is_none() {
                shell_heal_source = None;
                shell_healing_started = false;
            }
            if let Some(buff) = effect.buff.as_ref()
                && let Some(buff_id) = buff.buff_id
                && battle::tooling::shell_process_spec(game_data, buff_id)
                    .is_some_and(|(deployed_buff_id, _)| deployed_buff_id == buff_id)
                && let Some(source_uid) = buff.from_uid.filter(|uid| *uid != 0)
            {
                // Shell healing is projected under the attack that caused retrieval. The
                // preceding deployed-buff update retains the semantic producer identity.
                shell_heal_source = Some((buff_id, source_uid));
            }
            if let Some((act_id, from_id)) = key {
                let effect_type = effect.effect_type.unwrap_or_default();
                let crit = |normal: EffectType, crit: EffectType| {
                    [(normal as i32, false), (crit as i32, true)]
                        .into_iter()
                        .find_map(|(kind, is_crit)| (kind == effect_type).then_some(is_crit))
                };
                if let Some(is_crit) = crit(
                    EffectType::Additionaldamage,
                    EffectType::Additionaldamagecrit,
                ) {
                    additional.push((
                        (act_id, from_id, effect.target_id.unwrap_or_default()),
                        is_crit,
                    ));
                } else {
                    let config_effect = effect.config_effect.unwrap_or_default();
                    if config_effect == 0
                        && let Some(is_crit) = heal_crit
                    {
                        let (producer_id, source_uid) = match shell_heal_source {
                            Some(source) => {
                                shell_healing_started = true;
                                source
                            }
                            None => (act_id, from_id),
                        };
                        indirect_heals.push((
                            (
                                producer_id,
                                source_uid,
                                effect.target_id.unwrap_or_default(),
                            ),
                            is_crit,
                        ));
                    } else {
                        let poison_act_id = battle::tooling::replay::poison_crit_act_id();
                        let deadly_poison_act_id =
                            battle::tooling::replay::deadly_poison_crit_act_id();
                        if step.act_type == Some(sonettobuf::fight_step::ActType::Skill as i32)
                            && config_effect == 0
                            && effect.buff_act_id == Some(deadly_poison_act_id)
                            && let Some(is_crit) = crit(
                                EffectType::Deadlypoisonorigindamage,
                                EffectType::Deadlypoisonorigincrit,
                            )
                        {
                            let credit_source = effect
                                .hurt_info
                                .as_ref()
                                .and_then(|hurt| hurt.from_uid)
                                .filter(|uid| *uid != 0)
                                .unwrap_or(from_id);
                            hidden.push(((deadly_poison_act_id, credit_source), is_crit));
                        } else {
                            let rolled = crit(EffectType::Damage, EffectType::Crit)
                                .filter(|_| {
                                    config_effect == -1
                                        || battle::tooling::replay::behavior_rolls_damage_crit(
                                            config_effect,
                                        )
                                })
                                .or_else(|| {
                                    matches!(
                                        effect_type,
                                        value
                                            if value == EffectType::Eziobigskilldamage as i32
                                                || value
                                                    == EffectType::Eziobigskillorigindamage as i32
                                    )
                                    .then(|| {
                                        effect.hurt_info.as_ref().is_some_and(|hurt| {
                                            hurt.hurt_effect == Some(EffectType::Crit as i32)
                                        })
                                    })
                                })
                                .or_else(|| {
                                    matches!(
                                        effect_type,
                                        value
                                            if value == EffectType::Nuodikarandomattack as i32
                                                || value == EffectType::Nuodikateamattack as i32
                                    )
                                    .then(|| effect.effect_num1 == Some(EffectType::Crit as i32))
                                })
                                .or_else(|| {
                                    heal_crit
                                        .filter(|_| matches!(config_effect, 20001 | 60179 | 90001))
                                })
                                .or_else(|| {
                                    crit(EffectType::Origindamage, EffectType::Origincrit).filter(
                                        |_| {
                                            matches!(config_effect, 30015 | 60127)
                                                || (step.act_type
                                                    == Some(
                                                        sonettobuf::fight_step::ActType::Effect
                                                            as i32,
                                                    )
                                                    && config_effect == 0
                                                    && matches!(
                                                        effect.buff_act_id,
                                                        Some(act_id)
                                                            if act_id == poison_act_id
                                                                || act_id
                                                                    == scheduled_dot_crit::POWERFUL_POISON_ACT_ID
                                                    ))
                                        },
                                    )
                                });
                            if let Some(is_crit) = rolled {
                                hidden.push(((act_id, from_id), is_crit));
                            }
                        }
                    }
                }
            }
            if let Some(child) = effect.fight_step.as_ref() {
                visit(game_data, child, hidden, additional, indirect_heals);
            }
        }
    }

    let mut hidden = Vec::new();
    let mut additional = Vec::new();
    let mut indirect_heals = Vec::new();
    for step in &round.fight_step {
        visit(
            game_data,
            step,
            &mut hidden,
            &mut additional,
            &mut indirect_heals,
        );
    }
    (hidden, additional, indirect_heals)
}

fn random_skill_choices(catalog: &SkillEffectCatalog, round: &FightRound) -> Vec<i32> {
    fn visit(catalog: &SkillEffectCatalog, step: &FightStep, choices: &mut Vec<i32>) {
        let references = catalog.random_skill_choice_references(step.act_id.unwrap_or_default());
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            if child
                .act_id
                .is_some_and(|act_id| act_id > 0 && references.contains(&act_id))
            {
                choices.push(child.act_id.unwrap());
            }
            visit(catalog, child, choices);
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices
}

fn crystal_reuse_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<CrystalReuseChoice> {
    fn visit(
        catalog: &SkillEffectCatalog,
        step: &FightStep,
        choices: &mut Vec<CrystalReuseChoice>,
    ) {
        if let Some((skill_id, source_uid)) = step.act_id.zip(step.from_id) {
            let child_skills = step
                .act_effect
                .iter()
                .filter_map(|effect| {
                    let child = effect.fight_step.as_ref()?;
                    Some((child.act_id?, child.from_id?))
                })
                .collect::<Vec<_>>();
            choices.extend(catalog.crystal_reuse_references(skill_id).into_iter().map(
                |result_skill_id| CrystalReuseChoice {
                    source_uid,
                    skill_id,
                    result_skill_id,
                    success: child_skills.contains(&(result_skill_id, source_uid)),
                },
            ));
        }
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            visit(catalog, child, choices);
        }
    }

    let mut choices = Vec::new();
    for step in &round.fight_step {
        visit(catalog, step, &mut choices);
    }
    choices
}

fn opening_hand_rank_choices(
    game_data: &'static config::GameDB,
    fight: &Fight,
    round: &FightRound,
) -> Vec<HandRankChoice> {
    fn collect_skills(step: &FightStep, skills: &mut Vec<i32>) {
        skills.extend(step.act_id.filter(|skill_id| *skill_id > 0));
        for child in step
            .act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
        {
            collect_skills(child, skills);
        }
    }

    let mut skills = Vec::new();
    for step in &round.fight_step {
        collect_skills(step, &mut skills);
    }
    let mut catalog = SkillEffectCatalog::from_fight(game_data, fight);
    catalog.extend_roots(game_data, skills, []);
    card_level_changes(&catalog, &round.fight_step)
        .into_iter()
        .filter_map(CardLevelChange::choice)
        .collect()
}

fn round_card_level_choices(
    catalog: &SkillEffectCatalog,
    round: &FightRound,
) -> Vec<HandRankChoice> {
    let changes = card_level_changes(
        catalog,
        round.fight_step.iter().chain(&round.next_round_begin_step),
    );
    let mut by_owner = std::collections::HashMap::<i64, usize>::new();
    for change in &changes {
        *by_owner.entry(change.owner_uid).or_default() += 1;
    }
    changes
        .into_iter()
        .filter(|change| by_owner[&change.owner_uid] == 1)
        .filter_map(CardLevelChange::choice)
        .collect()
}

const CARD_LEVEL_CHANGE: i32 = 50011;

struct CardLevelChange {
    owner_uid: i64,
    random_index: Option<usize>,
}

impl CardLevelChange {
    fn choice(self) -> Option<HandRankChoice> {
        Some(HandRankChoice {
            opcode: CARD_LEVEL_CHANGE,
            owner_uid: self.owner_uid,
            hand_index: self.random_index?,
        })
    }
}

fn card_level_changes<'a>(
    catalog: &SkillEffectCatalog,
    steps: impl IntoIterator<Item = &'a FightStep>,
) -> Vec<CardLevelChange> {
    const EFFECT: i32 = sonettobuf::effect_type_enum::EffectType::Cardlevelchange as i32;

    fn visit(catalog: &SkillEffectCatalog, step: &FightStep, changes: &mut Vec<CardLevelChange>) {
        let random_rank = step
            .act_id
            .and_then(|skill_id| catalog.get(skill_id))
            .and_then(|effect| {
                let mut modes = effect
                    .slots
                    .iter()
                    .filter(|slot| {
                        slot.behavior.spec.key.opcode == CARD_LEVEL_CHANGE
                            && slot.behavior.spec.key.type_name == "CardLevelChange"
                    })
                    .map(|slot| match slot.behavior.args.as_slice() {
                        [1, count, 1] if *count > 0 => Some(true),
                        [3, 1, 1] => Some(false),
                        _ => None,
                    });
                let mode = modes.next()??;
                modes.all(|next| next == Some(mode)).then_some(mode)
            });
        for effect in &step.act_effect {
            if random_rank != Some(false)
                && effect.effect_type == Some(EFFECT)
                && effect.config_effect == Some(CARD_LEVEL_CHANGE)
                && let Some(owner_uid) = effect.entity.as_ref().and_then(|entity| entity.uid)
            {
                let random_index = effect
                    .target_id
                    .filter(|_| random_rank == Some(true))
                    .and_then(|target| target.checked_sub(1))
                    .and_then(|index| usize::try_from(index).ok());
                changes.push(CardLevelChange {
                    owner_uid,
                    random_index,
                });
            }
            if let Some(child) = &effect.fight_step {
                visit(catalog, child, changes);
            }
        }
    }

    let mut changes = Vec::new();
    for step in steps {
        visit(catalog, step, &mut changes);
    }
    changes
}

#[cfg(test)]
mod tests;
