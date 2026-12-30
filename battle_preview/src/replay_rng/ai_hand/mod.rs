use std::collections::{HashMap, HashSet};

use sonettobuf::{
    CardInfo, Fight, FightEntityInfo, FightRound, FightStep, effect_type_enum::EffectType,
};

const DEFENDER_HAND_SIZE: usize = 8;
const MAX_OPENING_ATTEMPTS: usize = 16_000;
const MAX_REFILL_VISITS: usize = 4_000;
const MAX_REFILL_ALTERNATIVES: usize = 3;
const MAX_WAVE_VISITS: usize = 100_000;

#[derive(Debug, Clone, PartialEq)]
pub struct AiHandReplayPlan {
    pub opening_hand: Vec<CardInfo>,
    pub opening_play_indices: Vec<Option<usize>>,
    pub rounds: Vec<AiHandRoundPlan>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AiHandRoundPlan {
    pub draws: Vec<CardInfo>,
    pub next_play_indices: Vec<Option<usize>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct CardKey {
    uid: i64,
    skill_id: i32,
}

#[derive(Debug, Clone)]
struct RoundTarget {
    played: Vec<CardKey>,
    dead_before_ai: Vec<i64>,
    transformed_before_sre1: Vec<i64>,
    pre_ai_capped_uids: HashSet<i64>,
    cleanup_merges: Vec<i64>,
    entered_before_pre_ai: Vec<i64>,
    reserve_entered_before_pre_ai: bool,
    seen_dpc2: bool,
    pre_ai_refill_merges: Vec<i64>,
    dead_during_ai: Vec<i64>,
    transformed_during_ai: Vec<i64>,
    cleanup_merges_during_ai: Vec<i64>,
    sre1_merges: Vec<i64>,
    dead_after_sre1: Vec<i64>,
    transformed_after_sre1: Vec<i64>,
    post_ai_capped_uids: HashSet<i64>,
    post_sre_cleanup_merges: Vec<i64>,
    deck_merges: Vec<i64>,
    refill_pool: Vec<CardKey>,
    next_ai: Vec<CardKey>,
    alive_after: HashSet<i64>,
    terminal: bool,
}

struct WaveSpec {
    initial_pool: Vec<CardKey>,
    initial_uids: HashSet<i64>,
    pool: Vec<CardKey>,
    model_skills: HashMap<i32, ModelSkillGroups>,
    rank_up: HashMap<CardKey, i32>,
    ultimates: HashSet<CardKey>,
    all_uids: HashSet<i64>,
}

pub fn solve_opening_only(fight: &Fight, start_round: &FightRound) -> Option<Vec<CardInfo>> {
    let initial_defenders: Vec<&FightEntityInfo> = fight
        .defender
        .iter()
        .flat_map(|team| &team.entitys)
        .collect();
    if initial_defenders.is_empty() {
        return None;
    }
    let spec = build_wave_spec(&initial_defenders, &[]);
    if spec.initial_pool.is_empty() {
        return None;
    }
    let opening_merges = observe_opening_merges(&start_round.fight_step, &spec.initial_uids);
    if opening_merges.is_empty() {
        return None;
    }
    let start_ai = card_keys(&start_round.ai_use_cards);
    let mut start_need: HashMap<CardKey, usize> = HashMap::new();
    for &key in &start_ai {
        if !spec.ultimates.contains(&key)
            && (spec.initial_pool.contains(&key)
                || spec
                    .rank_up
                    .iter()
                    .any(|(&base, &upgraded)| base.uid == key.uid && upgraded == key.skill_id))
        {
            *start_need.entry(key).or_default() += 1;
        }
    }
    let mut current = Vec::with_capacity(DEFENDER_HAND_SIZE);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    gen_merging_opening(
        &spec,
        &opening_merges,
        &start_need,
        &mut current,
        &mut out,
        &mut seen,
        1,
    );
    out.into_iter()
        .next()
        .map(|hand| hand.into_iter().map(card_info).collect())
}

pub fn solve(
    fight: &Fight,
    start_round: &FightRound,
    rounds: &[FightRound],
) -> Option<AiHandReplayPlan> {
    let initial_defenders: Vec<&FightEntityInfo> = fight
        .defender
        .iter()
        .flat_map(|team| &team.entitys)
        .collect();
    if initial_defenders.is_empty() {
        return None;
    }
    let mut wave_rounds = Vec::with_capacity(rounds.len());
    for round in rounds {
        if has_wave_change(&round.fight_step) {
            break;
        }
        wave_rounds.push(round);
    }
    if wave_rounds.is_empty() {
        return None;
    }
    let mut later_defenders: Vec<&FightEntityInfo> = fight
        .defender
        .iter()
        .flat_map(|team| &team.sub_entitys)
        .collect();
    collect_summoned_defenders(&start_round.fight_step, &mut later_defenders);
    for round in &wave_rounds {
        collect_summoned_defenders(&round.fight_step, &mut later_defenders);
    }
    let known_uids: HashSet<i64> = initial_defenders
        .iter()
        .chain(later_defenders.iter())
        .filter_map(|entity| entity.uid)
        .collect();
    let mut transformed_defenders = Vec::new();
    collect_transformed_defenders(
        &start_round.fight_step,
        &known_uids,
        &mut transformed_defenders,
    );
    for round in &wave_rounds {
        collect_transformed_defenders(&round.fight_step, &known_uids, &mut transformed_defenders);
    }
    let mut spec = build_wave_spec(&initial_defenders, &later_defenders);
    if spec.initial_pool.is_empty() {
        return None;
    }
    for entity in &transformed_defenders {
        register_transformed_defender(entity, &mut spec);
    }
    let opening_merges = observe_opening_merges(&start_round.fight_step, &spec.initial_uids);
    let start_ai = card_keys(&start_round.ai_use_cards);
    let mut round_targets = Vec::with_capacity(wave_rounds.len());
    let mut prev_ai = start_ai;
    let mut active_pool = spec.pool.clone();
    let mut entered_uids = spec.initial_uids.clone();
    let mut ex_point_max: HashMap<i64, i32> = initial_defenders
        .iter()
        .chain(later_defenders.iter())
        .chain(transformed_defenders.iter())
        .filter_map(|entity| {
            let uid = entity.uid?;
            let max = entity.ex_point_max.filter(|&value| value > 0).unwrap_or(5);
            Some((uid, max))
        })
        .collect();
    let mut prev_ex_point: HashMap<i64, i32> = initial_defenders
        .iter()
        .filter_map(|entity| Some((entity.uid?, entity.ex_point.unwrap_or(0))))
        .collect();
    for info in &start_round.ex_point_info {
        if let Some(uid) = info.uid
            && spec.all_uids.contains(&uid)
            && let Some(ex_point) = info.ex_point
        {
            prev_ex_point.insert(uid, ex_point);
        }
    }
    collect_entered_defender_uids(&start_round.fight_step, &spec.all_uids, &mut entered_uids);
    collect_entered_defender_uids(
        &start_round.next_round_begin_step,
        &spec.all_uids,
        &mut entered_uids,
    );
    for round in wave_rounds {
        let obs = observe_round_with_ultimates(&round.fight_step, &spec.all_uids, &spec.ultimates);
        let pre_ai_losses = pre_ai_ex_point_loss_uids(&round.fight_step, &spec.all_uids);
        let pre_ai_capped_uids: HashSet<i64> = prev_ex_point
            .iter()
            .filter_map(|(&uid, &ex_point)| {
                let max = ex_point_max.get(&uid).copied().unwrap_or(5);
                (ex_point >= max && !pre_ai_losses.contains(&uid)).then_some(uid)
            })
            .collect();
        let mut round_transforms = Vec::new();
        collect_transformed_defenders(&round.fight_step, &spec.all_uids, &mut round_transforms);
        for entity in round_transforms {
            if let Some(uid) = entity.uid {
                let max = entity.ex_point_max.filter(|&value| value > 0).unwrap_or(5);
                ex_point_max.insert(uid, max);
            }
            apply_transformed_pool(entity, &spec.model_skills, &mut active_pool);
        }
        collect_entered_defender_uids(&round.fight_step, &spec.all_uids, &mut entered_uids);
        let alive_after = round
            .ex_point_info
            .iter()
            .filter_map(|info| {
                let uid = info.uid?;
                (entered_uids.contains(&uid) && info.current_hp.unwrap_or(0) > 0).then_some(uid)
            })
            .collect::<HashSet<_>>();
        for info in &round.ex_point_info {
            if let Some(uid) = info.uid
                && spec.all_uids.contains(&uid)
                && let Some(ex_point) = info.ex_point
            {
                prev_ex_point.insert(uid, ex_point);
            }
        }
        let post_sre_ex_changes = post_sre_ex_point_change_uids(&round.fight_step, &spec.all_uids);
        let post_ai_capped_uids: HashSet<i64> = round
            .ex_point_info
            .iter()
            .filter_map(|info| {
                let uid = info.uid?;
                let ex_point = info.ex_point?;
                let max = ex_point_max.get(&uid).copied().unwrap_or(5);
                (spec.all_uids.contains(&uid)
                    && ex_point >= max
                    && !post_sre_ex_changes.contains(&uid))
                .then_some(uid)
            })
            .collect();
        collect_entered_defender_uids(
            &round.next_round_begin_step,
            &spec.all_uids,
            &mut entered_uids,
        );
        let next_ai = card_keys(&round.ai_use_cards);
        let terminal = round.is_finish.unwrap_or(false) || next_ai.is_empty();
        round_targets.push(RoundTarget {
            played: prev_ai,
            dead_before_ai: obs.dead_before_ai,
            transformed_before_sre1: obs.transformed_before_sre1,
            pre_ai_capped_uids,
            cleanup_merges: obs.cleanup_merges,
            entered_before_pre_ai: obs.entered_before_pre_ai,
            reserve_entered_before_pre_ai: obs.reserve_entered_before_pre_ai,
            seen_dpc2: obs.seen_dpc2,
            pre_ai_refill_merges: obs.pre_ai_refill_merges,
            dead_during_ai: obs.dead_during_ai,
            transformed_during_ai: obs.transformed_during_ai,
            cleanup_merges_during_ai: obs.cleanup_merges_during_ai,
            sre1_merges: obs.sre1_merges,
            dead_after_sre1: obs.dead_after_sre1,
            transformed_after_sre1: obs.transformed_after_sre1,
            post_ai_capped_uids,
            post_sre_cleanup_merges: obs.post_sre_cleanup_merges,
            deck_merges: obs.deck_merges,
            refill_pool: active_pool.clone(),
            next_ai: next_ai.clone(),
            alive_after,
            terminal,
        });
        prev_ai = next_ai;
    }
    for len in (1..=round_targets.len()).rev() {
        if let Some(plan) = solve_wave(&spec, &opening_merges, &round_targets[..len]) {
            return Some(plan);
        }
    }
    None
}

fn observe_opening_merges(steps: &[FightStep], def_uids: &HashSet<i64>) -> Vec<i64> {
    let mut seen_enter_fight_deal = false;
    let mut merges = Vec::new();
    for step in steps {
        if step
            .act_effect
            .iter()
            .any(|effect| effect.effect_type == Some(EffectType::Enterfightdeal as i32))
        {
            seen_enter_fight_deal = true;
            continue;
        }
        if !seen_enter_fight_deal || !is_bare_effect_step(step) || step.act_effect.is_empty() {
            continue;
        }
        let gains: Option<Vec<(i64, usize)>> = step
            .act_effect
            .iter()
            .map(|effect| is_bare_ex_point_gain(effect, def_uids))
            .collect();
        if let Some(gains) = gains {
            for (owner_uid, count) in gains {
                merges.extend(std::iter::repeat_n(owner_uid, count));
            }
        }
    }
    merges
}

fn collect_summoned_defenders<'a>(steps: &'a [FightStep], out: &mut Vec<&'a FightEntityInfo>) {
    for step in steps {
        for effect in &step.act_effect {
            if effect.effect_type == Some(EffectType::Summon as i32)
                && let Some(entity) = effect.entity.as_ref()
                && entity.team_type == Some(2)
            {
                out.push(entity);
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                collect_summoned_defenders(std::slice::from_ref(nested), out);
            }
        }
    }
}

fn collect_entered_defender_uids(
    steps: &[FightStep],
    def_uids: &HashSet<i64>,
    entered: &mut HashSet<i64>,
) {
    for step in steps {
        for effect in &step.act_effect {
            let effect_type = effect.effect_type.unwrap_or_default();
            if (effect_type == EffectType::Changehero as i32
                || effect_type == EffectType::Summon as i32)
                && let Some(entity) = effect.entity.as_ref()
                && let Some(uid) = entity.uid
                && (entity.team_type == Some(2) || def_uids.contains(&uid))
            {
                entered.insert(uid);
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                collect_entered_defender_uids(std::slice::from_ref(nested), def_uids, entered);
            }
        }
    }
}

fn collect_transformed_defenders<'a>(
    steps: &'a [FightStep],
    def_uids: &HashSet<i64>,
    out: &mut Vec<&'a FightEntityInfo>,
) {
    for step in steps {
        for effect in &step.act_effect {
            if effect.effect_type == Some(EffectType::Monsterchange as i32)
                && let Some(entity) = effect.entity.as_ref()
                && (entity.team_type == Some(2)
                    || entity.uid.is_some_and(|uid| def_uids.contains(&uid)))
            {
                out.push(entity);
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                collect_transformed_defenders(std::slice::from_ref(nested), def_uids, out);
            }
        }
    }
}

