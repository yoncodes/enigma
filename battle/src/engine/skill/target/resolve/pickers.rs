use super::*;

pub(super) fn allies_by_status(
    pool: &TargetPool,
    source_uid: i64,
    request: &TargetRequest,
    present: bool,
) -> Vec<i64> {
    let status = request
        .raw
        .first()
        .copied()
        .map(BuffStatus::from_id)
        .unwrap_or(BuffStatus::Unknown);
    pool.field_allies(source_uid)
        .iter()
        .filter(|entity| !pool.is_special(entity.uid))
        .filter(|entity| entity.has_buff_status(status) == present)
        .map(|entity| entity.uid)
        .collect()
}

pub(super) fn logic_target(
    source_uid: i64,
    skill_id: i32,
    pool: &TargetPool,
    determinism: &mut RoundDeterminism,
    managers: Option<&BattleManagers>,
    context: TargetContext,
) -> Vec<i64> {
    if context.logic_target != 0 {
        let mut nested = context;
        nested.logic_target = 0;
        return TargetResolver::resolve(
            &TargetRequest {
                code: context.logic_target,
                raw: Vec::new(),
            },
            skill_id,
            source_uid,
            pool,
            determinism,
            managers,
            nested,
        );
    }

    if context.runtime_target_uid != 0 {
        return vec![context.runtime_target_uid];
    }

    vec![source_uid]
}

pub(super) fn runtime_target(context: TargetContext) -> Vec<i64> {
    if context.runtime_target_uid == 0 {
        Vec::new()
    } else {
        vec![context.runtime_target_uid]
    }
}

pub(super) fn event_source(context: TargetContext) -> Vec<i64> {
    (context.event_source_uid != 0)
        .then_some(context.event_source_uid)
        .into_iter()
        .collect()
}