fn register_transformed_defender(entity: &FightEntityInfo, spec: &mut WaveSpec) {
    if let Some(model_id) = entity.model_id.filter(|&id| id > 0)
        && (!entity.skill_group1.is_empty() || !entity.skill_group2.is_empty())
    {
        spec.model_skills
            .entry(model_id)
            .or_insert_with(|| ModelSkillGroups {
                group1: entity.skill_group1.clone(),
                group2: entity.skill_group2.clone(),
                ex_skill: entity.ex_skill.filter(|&id| id > 0),
            });
    }
    let mut ignored_pool = Vec::new();
    register_defender_entity(
        entity,
        &spec.model_skills,
        &mut ignored_pool,
        &mut spec.rank_up,
        &mut spec.ultimates,
        &mut spec.all_uids,
    );
}

fn apply_transformed_pool(
    entity: &FightEntityInfo,
    model_skills: &HashMap<i32, ModelSkillGroups>,
    active_pool: &mut Vec<CardKey>,
) {
    let Some(uid) = entity.uid else {
        return;
    };
    let mut replacement = Vec::new();
    let mut ignored_rank_up = HashMap::new();
    let mut ignored_ultimates = HashSet::new();
    let mut ignored_uids = HashSet::new();
    register_defender_entity(
        entity,
        model_skills,
        &mut replacement,
        &mut ignored_rank_up,
        &mut ignored_ultimates,
        &mut ignored_uids,
    );
    if replacement.is_empty() {
        return;
    }
    active_pool.retain(|card| card.uid != uid);
    active_pool.extend(replacement);
}

#[derive(Clone)]
struct ModelSkillGroups {
    group1: Vec<i32>,
    group2: Vec<i32>,
    ex_skill: Option<i32>,
}

fn parse_monster_skill_group(active_skill: &str, group: i32) -> Vec<i32> {
    active_skill
        .split('|')
        .find_map(|entry| {
            let mut parts = entry.split('#').filter_map(|part| part.parse::<i32>().ok());
            (parts.next() == Some(group)).then(|| parts.filter(|&id| id > 0).collect())
        })
        .unwrap_or_default()
}

fn configured_monster_skill_groups(model_id: i32) -> Option<ModelSkillGroups> {
    if model_id <= 0 {
        return None;
    }
    let game_data = config::configs::get();
    let monster = game_data.monster.get(model_id)?;
    let template = game_data
        .monster_skill_template
        .get(monster.skill_template)?;
    let group1 = parse_monster_skill_group(&template.active_skill, 1);
    let group2 = parse_monster_skill_group(&template.active_skill, 2);
    let ex_skill = template
        .unique_skill
        .split('#')
        .next()
        .and_then(|s| s.parse::<i32>().ok())
        .filter(|&id| id > 0);
    Some(ModelSkillGroups {
        group1,
        group2,
        ex_skill,
    })
}

fn register_defender_entity(
    entity: &FightEntityInfo,
    model_skills: &HashMap<i32, ModelSkillGroups>,
    pool: &mut Vec<CardKey>,
    rank_up: &mut HashMap<CardKey, i32>,
    ultimates: &mut HashSet<CardKey>,
    uids: &mut HashSet<i64>,
) {
    let Some(uid) = entity.uid else {
        return;
    };
    uids.insert(uid);
    let fallback = (entity.skill_group1.is_empty() && entity.skill_group2.is_empty())
        .then(|| entity.model_id.unwrap_or_default())
        .filter(|&model_id| model_id > 0)
        .and_then(|model_id| {
            model_skills
                .get(&model_id)
                .cloned()
                .or_else(|| configured_monster_skill_groups(model_id))
        });
    let (group1, group2, fallback_ex) = match fallback.as_ref() {
        Some(groups) => (
            groups.group1.as_slice(),
            groups.group2.as_slice(),
            groups.ex_skill,
        ),
        None => (
            entity.skill_group1.as_slice(),
            entity.skill_group2.as_slice(),
            None,
        ),
    };
    for group in [group1, group2] {
        if let Some(&first) = group.first().filter(|&&id| id > 0) {
            let key = CardKey {
                uid,
                skill_id: first,
            };
            if !pool.contains(&key) {
                pool.push(key);
            }
        }
        for pair in group.windows(2) {
            if pair[0] > 0 && pair[1] > 0 {
                rank_up.insert(
                    CardKey {
                        uid,
                        skill_id: pair[0],
                    },
                    pair[1],
                );
            }
        }
    }
    if let Some(ex) = entity.ex_skill.filter(|&id| id > 0).or(fallback_ex) {
        ultimates.insert(CardKey { uid, skill_id: ex });
    }
}

fn build_wave_spec(
    initial_defenders: &[&FightEntityInfo],
    summoned_defenders: &[&FightEntityInfo],
) -> WaveSpec {
    let mut model_skills: HashMap<i32, ModelSkillGroups> = HashMap::new();
    for entity in initial_defenders.iter().chain(summoned_defenders.iter()) {
        if let Some(model_id) = entity.model_id.filter(|&id| id > 0)
            && (!entity.skill_group1.is_empty() || !entity.skill_group2.is_empty())
        {
            model_skills
                .entry(model_id)
                .or_insert_with(|| ModelSkillGroups {
                    group1: entity.skill_group1.clone(),
                    group2: entity.skill_group2.clone(),
                    ex_skill: entity.ex_skill.filter(|&id| id > 0),
                });
        }
    }
    let mut initial_pool = Vec::new();
    let mut initial_uids = HashSet::new();
    let mut rank_up = HashMap::new();
    let mut ultimates = HashSet::new();
    for entity in initial_defenders {
        register_defender_entity(
            entity,
            &model_skills,
            &mut initial_pool,
            &mut rank_up,
            &mut ultimates,
            &mut initial_uids,
        );
    }
    let mut pool = initial_pool.clone();
    let mut all_uids = initial_uids.clone();
    for entity in summoned_defenders {
        register_defender_entity(
            entity,
            &model_skills,
            &mut pool,
            &mut rank_up,
            &mut ultimates,
            &mut all_uids,
        );
    }
    WaveSpec {
        initial_pool,
        initial_uids,
        pool,
        model_skills,
        rank_up,
        ultimates,
        all_uids,
    }
}

fn card_keys(cards: &[CardInfo]) -> Vec<CardKey> {
    cards
        .iter()
        .filter_map(|card| {
            Some(CardKey {
                uid: card.uid?,
                skill_id: card.skill_id?,
            })
        })
        .collect()
}

fn card_info(key: CardKey) -> CardInfo {
    CardInfo {
        uid: Some(key.uid),
        skill_id: Some(key.skill_id),
        ..Default::default()
    }
}

fn has_wave_change(steps: &[FightStep]) -> bool {
    steps.iter().any(|step| {
        step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(EffectType::Newchangewave as i32)
                || effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|nested| has_wave_change(std::slice::from_ref(nested)))
        })
    })
}

fn pre_ai_ex_point_loss_uids(steps: &[FightStep], def_uids: &HashSet<i64>) -> HashSet<i64> {
    fn visit(step: &FightStep, def_uids: &HashSet<i64>, out: &mut HashSet<i64>) {
        for effect in &step.act_effect {
            if effect.effect_type == Some(EffectType::Expointchange as i32)
                && effect.effect_num.unwrap_or_default() < 0
                && let Some(uid) = effect.target_id.filter(|uid| def_uids.contains(uid))
            {
                out.insert(uid);
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                visit(nested, def_uids, out);
            }
        }
    }

    let mut losses = HashSet::new();
    for step in steps {
        if step.from_id.is_some_and(|uid| def_uids.contains(&uid))
            && step.act_id.unwrap_or_default() > 0
        {
            break;
        }
        if step.act_effect.iter().any(|effect| {
            effect.effect_type == Some(EffectType::Smallroundend as i32)
                && effect.effect_num == Some(1)
        }) {
            break;
        }
        visit(step, def_uids, &mut losses);
    }
    losses
}

fn post_sre_ex_point_change_uids(steps: &[FightStep], def_uids: &HashSet<i64>) -> HashSet<i64> {
    fn visit(step: &FightStep, def_uids: &HashSet<i64>, out: &mut HashSet<i64>) {
        for effect in &step.act_effect {
            if effect.effect_type == Some(EffectType::Expointchange as i32)
                && effect.effect_num.unwrap_or_default() != 0
                && let Some(uid) = effect.target_id.filter(|uid| def_uids.contains(uid))
            {
                out.insert(uid);
            }
            if let Some(nested) = effect.fight_step.as_ref() {
                visit(nested, def_uids, out);
            }
        }
    }

    let mut seen_sre1 = false;
    let mut changed = HashSet::new();
    for step in steps {
        if !seen_sre1 {
            if step.act_effect.iter().any(|effect| {
                effect.effect_type == Some(EffectType::Smallroundend as i32)
                    && effect.effect_num == Some(1)
            }) {
                seen_sre1 = true;
            }
            continue;
        }
        visit(step, def_uids, &mut changed);
    }
    changed
}

#[derive(Default)]
struct RoundObservation {
    dead_before_ai: Vec<i64>,
    transformed_before_sre1: Vec<i64>,
    cleanup_merges: Vec<i64>,
    entered_before_pre_ai: Vec<i64>,
    reserve_entered_before_pre_ai: bool,
    pre_ai_refill_merges: Vec<i64>,
    dead_during_ai: Vec<i64>,
    transformed_during_ai: Vec<i64>,
    cleanup_merges_during_ai: Vec<i64>,
    sre1_merges: Vec<i64>,
    dead_after_sre1: Vec<i64>,
    transformed_after_sre1: Vec<i64>,
    post_sre_cleanup_merges: Vec<i64>,
    deck_merges: Vec<i64>,
    in_cleanup_window: bool,
    in_pre_ai_refill_window: bool,
    in_during_ai_cleanup_window: bool,
    in_post_sre_cleanup_window: bool,
    seen_dpc2: bool,
    seen_sre1: bool,
    seen_clear: bool,
    seen_post_clear_deck: bool,
    seen_post_deck_end: bool,
}

fn is_bare_effect_step(step: &FightStep) -> bool {
    step.act_type == Some(sonettobuf::fight_step::ActType::Effect as i32)
        && step.act_id.unwrap_or_default() == 0
        && step.from_id.unwrap_or_default() == 0
        && step.to_id.unwrap_or_default() == 0
}

fn is_bare_ex_point_gain(
    effect: &sonettobuf::ActEffect,
    def_uids: &HashSet<i64>,
) -> Option<(i64, usize)> {
    if effect.effect_type != Some(EffectType::Expointchange as i32)
        || effect.config_effect.unwrap_or_default() != 0
        || effect.buff_act_id.unwrap_or_default() != 0
    {
        return None;
    }
    let target_id = effect.target_id.unwrap_or_default();
    let amount = effect.effect_num.unwrap_or_default();
    (def_uids.contains(&target_id) && amount > 0)
        .then(|| (target_id, usize::try_from(amount).unwrap_or(0)))
}

fn collect_removed_defenders(step: &FightStep, def_uids: &HashSet<i64>, removed: &mut Vec<i64>) {
    for effect in &step.act_effect {
        if effect.effect_type == Some(EffectType::Removeentitycards as i32) {
            let target_id = effect.target_id.unwrap_or_default();
            if def_uids.contains(&target_id) {
                removed.push(target_id);
            }
        }
        if let Some(nested) = effect.fight_step.as_ref() {
            collect_removed_defenders(nested, def_uids, removed);
        }
    }
}

fn collect_transformed_defender_uids(
    step: &FightStep,
    def_uids: &HashSet<i64>,
    transformed: &mut Vec<i64>,
) {
    for effect in &step.act_effect {
        if effect.effect_type == Some(EffectType::Monsterchange as i32) {
            let target_id = effect
                .entity
                .as_ref()
                .and_then(|entity| entity.uid)
                .or(effect.target_id)
                .unwrap_or_default();
            if def_uids.contains(&target_id) {
                transformed.push(target_id);
            }
        }
        if let Some(nested) = effect.fight_step.as_ref() {
            collect_transformed_defender_uids(nested, def_uids, transformed);
        }
    }
}

fn collect_bare_cleanup_ex_points(
    step: &FightStep,
    def_uids: &HashSet<i64>,
    dead: &HashSet<i64>,
    out: &mut Vec<i64>,
) {
    let bare = is_bare_effect_step(step);
    for effect in &step.act_effect {
        if bare
            && let Some((target_id, count)) = is_bare_ex_point_gain(effect, def_uids)
            && !dead.contains(&target_id)
        {
            out.extend(std::iter::repeat_n(target_id, count));
        }
        if let Some(nested) = effect.fight_step.as_ref() {
            collect_bare_cleanup_ex_points(nested, def_uids, dead, out);
        }
    }
}

fn push_unique_uids(target: &mut Vec<i64>, uids: impl IntoIterator<Item = i64>) {
    for uid in uids {
        if !target.contains(&uid) {
            target.push(uid);
        }
    }
}

fn is_pre_cast_ex_point_step(
    step: &FightStep,
    next_step: Option<&FightStep>,
    def_uids: &HashSet<i64>,
    ultimates: &HashSet<CardKey>,
) -> bool {
    let Some(next) = next_step else {
        return false;
    };
    if next.act_type != Some(sonettobuf::fight_step::ActType::Skill as i32) {
        return false;
    }
    let Some(caster_uid) = next.from_id else {
        return false;
    };
    if let Some(skill_id) = next.act_id
        && ultimates.contains(&CardKey {
            uid: caster_uid,
            skill_id,
        })
    {
        return false;
    }
    let [effect] = step.act_effect.as_slice() else {
        return false;
    };
    matches!(
        is_bare_ex_point_gain(effect, def_uids),
        Some((target_id, _)) if target_id == caster_uid
    )
}

#[cfg(test)]
fn observe_round(steps: &[FightStep], def_uids: &HashSet<i64>) -> RoundObservation {
    observe_round_with_ultimates(steps, def_uids, &HashSet::new())
}

fn has_defender_change_hero(step: &FightStep, def_uids: &HashSet<i64>) -> bool {
    step.act_effect.iter().any(|effect| {
        (effect.effect_type == Some(EffectType::Changehero as i32)
            && effect
                .entity
                .as_ref()
                .and_then(|entity| entity.uid)
                .is_some_and(|uid| def_uids.contains(&uid)))
            || effect
                .fight_step
                .as_ref()
                .is_some_and(|nested| has_defender_change_hero(nested, def_uids))
    })
}