pub(super) fn selected_target(
    pool: &TargetPool,
    source_uid: i64,
    context: TargetContext,
) -> Vec<i64> {
    let selected = runtime_target(context);
    let enemies = pool.field_enemies(source_uid);
    if !context.active_skill_is_attack
        || selected
            .first()
            .is_some_and(|selected_uid| enemies.iter().any(|enemy| enemy.uid == *selected_uid))
    {
        return selected;
    }
    enemies
        .first()
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn selected_ally_target(
    pool: &TargetPool,
    source_uid: i64,
    context: TargetContext,
) -> Vec<i64> {
    let selected = runtime_target(context);
    let allies = pool.field_allies(source_uid);
    if selected
        .first()
        .is_some_and(|selected_uid| allies.iter().any(|ally| ally.uid == *selected_uid))
    {
        return selected;
    }
    allies
        .first()
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn uids(entities: &[TargetEntity]) -> Vec<i64> {
    entities.iter().map(|entity| entity.uid).collect()
}

pub(super) fn other_allies(pool: &TargetPool, source_uid: i64, context: TargetContext) -> Vec<i64> {
    let mut targets = pool
        .field_allies(source_uid)
        .iter()
        .filter(|entity| entity.uid != source_uid)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    let runtime_target = context.runtime_target_uid;
    if runtime_target != 0
        && runtime_target != source_uid
        && pool.entity(runtime_target).is_none()
        && pool
            .team_type(source_uid)
            .is_some_and(|team| pool.team_type(runtime_target) == Some(team))
        && !targets.contains(&runtime_target)
    {
        targets.push(runtime_target);
    }
    targets
}

pub(super) fn at_position(entities: &[TargetEntity], position: i32) -> Vec<i64> {
    entities
        .iter()
        .filter(|entity| entity.position == position)
        .map(|entity| entity.uid)
        .collect()
}

pub(super) fn living_ally_ordinal(entities: &[TargetEntity], ordinal: i32) -> Vec<i64> {
    let Ok(index) = usize::try_from(ordinal - 1) else {
        return Vec::new();
    };
    let mut living: Vec<_> = entities
        .iter()
        .filter(|entity| entity.current_hp > 0 && entity.position > 0)
        .collect();
    living.sort_by_key(|entity| entity.position);
    living
        .get(index)
        .map(|entity| entity.uid)
        .into_iter()
        .collect()
}

pub(super) fn adjacent_ally(entities: &[TargetEntity], source_uid: i64, offset: i32) -> Vec<i64> {
    let target_position = position_of(entities, source_uid) + offset;
    if target_position <= 0 {
        return Vec::new();
    }

    at_position(entities, target_position)
}

pub(super) fn adjacent_allies(entities: &[TargetEntity], source_uid: i64) -> Vec<i64> {
    let source_position = position_of(entities, source_uid);
    entities
        .iter()
        .filter(|entity| entity.uid != source_uid)
        .filter(|entity| {
            entity.position > 0
                && (entity.position == source_position - 1
                    || entity.position == source_position + 1)
        })
        .map(|entity| entity.uid)
        .collect()
}

pub(super) fn allies_before_or_after(
    entities: &[TargetEntity],
    source_uid: i64,
    before: bool,
    include_source: bool,
) -> Vec<i64> {
    let source_position = position_of(entities, source_uid);
    let mut output: Vec<i64> = entities
        .iter()
        .filter(|entity| entity.uid != source_uid)
        .filter(|entity| {
            if before {
                entity.position > 0 && entity.position < source_position
            } else {
                entity.position > source_position
            }
        })
        .map(|entity| entity.uid)
        .collect();

    if include_source {
        output.insert(0, source_uid);
    }

    output
}

fn position_of(entities: &[TargetEntity], uid: i64) -> i32 {
    entities
        .iter()
        .find(|entity| entity.uid == uid)
        .map(|entity| entity.position)
        .unwrap_or_default()
}

pub(super) fn random_ally_by_rng(
    entities: &[TargetEntity],
    determinism: &mut RoundDeterminism,
) -> Vec<i64> {
    determinism
        .lua_random_index(entities.len())
        .map(|index| vec![entities[index].uid])
        .unwrap_or_default()
}

pub(super) fn lowest_hp_percentage(entities: &[TargetEntity]) -> Vec<i64> {
    entities
        .iter()
        .min_by(|left, right| {
            compare_hp_percentage(left.current_hp, left.max_hp, right.current_hp, right.max_hp)
                .then_with(|| left.position.cmp(&right.position))
                .then_with(|| left.uid.cmp(&right.uid))
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn compare_hp_percentage(
    left_current: i32,
    left_max: i32,
    right_current: i32,
    right_max: i32,
) -> std::cmp::Ordering {
    (i64::from(left_current) * i64::from(right_max.max(1)))
        .cmp(&(i64::from(right_current) * i64::from(left_max.max(1))))
}

pub(super) fn highest_attack(
    entities: &[TargetEntity],
    managers: Option<&BattleManagers>,
) -> Vec<i64> {
    entities
        .iter()
        .max_by_key(|entity| {
            let attack = managers
                .map(|managers| {
                    managers
                        .origin_attribute(entity.uid, crate::engine::entity::attr::AttrId::Attack)
                })
                .unwrap_or(entity.attack);
            (
                attack,
                std::cmp::Reverse(entity.position),
                std::cmp::Reverse(entity.uid),
            )
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn enemy_with_most_shell(
    enemies: &[TargetEntity],
    source_uid: i64,
    managers: Option<&BattleManagers>,
    context: TargetContext,
) -> Vec<i64> {
    let Some(managers) = managers else {
        return Vec::new();
    };
    let deployed_buff_id = (context.shell_deployed_buff_id > 0)
        .then_some(context.shell_deployed_buff_id)
        .or_else(|| {
            crate::engine::skill::buff_act::shell::caster_shell_spec(managers, source_uid)
                .map(|spec| spec.deployed_buff_id)
        });
    let Some(deployed_buff_id) = deployed_buff_id else {
        return Vec::new();
    };

    enemies
        .iter()
        .filter(|enemy| managers.hp.current(enemy.uid) > 0)
        .map(|enemy| {
            let amount = managers.buff.buff_id_amount(enemy.uid, deployed_buff_id);
            (enemy, amount)
        })
        .min_by_key(|(enemy, amount)| (-*amount, enemy.position, enemy.uid))
        .map(|(enemy, _)| vec![enemy.uid])
        .unwrap_or_default()
}

pub(super) fn highest_hp(
    source_uid: i64,
    pool: &TargetPool,
    managers: Option<&BattleManagers>,
) -> Vec<i64> {
    pool.field_enemies(source_uid)
        .iter()
        .min_by(|left, right| {
            let left_current = managers
                .map(|managers| managers.hp.current(left.uid))
                .unwrap_or(left.current_hp);
            let left_max = managers
                .map(|managers| managers.hp.max(left.uid))
                .unwrap_or(left.max_hp);
            let right_current = managers
                .map(|managers| managers.hp.current(right.uid))
                .unwrap_or(right.current_hp);
            let right_max = managers
                .map(|managers| managers.hp.max(right.uid))
                .unwrap_or(right.max_hp);
            compare_hp_percentage(right_current, right_max, left_current, left_max)
                .then_with(|| left.position.cmp(&right.position))
                .then_with(|| left.uid.cmp(&right.uid))
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn enemy_with_most_queued_attacks(
    entities: &[TargetEntity],
    managers: Option<&BattleManagers>,
) -> Vec<i64> {
    entities
        .iter()
        .min_by_key(|entity| {
            let count = managers
                .into_iter()
                .flat_map(|managers| managers.card.ai_queue())
                .filter(|card| {
                    card.uid == Some(entity.uid)
                        && card.skill_id.is_some_and(
                            crate::engine::skill::effect::catalog::configured_is_attack,
                        )
                })
                .count();
            (std::cmp::Reverse(count), entity.position, entity.uid)
        })
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn single_and_random_enemy(
    entities: &[TargetEntity],
    context: TargetContext,
) -> Vec<i64> {
    let Some(selected) = select_runtime_or_first_enemy(entities, context) else {
        return Vec::new();
    };
    let mut output = vec![selected.uid];
    if let Some(next) = entities
        .iter()
        .skip_while(|entity| entity.uid != selected.uid)
        .skip(1)
        .chain(entities.iter())
        .find(|entity| entity.uid != selected.uid)
    {
        output.push(next.uid);
    }
    output
}

pub(super) fn random_enemy(entities: &[TargetEntity], context: TargetContext) -> Vec<i64> {
    select_runtime_or_first_enemy(entities, context)
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

fn is_select_last(entity: &TargetEntity) -> bool {
    entity.has_buff_act_kind(crate::engine::skill::buff_act::registry::BuffActKind::SelectLast)
}

pub(super) fn random_enemy_by_rng(
    entities: &[TargetEntity],
    determinism: &mut RoundDeterminism,
) -> Vec<i64> {
    let preferred = entities
        .iter()
        .filter(|entity| !is_select_last(entity))
        .collect::<Vec<_>>();
    let candidates: Vec<&TargetEntity> = if preferred.is_empty() {
        entities.iter().collect()
    } else {
        preferred
    };
    determinism
        .lua_random_index(candidates.len())
        .map(|index| vec![candidates[index].uid])
        .unwrap_or_default()
}

pub(super) fn secondary_targets(entities: &[TargetEntity], context: TargetContext) -> Vec<i64> {
    let mut preferred = Vec::new();
    let mut deferred = Vec::new();
    for entity in entities
        .iter()
        .filter(|entity| entity.uid != context.runtime_target_uid)
    {
        if is_select_last(entity) {
            deferred.push(entity.uid);
        } else {
            preferred.push(entity.uid);
        }
    }
    preferred.extend(deferred);
    preferred
}

fn select_runtime_or_first_enemy(
    entities: &[TargetEntity],
    context: TargetContext,
) -> Option<&TargetEntity> {
    entities
        .iter()
        .find(|entity| entity.uid == context.runtime_target_uid)
        .or_else(|| entities.iter().find(|entity| !is_select_last(entity)))
        .or_else(|| entities.first())
}

pub(super) fn enemy_with_source_model_label(
    entities: &[TargetEntity],
    source: Option<&TargetEntity>,
) -> Vec<i64> {
    let Some(label) = source
        .map(|entity| entity.model_id)
        .filter(|label| *label != 0)
    else {
        return Vec::new();
    };
    entities
        .iter()
        .find(|entity| entity.has_monster_label(label))
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn priority_enemy_with_buff_type(
    pool: &TargetPool,
    source_uid: i64,
    type_id: i32,
) -> Vec<i64> {
    let living = || {
        pool.enemies(source_uid, true)
            .iter()
            .filter(|entity| entity.current_hp > 0)
    };
    living()
        .find(|entity| entity.has_buff_type(type_id))
        .or_else(|| living().find(|entity| pool.is_boss_model(entity.model_id)))
        .or_else(|| living().min_by_key(|entity| entity.current_hp))
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn enemy_with_buff_act_kind(
    entities: &[TargetEntity],
    kind: crate::engine::skill::buff_act::registry::BuffActKind,
    context: TargetContext,
) -> Vec<i64> {
    let matches: Vec<_> = entities
        .iter()
        .filter(|entity| entity.has_buff_act_kind(kind))
        .collect();

    if matches.is_empty() {
        return Vec::new();
    }

    matches
        .iter()
        .copied()
        .find(|entity| entity.uid == context.runtime_target_uid)
        .or_else(|| matches.first().copied())
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

pub(super) fn entities_with_monster_label(entities: &[TargetEntity], label: i32) -> Vec<i64> {
    entities
        .iter()
        .filter(|entity| entity.has_monster_label(label))
        .map(|entity| entity.uid)
        .collect()
}

pub(super) fn priority_enemy_with_monster_label(
    entities: &[TargetEntity],
    label: i32,
    context: TargetContext,
) -> Vec<i64> {
    entities
        .iter()
        .find(|entity| {
            entity.has_monster_label(label)
                && (context.runtime_target_uid == 0 || entity.uid == context.runtime_target_uid)
        })
        .or_else(|| {
            entities
                .iter()
                .find(|entity| entity.has_monster_label(label))
        })
        .or_else(|| {
            entities
                .iter()
                .find(|entity| entity.uid == context.runtime_target_uid)
        })
        .or_else(|| entities.first())
        .map(|entity| vec![entity.uid])
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::skill::target::{TargetPool, TargetRequest, TargetResolver};

    #[test]
    fn random_enemy_by_rng_rolls_instead_of_locking_onto_runtime_target() {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        position: Some(1),
                        current_hp: Some(1_000),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(11),
                        team_type: Some(1),
                        position: Some(2),
                        current_hp: Some(1_000),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let target = TargetRequest {
            code: 206,
            raw: Vec::new(),
        };
        let mut determinism = RoundDeterminism::default();
        let context = TargetContext {
            runtime_target_uid: 10,
            ..Default::default()
        };

        assert_eq!(
            TargetResolver::resolve(
                &target,
                104332132,
                -1,
                &pool,
                &mut determinism,
                None,
                context
            ),
            vec![11]
        );
    }
}