fn observe_round_with_ultimates(
    steps: &[FightStep],
    def_uids: &HashSet<i64>,
    ultimates: &HashSet<CardKey>,
) -> RoundObservation {
    let mut obs = RoundObservation::default();
    for (index, step) in steps.iter().enumerate() {
        let bare = is_bare_effect_step(step);
        if !obs.seen_sre1 {
            if !obs.seen_dpc2 {
                if has_defender_change_hero(step, def_uids) {
                    obs.reserve_entered_before_pre_ai = true;
                }
                let mut entered = HashSet::new();
                collect_entered_defender_uids(std::slice::from_ref(step), def_uids, &mut entered);
                push_unique_uids(&mut obs.entered_before_pre_ai, entered);
                let mut transformed = Vec::new();
                collect_transformed_defender_uids(step, def_uids, &mut transformed);
                if !transformed.is_empty() {
                    push_unique_uids(&mut obs.transformed_before_sre1, transformed);
                }
                let mut removed = Vec::new();
                collect_removed_defenders(step, def_uids, &mut removed);
                if !removed.is_empty() {
                    push_unique_uids(&mut obs.dead_before_ai, removed);
                    obs.in_cleanup_window = true;
                    let dead: HashSet<i64> = obs.dead_before_ai.iter().copied().collect();
                    collect_bare_cleanup_ex_points(step, def_uids, &dead, &mut obs.cleanup_merges);
                    continue;
                }
                if obs.in_cleanup_window {
                    let only_bare_ex = bare
                        && !step.act_effect.is_empty()
                        && !is_pre_cast_ex_point_step(
                            step,
                            steps.get(index + 1),
                            def_uids,
                            ultimates,
                        )
                        && step
                            .act_effect
                            .iter()
                            .all(|effect| is_bare_ex_point_gain(effect, def_uids).is_some());
                    if only_bare_ex {
                        for effect in &step.act_effect {
                            if let Some((target_id, count)) =
                                is_bare_ex_point_gain(effect, def_uids)
                                && !obs.dead_before_ai.contains(&target_id)
                            {
                                obs.cleanup_merges
                                    .extend(std::iter::repeat_n(target_id, count));
                            }
                        }
                        continue;
                    }
                    obs.in_cleanup_window = false;
                }
            } else {
                if obs.in_pre_ai_refill_window {
                    let only_bare_ex = bare
                        && !step.act_effect.is_empty()
                        && !is_pre_cast_ex_point_step(
                            step,
                            steps.get(index + 1),
                            def_uids,
                            ultimates,
                        )
                        && step
                            .act_effect
                            .iter()
                            .all(|effect| is_bare_ex_point_gain(effect, def_uids).is_some());
                    if only_bare_ex {
                        for effect in &step.act_effect {
                            if let Some((target_id, count)) =
                                is_bare_ex_point_gain(effect, def_uids)
                                && !obs.dead_before_ai.contains(&target_id)
                            {
                                obs.pre_ai_refill_merges
                                    .extend(std::iter::repeat_n(target_id, count));
                            }
                        }
                        continue;
                    }
                    obs.in_pre_ai_refill_window = false;
                }
                let mut transformed = Vec::new();
                collect_transformed_defender_uids(step, def_uids, &mut transformed);
                if !transformed.is_empty() {
                    push_unique_uids(&mut obs.transformed_during_ai, transformed);
                }
                let mut removed = Vec::new();
                collect_removed_defenders(step, def_uids, &mut removed);
                if !removed.is_empty() {
                    push_unique_uids(&mut obs.dead_during_ai, removed);
                    obs.in_during_ai_cleanup_window = true;
                    let dead: HashSet<i64> = obs
                        .dead_before_ai
                        .iter()
                        .chain(&obs.dead_during_ai)
                        .copied()
                        .collect();
                    collect_bare_cleanup_ex_points(
                        step,
                        def_uids,
                        &dead,
                        &mut obs.cleanup_merges_during_ai,
                    );
                    continue;
                }
                if obs.in_during_ai_cleanup_window {
                    let only_bare_ex = bare
                        && !step.act_effect.is_empty()
                        && !is_pre_cast_ex_point_step(
                            step,
                            steps.get(index + 1),
                            def_uids,
                            ultimates,
                        )
                        && step
                            .act_effect
                            .iter()
                            .all(|effect| is_bare_ex_point_gain(effect, def_uids).is_some());
                    if only_bare_ex {
                        for effect in &step.act_effect {
                            if let Some((target_id, count)) =
                                is_bare_ex_point_gain(effect, def_uids)
                                && !obs.dead_before_ai.contains(&target_id)
                                && !obs.dead_during_ai.contains(&target_id)
                            {
                                obs.cleanup_merges_during_ai
                                    .extend(std::iter::repeat_n(target_id, count));
                            }
                        }
                        continue;
                    }
                    obs.in_during_ai_cleanup_window = false;
                }
            }
        } else if !obs.seen_post_clear_deck {
            let mut transformed = Vec::new();
            collect_transformed_defender_uids(step, def_uids, &mut transformed);
            if !transformed.is_empty() {
                push_unique_uids(&mut obs.transformed_after_sre1, transformed);
            }
            let mut removed = Vec::new();
            collect_removed_defenders(step, def_uids, &mut removed);
            if !removed.is_empty() {
                push_unique_uids(&mut obs.dead_after_sre1, removed);
                obs.in_post_sre_cleanup_window = true;
                let dead: HashSet<i64> = obs
                    .dead_before_ai
                    .iter()
                    .chain(&obs.dead_during_ai)
                    .chain(&obs.dead_after_sre1)
                    .copied()
                    .collect();
                collect_bare_cleanup_ex_points(
                    step,
                    def_uids,
                    &dead,
                    &mut obs.post_sre_cleanup_merges,
                );
                continue;
            }
            if obs.in_post_sre_cleanup_window {
                let only_bare_ex = bare
                    && !step.act_effect.is_empty()
                    && step
                        .act_effect
                        .iter()
                        .all(|effect| is_bare_ex_point_gain(effect, def_uids).is_some());
                if only_bare_ex {
                    for effect in &step.act_effect {
                        if let Some((target_id, count)) = is_bare_ex_point_gain(effect, def_uids)
                            && !obs.dead_before_ai.contains(&target_id)
                            && !obs.dead_during_ai.contains(&target_id)
                            && !obs.dead_after_sre1.contains(&target_id)
                        {
                            obs.post_sre_cleanup_merges
                                .extend(std::iter::repeat_n(target_id, count));
                        }
                    }
                    continue;
                }
                obs.in_post_sre_cleanup_window = false;
            }
        }
        if obs.seen_post_clear_deck && !obs.seen_post_deck_end {
            let only_bare_ex = bare
                && !step.act_effect.is_empty()
                && step
                    .act_effect
                    .iter()
                    .all(|effect| is_bare_ex_point_gain(effect, def_uids).is_some());
            if only_bare_ex {
                for effect in &step.act_effect {
                    if let Some((target_id, count)) = is_bare_ex_point_gain(effect, def_uids) {
                        obs.deck_merges
                            .extend(std::iter::repeat_n(target_id, count));
                    }
                }
                continue;
            }
            obs.seen_post_deck_end = true;
        }
        for effect in &step.act_effect {
            let effect_type = effect.effect_type.unwrap_or_default();
            if effect_type == EffectType::Devicepowerclear as i32
                && effect.team_type == Some(2)
                && !obs.seen_sre1
            {
                obs.seen_dpc2 = true;
                obs.in_cleanup_window = false;
                obs.in_pre_ai_refill_window = true;
            } else if effect_type == EffectType::Smallroundend as i32
                && effect.effect_num == Some(1)
            {
                obs.seen_sre1 = true;
                obs.in_cleanup_window = false;
                obs.in_pre_ai_refill_window = false;
                obs.in_during_ai_cleanup_window = false;
            } else if effect_type == EffectType::Clearuniversalcard as i32 {
                obs.seen_clear = true;
            } else if effect_type == EffectType::Carddecknum as i32 && obs.seen_clear {
                obs.seen_post_clear_deck = true;
                obs.in_post_sre_cleanup_window = false;
            } else if bare
                && obs.seen_sre1
                && !obs.seen_clear
                && let Some((target_id, count)) = is_bare_ex_point_gain(effect, def_uids)
            {
                obs.sre1_merges
                    .extend(std::iter::repeat_n(target_id, count));
            }
        }
    }
    obs
}

fn compose(
    hand: &[CardKey],
    rank_up: &HashMap<CardKey, i32>,
    alive: &HashSet<i64>,
) -> (Vec<CardKey>, Vec<i64>) {
    let mut cards = hand.to_vec();
    let mut owners = Vec::new();
    let mut index = 0;
    while index + 1 < cards.len() {
        let left = cards[index];
        if alive.contains(&left.uid)
            && left == cards[index + 1]
            && let Some(&next_skill) = rank_up.get(&left)
        {
            cards[index] = CardKey {
                uid: left.uid,
                skill_id: next_skill,
            };
            cards.remove(index + 1);
            owners.push(left.uid);
            index = index.saturating_sub(1);
        } else {
            index += 1;
        }
    }
    (cards, owners)
}

fn finish_after_pre_ai(
    spec: &WaveSpec,
    initial_slots: &[(CardKey, bool)],
    initial_alive: &HashSet<i64>,
    round: &RoundTarget,
) -> Option<Vec<CardKey>> {
    let (mut post_sre, alive_now, sre_merges) =
        settle_after_ai_actions(spec, initial_slots, initial_alive, round)?;
    if sre_merges != round.sre1_merges {
        return None;
    }
    if !finish_post_sre_cleanup(spec, &mut post_sre, &alive_now, round) {
        return None;
    }
    Some(post_sre)
}

fn settle_after_ai_actions(
    spec: &WaveSpec,
    initial_slots: &[(CardKey, bool)],
    initial_alive: &HashSet<i64>,
    round: &RoundTarget,
) -> Option<(Vec<CardKey>, HashSet<i64>, Vec<i64>)> {
    let mut alive_now = initial_alive.clone();
    let mut slots = initial_slots.to_vec();
    let mut during_ai_merges = Vec::new();
    for &dead_uid in &round.dead_during_ai {
        alive_now.remove(&dead_uid);
        slots.retain(|&(card, pinned)| card.uid != dead_uid || pinned);
        let (next_slots, merges) = compose_tagged(&slots, &spec.rank_up, &alive_now);
        slots = next_slots;
        during_ai_merges.extend(merges);
    }
    if during_ai_merges != round.cleanup_merges_during_ai {
        return None;
    }
    for &transformed_uid in &round.transformed_during_ai {
        slots.retain(|&(card, _)| card.uid != transformed_uid);
    }
    let after_remove: Vec<CardKey> = slots
        .into_iter()
        .filter_map(|(card, pinned)| (!pinned && alive_now.contains(&card.uid)).then_some(card))
        .collect();
    let (post_sre, sre_merges) = compose(&after_remove, &spec.rank_up, &alive_now);
    let sre_merges: Vec<i64> = sre_merges
        .into_iter()
        .filter(|uid| !round.post_ai_capped_uids.contains(uid))
        .collect();
    Some((post_sre, alive_now, sre_merges))
}

fn finish_post_sre_cleanup(
    spec: &WaveSpec,
    post_sre: &mut Vec<CardKey>,
    initial_alive: &HashSet<i64>,
    round: &RoundTarget,
) -> bool {
    let mut alive_now = initial_alive.clone();
    if !round.dead_after_sre1.is_empty() {
        let mut post_sre_merges = Vec::new();
        for &dead_uid in &round.dead_after_sre1 {
            alive_now.remove(&dead_uid);
            post_sre.retain(|card| card.uid != dead_uid);
            let (composed, merges) = compose(post_sre, &spec.rank_up, &alive_now);
            *post_sre = composed;
            post_sre_merges.extend(
                merges
                    .into_iter()
                    .filter(|uid| !round.post_ai_capped_uids.contains(uid)),
            );
        }
        if post_sre_merges != round.post_sre_cleanup_merges {
            return false;
        }
    }
    for &transformed_uid in &round.transformed_after_sre1 {
        post_sre.retain(|card| card.uid != transformed_uid);
    }
    post_sre.retain(|card| round.alive_after.contains(&card.uid));
    true
}

#[allow(clippy::too_many_arguments)]
fn deferred_sre1_refill_dfs(
    spec: &WaveSpec,
    pool: &[CardKey],
    existing: &[CardKey],
    alive_now: &HashSet<i64>,
    round: &RoundTarget,
    want_merges: &[i64],
    remaining_draws: usize,
    reduced_prefix: &[CardKey],
    merge_index: usize,
    prefix: &mut Vec<CardKey>,
    memo: &mut HashSet<(Vec<CardKey>, usize, usize)>,
    remaining_visits: &mut usize,
) -> Option<(Vec<CardKey>, Vec<CardKey>)> {
    if remaining_draws == 0 {
        let mut full = Vec::with_capacity(reduced_prefix.len() + existing.len());
        full.extend_from_slice(reduced_prefix);
        full.extend_from_slice(existing);
        let (mut composed, tail_owners) = compose(&full, &spec.rank_up, alive_now);
        let tail_owners: Vec<i64> = tail_owners
            .into_iter()
            .filter(|uid| !round.post_ai_capped_uids.contains(uid))
            .collect();
        if merge_index + tail_owners.len() != want_merges.len()
            || want_merges[merge_index..] != tail_owners[..]
        {
            return None;
        }
        if !finish_post_sre_cleanup(spec, &mut composed, alive_now, round) {
            return None;
        }
        let draws = prefix.iter().rev().copied().collect();
        return Some((composed, draws));
    }
    if *remaining_visits == 0
        || memo.len() >= MAX_REFILL_VISITS
        || !memo.insert((reduced_prefix.to_vec(), remaining_draws, merge_index))
    {
        return None;
    }
    *remaining_visits -= 1;
    let left_edge = reduced_prefix.last().copied();
    let right_edge = (remaining_draws == 1)
        .then(|| existing.first().copied())
        .flatten();
    let mut ordered = pool.to_vec();
    ordered.sort_by_key(|&card| {
        let mut score = 0_i32;
        if let Some(&want_owner) = want_merges.get(merge_index) {
            if card.uid == want_owner && (left_edge == Some(card) || right_edge == Some(card)) {
                score -= 10;
            } else if card.uid == want_owner {
                score -= 5;
            }
        } else if (left_edge == Some(card) || right_edge == Some(card))
            && let Some(&up) = spec.rank_up.get(&card)
        {
            if round.post_ai_capped_uids.contains(&card.uid)
                && round.next_ai.contains(&CardKey {
                    uid: card.uid,
                    skill_id: up,
                })
            {
                score -= 10;
            } else {
                score += 20;
            }
        }
        if let Some(&up) = spec.rank_up.get(&card)
            && round.next_ai.contains(&CardKey {
                uid: card.uid,
                skill_id: up,
            })
        {
            score -= 6;
        } else if round.next_ai.contains(&card) {
            score -= 3;
        }
        score
    });
    for card in ordered {
        let mut next_reduced = Vec::with_capacity(reduced_prefix.len() + 1);
        next_reduced.extend_from_slice(reduced_prefix);
        next_reduced.push(card);
        let (next_reduced, owners) = compose(&next_reduced, &spec.rank_up, alive_now);
        let owners: Vec<i64> = owners
            .into_iter()
            .filter(|uid| !round.post_ai_capped_uids.contains(uid))
            .collect();
        let next_merge_index = merge_index + owners.len();
        if next_merge_index > want_merges.len()
            || want_merges[merge_index..next_merge_index] != owners[..]
        {
            continue;
        }
        prefix.push(card);
        if let Some(found) = deferred_sre1_refill_dfs(
            spec,
            pool,
            existing,
            alive_now,
            round,
            want_merges,
            remaining_draws - 1,
            &next_reduced,
            next_merge_index,
            prefix,
            memo,
            remaining_visits,
        ) {
            return Some(found);
        }
        prefix.pop();
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn pre_ai_refill_dfs(
    spec: &WaveSpec,
    pre_ai_pool: &[CardKey],
    slots: &[(CardKey, bool)],
    alive_now: &HashSet<i64>,
    round: &RoundTarget,
    remaining_draws: usize,
    reduced_prefix: &[CardKey],
    merge_index: usize,
    prefix: &mut Vec<CardKey>,
    memo: &mut HashSet<(Vec<CardKey>, usize, usize)>,
    remaining_visits: &mut usize,
) -> Option<(Vec<CardKey>, Vec<CardKey>)> {
    if remaining_draws == 0 {
        let mut full = Vec::with_capacity(reduced_prefix.len() + slots.len());
        full.extend(reduced_prefix.iter().copied().map(|card| (card, false)));
        full.extend_from_slice(slots);
        let (composed_slots, tail_owners) = compose_tagged(&full, &spec.rank_up, alive_now);
        let tail_owners: Vec<i64> = tail_owners
            .into_iter()
            .filter(|uid| !round.pre_ai_capped_uids.contains(uid))
            .collect();
        if merge_index + tail_owners.len() != round.pre_ai_refill_merges.len()
            || round.pre_ai_refill_merges[merge_index..] != tail_owners[..]
        {
            return None;
        }
        let post_sre = finish_after_pre_ai(spec, &composed_slots, alive_now, round)?;
        let draws = prefix.iter().rev().copied().collect();
        return Some((post_sre, draws));
    }
    if *remaining_visits == 0
        || memo.len() >= MAX_REFILL_VISITS
        || !memo.insert((reduced_prefix.to_vec(), remaining_draws, merge_index))
    {
        return None;
    }
    *remaining_visits -= 1;
    let left_edge = reduced_prefix.last().copied();
    let right_edge = (remaining_draws == 1)
        .then(|| slots.first().map(|&(card, _)| card))
        .flatten();
    let mut ordered = pre_ai_pool.to_vec();
    ordered.sort_by_key(|&card| {
        let mut score = 0_i32;
        if let Some(&want_owner) = round.pre_ai_refill_merges.get(merge_index) {
            if card.uid == want_owner && (left_edge == Some(card) || right_edge == Some(card)) {
                score -= 10;
            } else if card.uid == want_owner {
                score -= 5;
            }
        } else if (left_edge == Some(card) || right_edge == Some(card))
            && let Some(&up) = spec.rank_up.get(&card)
        {
            if round.pre_ai_capped_uids.contains(&card.uid)
                && round.next_ai.contains(&CardKey {
                    uid: card.uid,
                    skill_id: up,
                })
            {
                score -= 10;
            } else {
                score += 20;
            }
        }
        if !round.sre1_merges.is_empty() && round.sre1_merges.contains(&card.uid) {
            score -= 4;
        }
        score
    });
    for card in ordered {
        let mut next_reduced = Vec::with_capacity(reduced_prefix.len() + 1);
        next_reduced.extend_from_slice(reduced_prefix);
        next_reduced.push(card);
        let (next_reduced, owners) = compose(&next_reduced, &spec.rank_up, alive_now);
        let owners: Vec<i64> = owners
            .into_iter()
            .filter(|uid| !round.pre_ai_capped_uids.contains(uid))
            .collect();
        let next_merge_index = merge_index + owners.len();
        if next_merge_index > round.pre_ai_refill_merges.len()
            || round.pre_ai_refill_merges[merge_index..next_merge_index] != owners[..]
        {
            continue;
        }
        prefix.push(card);
        if let Some(found) = pre_ai_refill_dfs(
            spec,
            pre_ai_pool,
            slots,
            alive_now,
            round,
            remaining_draws - 1,
            &next_reduced,
            next_merge_index,
            prefix,
            memo,
            remaining_visits,
        ) {
            return Some(found);
        }
        prefix.pop();
    }
    None
}

fn simulate_pre_ai_and_sre1(
    spec: &WaveSpec,
    hand: &[CardKey],
    chosen: &[Option<usize>],
    round: &RoundTarget,
    prev_alive: &HashSet<i64>,
    remaining_visits: &mut usize,
) -> Option<(Vec<CardKey>, Vec<CardKey>)> {
    let pinned_positions: HashSet<usize> = chosen.iter().flatten().copied().collect();
    let mut alive_now: HashSet<i64> = prev_alive.clone();
    let mut slots: Vec<(CardKey, bool)> = hand
        .iter()
        .enumerate()
        .map(|(idx, &card)| (card, pinned_positions.contains(&idx)))
        .collect();
    let mut cleanup_merges = Vec::new();
    for &dead_uid in &round.dead_before_ai {
        alive_now.remove(&dead_uid);
        slots.retain(|&(card, pinned)| card.uid != dead_uid || pinned);
        let (next_slots, merges) = compose_tagged(&slots, &spec.rank_up, &alive_now);
        slots = next_slots;
        cleanup_merges.extend(
            merges
                .into_iter()
                .filter(|uid| !round.pre_ai_capped_uids.contains(uid)),
        );
    }
    if cleanup_merges != round.cleanup_merges {
        return None;
    }
    for &transformed_uid in &round.transformed_before_sre1 {
        slots.retain(|&(card, _)| card.uid != transformed_uid);
    }
    alive_now.extend(&round.entered_before_pre_ai);

    if round.reserve_entered_before_pre_ai {
        if !round.pre_ai_refill_merges.is_empty() {
            return None;
        }
        let (mut post_sre, alive_after_ai, settlement_merges) =
            settle_after_ai_actions(spec, &slots, &alive_now, round)?;
        if settlement_merges.len() > round.sre1_merges.len()
            || round.sre1_merges[..settlement_merges.len()] != settlement_merges[..]
        {
            return None;
        }
        let want_refill_merges = &round.sre1_merges[settlement_merges.len()..];
        let deficit_b = DEFENDER_HAND_SIZE.saturating_sub(post_sre.len());
        let sre1_pool: Vec<CardKey> = round
            .refill_pool
            .iter()
            .copied()
            .filter(|card| alive_after_ai.contains(&card.uid))
            .collect();
        if deficit_b == 0 || sre1_pool.is_empty() {
            if !want_refill_merges.is_empty() {
                return None;
            }
            if !finish_post_sre_cleanup(spec, &mut post_sre, &alive_after_ai, round) {
                return None;
            }
            return Some((post_sre, Vec::new()));
        }
        let mut prefix = Vec::with_capacity(deficit_b);
        let mut memo = HashSet::new();
        return deferred_sre1_refill_dfs(
            spec,
            &sre1_pool,
            &post_sre,
            &alive_after_ai,
            round,
            want_refill_merges,
            deficit_b,
            &[],
            0,
            &mut prefix,
            &mut memo,
            remaining_visits,
        );
    }

    let deficit_a = if round.seen_dpc2 {
        DEFENDER_HAND_SIZE.saturating_sub(slots.len())
    } else {
        0
    };
    if deficit_a == 0 {
        if !round.pre_ai_refill_merges.is_empty() {
            return None;
        }
        return finish_after_pre_ai(spec, &slots, &alive_now, round)
            .map(|post_sre| (post_sre, Vec::new()));
    }
    let pre_ai_pool: Vec<CardKey> = round
        .refill_pool
        .iter()
        .copied()
        .filter(|card| alive_now.contains(&card.uid))
        .collect();
    if pre_ai_pool.is_empty() {
        if !round.pre_ai_refill_merges.is_empty() {
            return None;
        }
        return finish_after_pre_ai(spec, &slots, &alive_now, round)
            .map(|post_sre| (post_sre, Vec::new()));
    }
    let mut prefix = Vec::with_capacity(deficit_a);
    let mut memo = HashSet::new();
    pre_ai_refill_dfs(
        spec,
        &pre_ai_pool,
        &slots,
        &alive_now,
        round,
        deficit_a,
        &[],
        0,
        &mut prefix,
        &mut memo,
        remaining_visits,
    )
}

fn compose_tagged(
    hand: &[(CardKey, bool)],
    rank_up: &HashMap<CardKey, i32>,
    alive: &HashSet<i64>,
) -> (Vec<(CardKey, bool)>, Vec<i64>) {
    let mut cards = hand.to_vec();
    let mut owners = Vec::new();
    let mut index = 0;
    while index + 1 < cards.len() {
        let (left, left_pinned) = cards[index];
        let (right, right_pinned) = cards[index + 1];
        if alive.contains(&left.uid)
            && left == right
            && let Some(&next_skill) = rank_up.get(&left)
        {
            cards[index] = (
                CardKey {
                    uid: left.uid,
                    skill_id: next_skill,
                },
                left_pinned || right_pinned,
            );
            cards.remove(index + 1);
            owners.push(left.uid);
            index = index.saturating_sub(1);
        } else {
            index += 1;
        }
    }
    (cards, owners)
}

fn can_satisfy_next_round_merges(
    spec: &WaveSpec,
    hand: &[CardKey],
    next: &RoundTarget,
    alive_now: &HashSet<i64>,
    remaining_visits: &mut usize,
) -> bool {
    let mut choices = Vec::new();
    collect_play_indices(
        hand,
        &next.played,
        &spec.ultimates,
        0,
        &mut Vec::new(),
        &mut choices,
    );
    choices.iter().any(|chosen| {
        if *remaining_visits == 0 {
            return false;
        }
        let budget = (*remaining_visits).min(64);
        let mut lookahead_visits = budget;
        let result =
            simulate_pre_ai_and_sre1(spec, hand, chosen, next, alive_now, &mut lookahead_visits);
        *remaining_visits -= budget - lookahead_visits;
        let Some((post_sre, _)) = result else {
            return false;
        };
        if next.terminal {
            return true;
        }
        let mut next_need: HashMap<CardKey, usize> = HashMap::new();
        for &key in &next.next_ai {
            if !spec.ultimates.contains(&key) && next.alive_after.contains(&key.uid) {
                *next_need.entry(key).or_default() += 1;
            }
        }
        let missing: usize = next_need
            .iter()
            .map(|(key, &required)| {
                let have = post_sre.iter().filter(|&card| card == key).count();
                required.saturating_sub(have)
            })
            .sum();
        let draw_capacity = DEFENDER_HAND_SIZE.saturating_sub(post_sre.len());
        missing <= draw_capacity
    })
}

fn solve_wave(
    spec: &WaveSpec,
    opening_merges: &[i64],
    rounds: &[RoundTarget],
) -> Option<AiHandReplayPlan> {
    let candidates = opening_candidates(spec, opening_merges, &rounds[0]);
    let mut remaining_visits = MAX_WAVE_VISITS;
    for opening in candidates.into_iter().take(MAX_OPENING_ATTEMPTS) {
        if remaining_visits == 0 {
            break;
        }
        let (composed_opening, merges) = compose(&opening, &spec.rank_up, &spec.initial_uids);
        if merges != opening_merges {
            continue;
        }
        if let Some((opening_indices, round_plans)) = solve_from_round(
            spec,
            rounds,
            0,
            &composed_opening,
            &spec.initial_uids,
            &mut remaining_visits,
        ) {
            return Some(AiHandReplayPlan {
                opening_hand: opening.into_iter().map(card_info).collect(),
                opening_play_indices: opening_indices,
                rounds: round_plans,
            });
        }
    }
    None
}

fn solve_from_round(
    spec: &WaveSpec,
    rounds: &[RoundTarget],
    round_index: usize,
    hand: &[CardKey],
    prev_alive: &HashSet<i64>,
    remaining_visits: &mut usize,
) -> Option<(Vec<Option<usize>>, Vec<AiHandRoundPlan>)> {
    if round_index >= rounds.len() {
        return Some((Vec::new(), Vec::new()));
    }
    if *remaining_visits == 0 {
        return None;
    }
    let round = &rounds[round_index];
    let mut index_choices = Vec::new();
    collect_play_indices(
        hand,
        &round.played,
        &spec.ultimates,
        0,
        &mut Vec::new(),
        &mut index_choices,
    );
    let mut tried_post_sre = HashSet::new();
    for chosen in index_choices {
        if *remaining_visits == 0 {
            return None;
        }
        let Some((post_sre, pre_ai_draws)) =
            simulate_pre_ai_and_sre1(spec, hand, &chosen, round, prev_alive, remaining_visits)
        else {
            continue;
        };
        if !tried_post_sre.insert(post_sre.clone()) {
            continue;
        }
        if round.terminal || round_index + 1 == rounds.len() {
            if round.terminal {
                return Some((
                    chosen,
                    vec![AiHandRoundPlan {
                        draws: pre_ai_draws.into_iter().map(card_info).collect(),
                        next_play_indices: Vec::new(),
                    }],
                ));
            }
            let empty_tried = HashSet::new();
            if let Some((_, deck_draws)) =
                find_refill(spec, &post_sre, round, None, &empty_tried, remaining_visits)
            {
                let draws = pre_ai_draws
                    .into_iter()
                    .chain(deck_draws)
                    .map(card_info)
                    .collect();
                return Some((
                    chosen,
                    vec![AiHandRoundPlan {
                        draws,
                        next_play_indices: Vec::new(),
                    }],
                ));
            }
            continue;
        }
        let next_round = rounds.get(round_index + 1);
        let mut tried_refills = HashSet::new();
        for _ in 0..MAX_REFILL_ALTERNATIVES {
            let Some((refilled, deck_draws)) = find_refill(
                spec,
                &post_sre,
                round,
                next_round,
                &tried_refills,
                remaining_visits,
            ) else {
                break;
            };
            tried_refills.insert(refilled.clone());
            if let Some((next_indices, mut rest)) = solve_from_round(
                spec,
                rounds,
                round_index + 1,
                &refilled,
                &round.alive_after,
                remaining_visits,
            ) {
                let draws = pre_ai_draws
                    .into_iter()
                    .chain(deck_draws)
                    .map(card_info)
                    .collect();
                let mut plans = Vec::with_capacity(1 + rest.len());
                plans.push(AiHandRoundPlan {
                    draws,
                    next_play_indices: next_indices,
                });
                plans.append(&mut rest);
                return Some((chosen, plans));
            }
        }
    }
    None
}

fn collect_play_indices(
    hand: &[CardKey],
    played: &[CardKey],
    ultimates: &HashSet<CardKey>,
    slot: usize,
    current: &mut Vec<Option<usize>>,
    out: &mut Vec<Vec<Option<usize>>>,
) {
    if out.len() >= 128 {
        return;
    }
    if slot == played.len() {
        out.push(current.clone());
        return;
    }
    let key = played[slot];
    if ultimates.contains(&key) {
        current.push(None);
        collect_play_indices(hand, played, ultimates, slot + 1, current, out);
        current.pop();
        return;
    }
    let mut matched = false;
    for (idx, &candidate) in hand.iter().enumerate() {
        if candidate == key && !current.contains(&Some(idx)) {
            matched = true;
            current.push(Some(idx));
            collect_play_indices(hand, played, ultimates, slot + 1, current, out);
            current.pop();
        }
    }
    if !matched {
        // Prepared or special AI skills not dealt into ai_hand.
        current.push(None);
        collect_play_indices(hand, played, ultimates, slot + 1, current, out);
        current.pop();
    }
}

fn find_refill(
    spec: &WaveSpec,
    hand: &[CardKey],
    round: &RoundTarget,
    next_round: Option<&RoundTarget>,
    tried_refills: &HashSet<Vec<CardKey>>,
    remaining_visits: &mut usize,
) -> Option<(Vec<CardKey>, Vec<CardKey>)> {
    let alive_uids = &round.alive_after;
    let want_deck = &round.deck_merges;
    let next_ai = &round.next_ai;
    let alive_pool: Vec<CardKey> = round
        .refill_pool
        .iter()
        .copied()
        .filter(|card| alive_uids.contains(&card.uid))
        .collect();
    if alive_pool.is_empty() {
        return (want_deck.is_empty() && !tried_refills.contains(hand))
            .then(|| (hand.to_vec(), Vec::new()));
    }
    let mut need_counts: HashMap<CardKey, usize> = HashMap::new();
    for &key in next_ai {
        if !spec.ultimates.contains(&key) && alive_uids.contains(&key.uid) {
            *need_counts.entry(key).or_default() += 1;
        }
    }
    let deficit = DEFENDER_HAND_SIZE.saturating_sub(hand.len());
    let mut memo = HashSet::new();
    let mut prefix = Vec::with_capacity(deficit);
    refill_dfs(
        spec,
        &alive_pool,
        want_deck,
        &round.post_ai_capped_uids,
        &need_counts,
        alive_uids,
        next_round,
        tried_refills,
        hand,
        deficit,
        &[],
        0,
        &mut prefix,
        &mut memo,
        remaining_visits,
    )
}

#[allow(clippy::too_many_arguments)]
fn refill_dfs(
    spec: &WaveSpec,
    alive_pool: &[CardKey],
    want_deck: &[i64],
    capped_uids: &HashSet<i64>,
    need_counts: &HashMap<CardKey, usize>,
    alive_uids: &HashSet<i64>,
    next_round: Option<&RoundTarget>,
    tried_refills: &HashSet<Vec<CardKey>>,
    hand: &[CardKey],
    remaining_draws: usize,
    reduced_prefix: &[CardKey],
    merge_index: usize,
    prefix: &mut Vec<CardKey>,
    memo: &mut HashSet<(Vec<CardKey>, usize, usize)>,
    remaining_visits: &mut usize,
) -> Option<(Vec<CardKey>, Vec<CardKey>)> {
    if remaining_draws == 0 {
        let mut full = Vec::with_capacity(reduced_prefix.len() + hand.len());
        full.extend_from_slice(reduced_prefix);
        full.extend_from_slice(hand);
        let (composed, tail_owners) = compose(&full, &spec.rank_up, alive_uids);
        let tail_owners: Vec<i64> = tail_owners
            .into_iter()
            .filter(|uid| !capped_uids.contains(uid))
            .collect();
        if merge_index + tail_owners.len() == want_deck.len()
            && want_deck[merge_index..] == tail_owners[..]
            && !tried_refills.contains(&composed)
            && satisfies_counts(&composed, need_counts)
            && next_round.is_none_or(|next| {
                can_satisfy_next_round_merges(spec, &composed, next, alive_uids, remaining_visits)
            })
        {
            let draws = prefix.iter().rev().copied().collect();
            return Some((composed, draws));
        }
        return None;
    }
    if *remaining_visits == 0
        || memo.len() >= MAX_REFILL_VISITS
        || !memo.insert((reduced_prefix.to_vec(), remaining_draws, merge_index))
    {
        return None;
    }
    *remaining_visits -= 1;
    let left_edge = reduced_prefix.last().copied();
    let right_edge = (remaining_draws == 1)
        .then(|| hand.first().copied())
        .flatten();
    let mut ordered = alive_pool.to_vec();
    ordered.sort_by_key(|&card| {
        let mut score = 0_i32;
        if let Some(&want_owner) = want_deck.get(merge_index) {
            if card.uid == want_owner && (left_edge == Some(card) || right_edge == Some(card)) {
                score -= 10;
            } else if card.uid == want_owner {
                score -= 5;
            }
        } else if (left_edge == Some(card) || right_edge == Some(card))
            && let Some(&up) = spec.rank_up.get(&card)
        {
            let needed_rank_up = CardKey {
                uid: card.uid,
                skill_id: up,
            };
            if capped_uids.contains(&card.uid)
                && (need_counts.contains_key(&needed_rank_up)
                    || next_round.is_some_and(|next| next.next_ai.contains(&needed_rank_up)))
            {
                score -= 10;
            } else {
                score += 20;
            }
        }
        if let Some(next) = next_round {
            if !next.cleanup_merges.is_empty() {
                if next.cleanup_merges.contains(&card.uid) {
                    score -= 4;
                } else if next.dead_before_ai.contains(&card.uid) {
                    score -= 2;
                }
            }
            if !next.sre1_merges.is_empty() && next.sre1_merges.contains(&card.uid) {
                if hand.get(1) == Some(&card)
                    && right_edge.is_some_and(|mid| mid != card && need_counts.contains_key(&mid))
                {
                    score -= 8;
                } else if spec.rank_up.get(&card).is_some_and(|&up| {
                    next.next_ai.contains(&CardKey {
                        uid: card.uid,
                        skill_id: up,
                    })
                }) {
                    score -= 5;
                } else {
                    score -= 4;
                }
            }
        }
        let have = reduced_prefix
            .iter()
            .chain(hand)
            .filter(|&&c| c == card)
            .count();
        if need_counts.get(&card).copied().unwrap_or(0) > have {
            score -= 3;
        } else if next_round.is_some_and(|next| next.next_ai.contains(&card)) && have == 0 {
            score -= 1;
        } else {
            score += have as i32;
        }
        score
    });
    for card in ordered {
        let mut next_reduced = Vec::with_capacity(reduced_prefix.len() + 1);
        next_reduced.extend_from_slice(reduced_prefix);
        next_reduced.push(card);
        let (next_reduced, owners) = compose(&next_reduced, &spec.rank_up, alive_uids);
        let owners: Vec<i64> = owners
            .into_iter()
            .filter(|uid| !capped_uids.contains(uid))
            .collect();
        let next_merge_index = merge_index + owners.len();
        if next_merge_index > want_deck.len()
            || want_deck[merge_index..next_merge_index] != owners[..]
        {
            continue;
        }
        prefix.push(card);
        if let Some(found) = refill_dfs(
            spec,
            alive_pool,
            want_deck,
            capped_uids,
            need_counts,
            alive_uids,
            next_round,
            tried_refills,
            hand,
            remaining_draws - 1,
            &next_reduced,
            next_merge_index,
            prefix,
            memo,
            remaining_visits,
        ) {
            return Some(found);
        }
        prefix.pop();
    }
    None
}

fn satisfies_counts(hand: &[CardKey], need: &HashMap<CardKey, usize>) -> bool {
    need.iter()
        .all(|(key, &required)| hand.iter().filter(|&card| card == key).count() >= required)
}

fn opening_candidates(
    spec: &WaveSpec,
    opening_merges: &[i64],
    first_round: &RoundTarget,
) -> Vec<Vec<CardKey>> {
    let mut start_need: HashMap<CardKey, usize> = HashMap::new();
    for &key in &first_round.played {
        if !spec.ultimates.contains(&key)
            && (spec.initial_pool.contains(&key)
                || spec
                    .rank_up
                    .iter()
                    .any(|(&base, &upgraded)| base.uid == key.uid && upgraded == key.skill_id))
        {
            *start_need.entry(key).or_default() += 1;
        }
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if !opening_merges.is_empty() {
        let mut current = Vec::with_capacity(DEFENDER_HAND_SIZE);
        gen_merging_opening(
            spec,
            opening_merges,
            &start_need,
            &mut current,
            &mut out,
            &mut seen,
            MAX_OPENING_ATTEMPTS,
        );
        return out;
    }

    // Strategy 1: explicit sandwiches (X, played, X) for observed R1 sre1 merges.
    if !first_round.sre1_merges.is_empty() && !start_need.is_empty() {
        if first_round.sre1_merges.len() >= 2 {
            let next_ai_set: HashSet<CardKey> = first_round.next_ai.iter().copied().collect();
            let mut base = Vec::with_capacity(DEFENDER_HAND_SIZE);
            let mut rem: std::collections::BTreeMap<CardKey, usize> =
                start_need.iter().map(|(&k, &v)| (k, v)).collect();
            build_multi_sandwiches(
                spec,
                &first_round.sre1_merges,
                &next_ai_set,
                &mut rem,
                &mut base,
                &mut out,
                &mut seen,
                2_000,
            );
        }
        let mut play_cards = Vec::new();
        for (&key, &count) in &start_need {
            for _ in 0..count {
                play_cards.push(key);
            }
        }
        let merge_owners: Vec<i64> = first_round.sre1_merges.clone();
        for &merge_owner in &merge_owners {
            for &mc in &spec.initial_pool {
                if mc.uid != merge_owner || !spec.rank_up.contains_key(&mc) {
                    continue;
                }
                for &mid in &play_cards {
                    if mid == mc {
                        continue;
                    }
                    let mut base = vec![mc, mid, mc];
                    let mut rem = start_need.clone();
                    if let Some(entry) = rem.get_mut(&mid) {
                        *entry -= 1;
                        if *entry == 0 {
                            rem.remove(&mid);
                        }
                    }
                    for (key, count) in rem {
                        for _ in 0..count {
                            if base.last() == Some(&key)
                                && spec.rank_up.contains_key(&key)
                                && let Some(&filler) =
                                    spec.initial_pool.iter().find(|&&other| other != key)
                            {
                                base.push(filler);
                            }
                            base.push(key);
                        }
                    }
                    pad_opening(spec, &mut base, &mut out, &mut seen, 4_000);
                }
            }
        }
    }

    // Strategy 2: general 0-merge opening hands containing start_need.
    let mut current = Vec::with_capacity(DEFENDER_HAND_SIZE);
    gen_opening(
        spec,
        &start_need,
        &mut current,
        &mut out,
        &mut seen,
        MAX_OPENING_ATTEMPTS,
    );
    out
}

#[allow(clippy::too_many_arguments)]
fn build_multi_sandwiches(
    spec: &WaveSpec,
    merge_owners: &[i64],
    next_ai_set: &HashSet<CardKey>,
    rem: &mut std::collections::BTreeMap<CardKey, usize>,
    base: &mut Vec<CardKey>,
    out: &mut Vec<Vec<CardKey>>,
    seen: &mut HashSet<Vec<CardKey>>,
    limit: usize,
) {
    if out.len() >= limit || base.len() > DEFENDER_HAND_SIZE {
        return;
    }
    let Some((&merge_owner, rest_owners)) = merge_owners.split_first() else {
        let mut full = base.clone();
        for (&key, &count) in rem.iter() {
            for _ in 0..count {
                if full.last() == Some(&key)
                    && spec.rank_up.contains_key(&key)
                    && let Some(&filler) = spec.initial_pool.iter().find(|&&other| other != key)
                {
                    full.push(filler);
                }
                full.push(key);
            }
        }
        pad_opening(spec, &mut full, out, seen, limit);
        return;
    };
    if base.len() + 3 > DEFENDER_HAND_SIZE {
        return;
    }
    let mut candidates: Vec<CardKey> = spec
        .initial_pool
        .iter()
        .copied()
        .filter(|mc| mc.uid == merge_owner && spec.rank_up.contains_key(mc))
        .collect();
    candidates.sort_by_key(|mc| {
        let upgraded = spec.rank_up.get(mc).map(|&skill_id| CardKey {
            uid: mc.uid,
            skill_id,
        });
        usize::from(!upgraded.is_some_and(|card| next_ai_set.contains(&card)))
    });
    let rem_keys: Vec<CardKey> = rem.keys().copied().collect();
    for mc in candidates {
        if base.last() == Some(&mc) {
            continue;
        }
        for &mid in &rem_keys {
            if mid == mc || rem.get(&mid).copied().unwrap_or(0) == 0 {
                continue;
            }
            let entry = rem.get_mut(&mid).expect("checked non-zero");
            *entry -= 1;
            let saved_len = base.len();
            base.push(mc);
            base.push(mid);
            base.push(mc);
            build_multi_sandwiches(spec, rest_owners, next_ai_set, rem, base, out, seen, limit);
            base.truncate(saved_len);
            *rem.get_mut(&mid).expect("key retained") += 1;
            if out.len() >= limit {
                return;
            }
        }
    }
}

fn pad_opening(
    spec: &WaveSpec,
    hand: &mut Vec<CardKey>,
    out: &mut Vec<Vec<CardKey>>,
    seen: &mut HashSet<Vec<CardKey>>,
    limit: usize,
) {
    if out.len() >= limit || hand.len() > DEFENDER_HAND_SIZE {
        return;
    }
    if hand.len() == DEFENDER_HAND_SIZE {
        let (_, merges) = compose(hand, &spec.rank_up, &spec.initial_uids);
        if merges.is_empty() && seen.insert(hand.clone()) {
            out.push(hand.clone());
        }
        return;
    }
    for &card in &spec.initial_pool {
        if hand.last() == Some(&card) && spec.rank_up.contains_key(&card) {
            continue;
        }
        hand.push(card);
        pad_opening(spec, hand, out, seen, limit);
        hand.pop();
        if out.len() >= limit {
            return;
        }
    }
}

fn gen_opening(
    spec: &WaveSpec,
    need: &HashMap<CardKey, usize>,
    hand: &mut Vec<CardKey>,
    out: &mut Vec<Vec<CardKey>>,
    seen: &mut HashSet<Vec<CardKey>>,
    limit: usize,
) {
    if out.len() >= limit {
        return;
    }
    if hand.len() == DEFENDER_HAND_SIZE {
        if satisfies_counts(hand, need) && seen.insert(hand.clone()) {
            out.push(hand.clone());
        }
        return;
    }
    let remaining_slots = DEFENDER_HAND_SIZE - hand.len();
    for &card in &spec.initial_pool {
        if hand.last() == Some(&card) && spec.rank_up.contains_key(&card) {
            continue;
        }
        hand.push(card);
        let missing: usize = need
            .iter()
            .map(|(key, &required)| {
                let have = hand.iter().filter(|&existing| existing == key).count();
                required.saturating_sub(have)
            })
            .sum();
        if missing < remaining_slots {
            gen_opening(spec, need, hand, out, seen, limit);
        }
        hand.pop();
        if out.len() >= limit {
            return;
        }
    }
}

fn gen_merging_opening(
    spec: &WaveSpec,
    target_merges: &[i64],
    need: &HashMap<CardKey, usize>,
    hand: &mut Vec<CardKey>,
    out: &mut Vec<Vec<CardKey>>,
    seen: &mut HashSet<Vec<CardKey>>,
    limit: usize,
) {
    if out.len() >= limit {
        return;
    }
    let (composed, merges) = compose(hand, &spec.rank_up, &spec.initial_uids);
    if merges.len() > target_merges.len() || target_merges[..merges.len()] != merges[..] {
        return;
    }
    if hand.len() == DEFENDER_HAND_SIZE {
        if merges == target_merges && satisfies_counts(&composed, need) && seen.insert(hand.clone())
        {
            out.push(hand.clone());
        }
        return;
    }
    let remaining_slots = DEFENDER_HAND_SIZE - hand.len();
    let needed_merges = target_merges.len() - merges.len();
    if remaining_slots < needed_merges {
        return;
    }
    let next_merge_owner = target_merges.get(merges.len()).copied();
    let mut ordered = spec.initial_pool.clone();
    ordered.sort_by_key(|&card| {
        let mut score = 0_i32;
        if let Some(owner) = next_merge_owner
            && card.uid == owner
            && spec.rank_up.contains_key(&card)
        {
            if hand.last() == Some(&card) {
                score -= 10;
            } else {
                score -= 5;
            }
        }
        if need.contains_key(&card) {
            score -= 2;
        }
        score
    });
    for card in ordered {
        hand.push(card);
        gen_merging_opening(spec, target_merges, need, hand, out, seen, limit);
        hand.pop();
        if out.len() >= limit {
            return;
        }
    }
}

#[cfg(test)]
mod tests;
