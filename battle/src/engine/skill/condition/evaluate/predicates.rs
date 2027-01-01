use super::*;
use crate::engine::skill::condition::lifecycle;

pub(super) fn condition_kind_matches(
    condition: &ParsedCondition,
    kind: &ParsedConditionKind,
    source_uid: i64,
    condition_targets: &[i64],
    managers: Option<&BattleManagers>,
    pool: &TargetPool,
    context: TargetContext,
) -> bool {
    match kind {
        ParsedConditionKind::Any(groups) => groups.iter().any(|group| {
            conditions_match(
                group,
                source_uid,
                condition_targets,
                managers,
                pool,
                context,
            )
        }),
        ParsedConditionKind::Not(inner) => !condition_kind_matches(
            condition,
            inner,
            source_uid,
            condition_targets,
            managers,
            pool,
            context,
        ),
        ParsedConditionKind::Lifecycle(_) => false,
        ParsedConditionKind::RankAtLeast(minimum) => managers.is_some_and(|managers| {
            super::super::rank::matches(*minimum, condition_targets, managers, pool)
        }),
        ParsedConditionKind::SovereignCardCreated => {
            context.runtime_target_uid != 0 && context.runtime_target_uid == source_uid
        }
        ParsedConditionKind::RoundInterval {
            start_round,
            period,
        } => {
            super::super::lifecycle::interval_matches(context.current_round, *start_round, *period)
        }
        ParsedConditionKind::HeroRoundInterval {
            start_round,
            period,
        } => {
            let round = managers
                .map(|managers| {
                    managers.entity.hero_round(
                        source_uid,
                        managers.entity.elapsed_round().max(context.current_round),
                    )
                })
                .unwrap_or(context.current_round);
            super::super::lifecycle::interval_matches(round, *start_round, *period)
        }
        ParsedConditionKind::RoundStartInterval {
            start_round,
            period,
        } => {
            let elapsed_round = managers
                .map(|managers| managers.entity.elapsed_round().max(context.current_round))
                .unwrap_or(context.current_round);
            super::super::lifecycle::interval_matches(
                managers
                    .and_then(|managers| managers.entity.defender_round(source_uid))
                    .map(|round| round.max(1))
                    .or(context.defender_start_round)
                    .unwrap_or(elapsed_round),
                *start_round,
                *period,
            )
        }
        ParsedConditionKind::ActionOrder(order) => context.action_order == *order,
        ParsedConditionKind::ActionOrderRange { start, count } => {
            *count > 0
                && context.action_order >= *start
                && context.action_order < start.saturating_add(*count)
        }
        ParsedConditionKind::None(super::super::none::NoneMode::AllyAction) => {
            condition_targets.contains(&source_uid)
                || (context.active_skill_source_uid != 0
                    && condition_targets.contains(&context.active_skill_source_uid))
        }
        ParsedConditionKind::None(super::super::none::NoneMode::EmitterSkillAction) => {
            context.active_skill_source_uid == crate::engine::manager::emitter::UID
        }
        ParsedConditionKind::None(super::super::none::NoneMode::Healed) => !context.heal_from_buff,
        ParsedConditionKind::None(_) => condition.allows_active_skill(),
        ParsedConditionKind::BuffId { mode, buff_ids } => {
            buff::buff_id(mode, buff_ids, condition_targets, managers)
        }
        ParsedConditionKind::DirectBuffAdded { buff_ids } => {
            buff::direct_buff_added(buff_ids, condition_targets, managers, context)
        }
        ParsedConditionKind::BuffIdCount {
            buff_ids,
            compare,
            threshold,
        } => buff::buff_id_count(buff_ids, compare, threshold, condition_targets, managers),
        ParsedConditionKind::PerEnemyBuffLayers { buff_id, divisor } => managers.is_some_and(|managers| {
            super::super::team_buff_layers::count(source_uid, *buff_id, *divisor, pool, managers) > 0
        }),
        ParsedConditionKind::PerBuffEntry(ids) => managers.is_some_and(|managers| {
            managers.buff.count_matching_entries(condition_targets, ids) > 0
        }),
        ParsedConditionKind::BuffIdThreshold {
            buff_ids,
            threshold,
        } => buff::buff_id_threshold(buff_ids, threshold, condition_targets, managers),
        ParsedConditionKind::PlayerBuffPresence { present, buff_id } => {
            buff::player_buff_presence(present, buff_id, managers)
        }
        ParsedConditionKind::BuffTypeCount {
            type_ids,
            compare,
            threshold,
        } => buff::buff_type_count(type_ids, compare, threshold, condition_targets, managers),
        ParsedConditionKind::AnyTargetBuffTypeCount {
            type_ids,
            threshold,
        } => buff::any_target_buff_type_count(type_ids, threshold, condition_targets, managers),
        ParsedConditionKind::AllTargetBuffTypeCount {
            type_ids,
            threshold,
        } => buff::all_target_buff_type_count(type_ids, threshold, condition_targets, managers),
        ParsedConditionKind::BuffGroup(group_ids) => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .any(|uid| managers.buff.buff_group_type_count(*uid, group_ids) > 0)
        }),
        ParsedConditionKind::BuffGroupCountAtLeast {
            group_id,
            threshold,
        } => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .any(|uid| managers.buff.buff_group_amount(*uid, *group_id) >= *threshold)
        }),
        ParsedConditionKind::PerBuffGroupCount { group_id } => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .any(|uid| managers.buff.buff_group_amount(*uid, *group_id) > 0)
        }),
        ParsedConditionKind::PerRedOrBlue { color, divisor } => {
            context.red_or_blue_counts.repeats(*color, *divisor) > 0
        }
        ParsedConditionKind::PerBullet { divisor, .. } => managers.is_some_and(|managers| {
            managers.buff.buff_act_type_count(
                condition_targets,
                crate::engine::skill::buff_act::registry::BuffActKind::Bullet,
            ) >= *divisor
        }),
        ParsedConditionKind::PerAllyBullet { divisor, .. } => {
            buff::field_ally_bullet_type_count(source_uid, pool, managers)
                .is_some_and(|count| count >= *divisor)
        }
        ParsedConditionKind::NoBuffGroup(group_ids) => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .all(|uid| managers.buff.buff_group_type_count(*uid, group_ids) == 0)
        }),
        ParsedConditionKind::FromBuffAndToBuff {
            from_buff_id,
            to_buff_id,
        } => buff::from_buff_and_to_buff(
            from_buff_id,
            to_buff_id,
            source_uid,
            condition_targets,
            managers,
        ),
        ParsedConditionKind::SelfBuffTypeTargetBuffTypes {
            self_type_id,
            target_type_ids,
        } => buff::self_buff_type_target_buff_types(
            self_type_id,
            target_type_ids,
            source_uid,
            condition_targets,
            managers,
            context,
        ),
        ParsedConditionKind::EnemyHighestBuffTypeCount { type_id, threshold } => {
            buff::enemy_highest_buff_type_count(type_id, threshold, source_uid, managers, pool)
        }
        ParsedConditionKind::BurnOverflow => context.buff_overflow_amount > 0,
        ParsedConditionKind::MainBurnOverflow => context.main_burn_overflow > 0,
        ParsedConditionKind::PerBuffTypeLayer {
            type_ids,
            layers_per_repeat,
            sum_targets,
            ..
        } => buff::per_buff_type_layer(
            type_ids,
            layers_per_repeat,
            *sum_targets,
            condition_targets,
            managers,
        ),
        ParsedConditionKind::BuffStatusCount {
            status_ids,
            compare,
            threshold,
        } => buff::buff_status_count(status_ids, compare, threshold, condition_targets, managers),
        ParsedConditionKind::PrimaryStatusPresent(statuses) => {
            buff::primary_status_present(statuses, condition_targets, managers)
        }
        ParsedConditionKind::PrimaryStatusAbsent(statuses) => {
            buff::primary_status_absent(statuses, condition_targets, managers)
        }
        ParsedConditionKind::StatusCategoryAbsent(status_ids) => {
            buff::status_category_absent(status_ids, condition_targets, managers)
        }
        ParsedConditionKind::VisibleBuffStatusTypeCount {
            status_ids,
            compare,
            threshold,
        } => buff::visible_buff_status_type_count(
            status_ids,
            compare,
            threshold,
            condition_targets,
            managers,
        ),
        ParsedConditionKind::VisibleStackedStatusTypeCount {
            status_ids,
            compare,
            threshold,
        } => buff::visible_stacked_status_type_count(
            status_ids,
            compare,
            threshold,
            condition_targets,
            managers,
        ),
        ParsedConditionKind::PerStatusCategoryTypeCount { statuses } => {
            managers.is_some_and(|managers| {
                managers
                    .buff
                    .status_category_type_count(condition_targets, statuses)
                    > 0
            })
        }
        ParsedConditionKind::PerTeamBuffStatusTypeCount {
            status_ids,
            divisor,
            ..
        } => {
            buff::per_team_buff_status_type_count(status_ids, divisor, condition_targets, managers)
        }
        ParsedConditionKind::PerBuffStatusLayerCount {
            status_ids,
            divisor,
            ..
        } => managers.is_some_and(|managers| {
            *divisor > 0
                && managers
                    .buff
                    .status_category_layer_count(condition_targets, status_ids)
                    >= *divisor
        }),
        ParsedConditionKind::HaveTriggerBuff(buff_id) => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .any(|uid| managers.buff.has_triggered_buff_on_other(*uid, *buff_id))
        }),
        ParsedConditionKind::PerFieldAllyStatusTypeCount {
            statuses, divisor, ..
        } => buff::field_ally_status_type_count(source_uid, statuses, pool, managers)
            .is_some_and(|count| count >= *divisor),
        ParsedConditionKind::PerConduitCounter {
            kind,
            divisor,
            max_count,
        } => managers.is_some_and(|managers| {
            conduit_counter_count(source_uid, *kind, *divisor, *max_count, managers, pool) > 0
        }),
        // "BuffIdAdd" also lists buff types: Master Assassin's ally grant fires on type 229502.
        ParsedConditionKind::BuffAdded(buff_ids)
        | ParsedConditionKind::BuffFamilyAdded(buff_ids) => {
            buff::buff_added(buff_ids, condition_targets, context)
        }
        ParsedConditionKind::BuffTypeAdded(type_ids) => {
            buff::buff_type_added(type_ids, condition_targets, context)
        }
        ParsedConditionKind::BuffRemoved(buff_ids) => {
            buff::buff_removed(buff_ids, condition_targets, context)
        }
        ParsedConditionKind::BuffExpired(buff_ids) => {
            buff::buff_expired(buff_ids, condition_targets, context)
        }
        ParsedConditionKind::AccBuffAddedCount { .. } => managers.is_some_and(|managers| {
            super::super::buff::added_count_repeats(condition, source_uid, managers, context) > 0
        }),
        ParsedConditionKind::AccTeamEnemyBuffLayers { type_id, threshold } => {
            super::super::buff::team_enemy_layer_repeats(
                *type_id,
                *threshold,
                pool.team_type(source_uid),
                context,
            ) > 0
        }
        ParsedConditionKind::AccBuffTypeAddedCount { .. }
        | ParsedConditionKind::AccCommittedBuffTypeAddedCount { .. } => {
            managers.is_some_and(|managers| {
                super::super::buff::added_type_count_repeats(condition, managers, context) > 0
            })
        }
        ParsedConditionKind::HpPermille { compare, threshold } => {
            resources::hp_permille(compare, threshold, condition_targets, managers)
        }
        ParsedConditionKind::HpRatioAbove { threshold_permille } => {
            crate::engine::skill::condition::hp::above_ratio(
                *threshold_permille,
                condition_targets,
                managers,
            )
        }
        ParsedConditionKind::PerHp { interval_permille } => {
            resources::per_hp(interval_permille, condition_targets, managers)
        }
        ParsedConditionKind::PerLostHp { interval_permille } => {
            resources::per_lost_hp(interval_permille, condition_targets, managers, context)
        }
        ParsedConditionKind::ActionStartPerLostHp { interval_permille } => {
            resources::action_start_per_lost_hp(
                interval_permille,
                source_uid,
                condition_targets,
                managers,
                context,
            )
        }
        ParsedConditionKind::LifePerGapTimes { step_permille } => managers.is_some_and(|managers| {
            crate::engine::skill::condition::hp::life_per_gap_count(
                source_uid,
                condition_targets,
                *step_permille,
                managers,
            ) > 0
        }),
        ParsedConditionKind::TeamLostHpPercent {
            team_type,
            interval_permille,
            max_count,
        } => {
            resources::team_lost_hp_percent(team_type, interval_permille, max_count, managers, pool)
        }
        ParsedConditionKind::BloodtitheProgress => true,
        ParsedConditionKind::BloodPoolMax { min, max } => {
            (*min..=*max).contains(&context.blood_pool_max)
        }
        ParsedConditionKind::BloodPoolValue {
            min,
            max,
            config_effect,
        } => resources::blood_pool_value(min, max, config_effect, context),
        ParsedConditionKind::CurrentCardEnchant { .. } => false,
        ParsedConditionKind::CardAnchor(order) => managers.is_some_and(|managers| {
            card_anchor_matches(source_uid, context.active_card_index, *order, managers)
        }),
        ParsedConditionKind::HandSkillPresence(skill_ids) => managers.is_some_and(|managers| {
            managers.card.hand().iter().any(|card| {
                card.skill_id
                    .is_some_and(|skill_id| skill_ids.contains(&skill_id))
            })
        }),
        ParsedConditionKind::HandMissingUltimate => managers.is_some_and(|managers| {
            condition_targets.iter().any(|uid| {
                let ex_skill = pool.entity(*uid).map(|entity| entity.ex_skill).unwrap_or(0);
                !managers.card.hand().iter().any(|card| {
                    card.uid == Some(*uid)
                        && card.skill_id.is_some_and(|skill_id| {
                            (ex_skill > 0 && skill_id == ex_skill)
                                || managers.catalog().skill_is_big(skill_id)
                        })
                })
            })
        }),
        ParsedConditionKind::RoundUsedMinimumRank {
            minimum_rank,
            threshold,
        } => actions::round_used_minimum_rank(minimum_rank, threshold, source_uid, managers, pool),
        ParsedConditionKind::ExPoint { compare, threshold } => {
            resources::ex_point(compare, threshold, condition_targets, managers)
        }
        ParsedConditionKind::ExPointFull => resources::ex_point_full(condition_targets, managers),
        ParsedConditionKind::ExSkillLevel(level) => condition_targets.iter().any(|uid| {
            pool.entity(*uid)
                .is_some_and(|entity| entity.ex_skill_level == *level)
        }),
        ParsedConditionKind::ExSkillLevels(levels) => condition_targets.iter().any(|uid| {
            pool.entity(*uid)
                .is_some_and(|entity| levels.contains(&entity.ex_skill_level))
        }),
        ParsedConditionKind::Synchronization { threshold } => {
            resources::synchronization(threshold, condition_targets, managers)
        }
        ParsedConditionKind::ClueCountCheck { threshold } => {
            resources::clue_count(threshold, condition_targets, managers)
        }
        ParsedConditionKind::ClueGainHasBuff { .. } => false,
        ParsedConditionKind::PerExPoint { threshold } => {
            resources::per_ex_point(threshold, source_uid, condition_targets, managers, context)
        }
        ParsedConditionKind::PerEureka => resources::per_eureka(source_uid, managers),
        ParsedConditionKind::AssistBossLostPowerDifference { baseline } => {
            super::super::resource::assist_boss_power_above_baseline(
                *baseline,
                source_uid,
                condition_targets,
                context,
            ) > 0
        }
        ParsedConditionKind::Random { threshold } => context
            .condition_random_roll
            .is_some_and(|roll| roll < *threshold),
        ParsedConditionKind::Rouge2AttributeRandom { multiplier } => {
            managers.is_some_and(|managers| {
                context.condition_random_roll.is_some_and(|roll| {
                    let career = managers.buff.mode_career();
                    let attributes = managers.buff.recommended_mode_total();
                    let threshold = attributes.saturating_mul(*multiplier).clamp(0, 1000);
                    if crate::engine::diagnostics::enabled(
                        crate::engine::diagnostics::TraceArea::Condition,
                    ) {
                        eprintln!(
                            "rouge2 chance career={career} attributes={attributes} multiplier={multiplier} threshold={threshold} roll={roll}"
                        );
                    }
                    roll < threshold
                })
            })
        }
        ParsedConditionKind::ExPointDecrease { threshold } => {
            resources::ex_point_decrease(threshold, condition_targets, context)
        }
        ParsedConditionKind::ExPointLost => resources::ex_point_lost(condition_targets, context),
        ParsedConditionKind::ExPointIncrChange { .. } => false,
        ParsedConditionKind::PowerCompare {
            compare_code,
            power_id,
            threshold,
        } => resources::power_compare(
            compare_code,
            power_id,
            threshold,
            condition_targets,
            managers,
        ),
        ParsedConditionKind::PowerRatio {
            power_id,
            compare_code,
            threshold_permille,
        } => resources::power_ratio(
            power_id,
            compare_code,
            threshold_permille,
            source_uid,
            managers,
        ),
        ParsedConditionKind::LegacyProgressFull => {
            managers.is_some_and(|managers| managers.fight_progress.legacy_is_full())
        }
        ParsedConditionKind::FightProgressValue {
            progress_id,
            compare_code,
            threshold,
        } => managers
            .and_then(|managers| managers.fight_progress.get(*progress_id))
            .is_some_and(|progress| compare_resource(progress.value, *compare_code, *threshold)),
        ParsedConditionKind::PlayerLevel { compare, threshold } => {
            managers.is_some_and(|managers| {
                managers.player.level() > 0
                    && compare_value(managers.player.level(), *compare, *threshold)
            })
        }
        ParsedConditionKind::IndicatorAtLeast {
            indicator_id,
            threshold,
        } => managers.is_some_and(|managers| managers.indicator.value(*indicator_id) >= *threshold),
        ParsedConditionKind::ConduitExPoint {
            compare_code,
            threshold,
        } => resources::conduit_ex_point(compare_code, threshold, condition_targets, managers),
        ParsedConditionKind::ConduitSkillGroup { group } => {
            resources::conduit_skill_group(group, condition_targets, managers)
        }
        ParsedConditionKind::PowerIncrChange { .. }
        | ParsedConditionKind::PerConduitCurrentCost { .. }
        | ParsedConditionKind::CurrentEntityPowerDecrease
        | ParsedConditionKind::PowerUseAddBuff { .. }
        | ParsedConditionKind::AddPower { .. } => false,
        ParsedConditionKind::PowerOverflow {
            power_id,
            max_count,
        } => resources::power_overflow(power_id, max_count, source_uid, managers),
        ParsedConditionKind::PowerConsumed {
            power_id,
            max_count,
        } => resources::power_consumed(power_id, max_count, source_uid, managers),
        ParsedConditionKind::LostPower {
            power_id,
            threshold,
        } => resources::lost_power(power_id, threshold, context),
        ParsedConditionKind::TargetAttacked => {
            context.hit_target_uid != 0
                && context.hit_source_uid != context.hit_target_uid
                && condition_targets.contains(&context.hit_target_uid)
        }
        ParsedConditionKind::HitDamagePercentMoreThan { threshold_permille } => {
            targets::hit_damage_percent_more_than(
                threshold_permille,
                condition_targets,
                managers,
                context,
            )
        }
        ParsedConditionKind::AllyAttacked => {
            context.active_skill_is_attack
                && context.active_skill_source_uid != 0
                && pool.entity(source_uid).is_some()
                && pool.entity(context.active_skill_source_uid).is_some()
                && pool.source_is_attacker(source_uid)
                    != pool.source_is_attacker(context.active_skill_source_uid)
        }
        ParsedConditionKind::ShareDamage => {
            context.hit_damage_from == Some(crate::engine::manager::hp::HurtDamageFromType::Skill)
                && context.damage_shared_uid != 0
                && condition_targets.contains(&context.damage_shared_uid)
        }
        ParsedConditionKind::Assassinate => context.active_skill_assassinate,
        ParsedConditionKind::TeammateInjuryCount {
            persistent,
            threshold,
        } => {
            let count = if *persistent {
                managers
                    .map(|managers| {
                        managers.buff.buff_act_value(
                            source_uid,
                            crate::engine::skill::buff_act::registry::BuffActKind::TeammateInjuryCount,
                        )
                    })
                    .unwrap_or(context.teammate_injury_count_not_reset)
            } else {
                context.teammate_injury_count
            };
            count >= *threshold
        }
        ParsedConditionKind::TeamInjuryCountRound { max_count } => {
            *max_count > 0 && context.team_injury_count_round > 0
        }
        ParsedConditionKind::EntityDead => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .any(|uid| managers.hp.current(*uid) <= 0)
        }),
        ParsedConditionKind::TeammateDead => {
            context.runtime_target_uid != 0
                && context.runtime_target_uid != source_uid
                && pool.entity(source_uid).is_some()
                && managers.is_none_or(|managers| managers.hp.current(source_uid) > 0)
                && pool.source_is_attacker(source_uid)
                    == pool.source_is_attacker(context.runtime_target_uid)
        }
        ParsedConditionKind::EnemyDead => {
            context.runtime_target_uid != 0
                && pool.entity(source_uid).is_some()
                && pool.source_is_attacker(source_uid)
                    != pool.source_is_attacker(context.runtime_target_uid)
        }
        ParsedConditionKind::SingleKillCount { threshold } => {
            context.action_kill_count >= *threshold
        }
        ParsedConditionKind::PerKillCount { divisor } => {
            *divisor > 0 && context.action_kill_count >= *divisor
        }
        ParsedConditionKind::RejectedBuffIdOrType(id) => {
            context.rejected_buff_id == *id || context.rejected_buff_type_id == *id
        }
        ParsedConditionKind::TeamEntityExited { .. } => {
            lifecycle::opposing_exit_count(source_uid, managers, pool, context) > 0
        }
        ParsedConditionKind::MultiHpSegment(segment) => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .any(|&uid| managers.hp.segment(uid) == Some(*segment))
        }),
        ParsedConditionKind::TargetCareer(careers) => condition_targets
            .iter()
            .filter_map(|uid| pool.entity(*uid))
            .any(|entity| careers.iter().any(|career| entity.has_career(*career))),
        ParsedConditionKind::TargetSharesCasterCareer { param } => {
            targets::target_shares_caster_career(param, source_uid, condition_targets, pool)
        }
        ParsedConditionKind::PerTargetCareerCount { careers, threshold } => {
            per_target_career_count(source_uid, careers, *threshold, pool) > 0
        }
        ParsedConditionKind::PerTeamCareerCount {
            career,
            divisor,
            opposing_team,
        } => per_team_career_count(source_uid, *career, *opposing_team, pool) >= (*divisor).max(1),
        ParsedConditionKind::TeamCareerCount {
            careers,
            compare,
            threshold,
        } => compare_value(
            team_career_count(source_uid, careers, pool),
            *compare,
            *threshold,
        ),
        ParsedConditionKind::OtherAllyDamageTypeCount {
            damage_type,
            max_count,
        } => other_ally_damage_type_count(source_uid, *damage_type, *max_count, pool) > 0,
        ParsedConditionKind::ActiveSkillId(skill_ids) => {
            context.active_skill_id != 0 && skill_ids.contains(&context.active_skill_id)
        }
        ParsedConditionKind::CanUseSkill(skill_ids) => actions::can_use_skill(skill_ids, context),
        ParsedConditionKind::ActiveUseSkill { slot, scope } => {
            actions::active_use_skill(slot, *scope, pool, context)
        }
        ParsedConditionKind::ActiveAllyUseSkill { slot }
        | ParsedConditionKind::ActiveUseSkillBySource { slot } => {
            actions::active_use_skill_by_source(slot, condition_targets, pool, context)
        }
        ParsedConditionKind::ActiveAttackTargetBuffGroup { group_id } => actions::attack_target_buff_group(
            *group_id, condition_targets, managers, context,
        ),
        ParsedConditionKind::UseSkillRank(ranks) => {
            actions::use_skill_rank(ranks, source_uid, context)
        }
        ParsedConditionKind::ReceivedSkillRank(ranks) => {
            actions::received_skill_rank(ranks, context)
        }
        ParsedConditionKind::ZeroHurt => {
            !condition_targets.is_empty()
                && managers.is_some_and(|managers| {
                    condition_targets
                        .iter()
                        .all(|uid| managers.hp.round_damage_taken(*uid) == 0)
                })
        }
        ParsedConditionKind::UseHurtSkill => match context.hit_skill_is_attack {
            Some(is_attack) => {
                is_attack
                    && pool
                        .entities()
                        .any(|entity| entity.uid == context.hit_source_uid)
            }
            None => context.active_skill_is_attack && active_skill_has_real_source(pool, context),
        },
        ParsedConditionKind::DeviceCast => actions::device_cast(source_uid, context),
        ParsedConditionKind::UseDeviceSkill => actions::use_device_skill(pool, context),
        ParsedConditionKind::ActiveUseQteSkill => {
            managers.is_some_and(|managers| managers.catalog().is_qte_skill(context.active_skill_id))
        }
        ParsedConditionKind::SpecificSkill { group, rank } => {
            actions::specific_skill(group, rank, source_uid, pool, context)
        }
        ParsedConditionKind::ReceivedSpecificSkill { group, rank } => {
            actions::received_specific_skill(group, rank, condition_targets, pool, context)
        }
        ParsedConditionKind::UseExSkill { slot } => {
            actions::use_ex_skill(slot, source_uid, managers, pool, context)
        }
        ParsedConditionKind::IncomingUltimate => {
            actions::cast_ultimate(source_uid, managers, pool, context)
        }
        ParsedConditionKind::ActionUltimate => {
            actions::action_ultimate(source_uid, managers, pool, context)
        }
        ParsedConditionKind::AfterUltimate => {
            actions::after_ultimate(source_uid, managers, pool, context)
        }
        ParsedConditionKind::TeammateUseExSkill => {
            actions::teammate_use_ex_skill(source_uid, managers, pool, context)
        }
        ParsedConditionKind::ActiveSkillSourceIsTarget => {
            context.active_skill_source_uid != 0
                && condition_targets.contains(&context.active_skill_source_uid)
        }
        ParsedConditionKind::ActiveSkillRank { compare, ranks } => {
            actions::active_skill_rank(compare, ranks, context.active_skill_rank)
        }
        ParsedConditionKind::JudgedSkillRank { compare, ranks } => {
            actions::active_skill_rank(
                compare,
                ranks,
                context.judged_skill_rank.unwrap_or(context.active_skill_rank),
            )
        }
        ParsedConditionKind::ActiveSkillType(skill_type) => {
            context.active_skill_type != 0 && context.active_skill_type == *skill_type
        }
        ParsedConditionKind::ActiveSkillEffectTag(tags) => {
            context.active_skill_effect_tag != 0 && tags.contains(&context.active_skill_effect_tag)
        }
        ParsedConditionKind::DamageTargetCountKind(kind) => {
            context.active_skill_is_attack && context.damage_target_count_kind == *kind
        }
        ParsedConditionKind::ReceivedDamageTargetCountKind(kind) => {
            context.damage_target_count_kind == *kind
                && context.hit_target_uid != 0
                && condition_targets.contains(&context.hit_target_uid)
        }
        ParsedConditionKind::SourceDamageType(damage_type) => pool
            .entity(source_uid)
            .is_some_and(|source| source.damage_type == *damage_type),
        ParsedConditionKind::AttackerDamageType(damage_type) => pool
            .entity(context.hit_source_uid)
            .is_some_and(|attacker| attacker.damage_type == *damage_type),
        ParsedConditionKind::ReceivedDamageType(damage_type) => {
            received_damage_type_matches(pool, condition_targets, context, *damage_type)
        }
        ParsedConditionKind::IncomingRealityAttack => {
            let attacker_uid = if context.hit_source_uid == 0 && context.active_skill_is_attack {
                context.active_skill_source_uid
            } else {
                context.hit_source_uid
            };
            pool.entity(attacker_uid).is_some_and(|attacker| {
                attacker.damage_type == crate::engine::skill::target::EntityDamageType::Reality
            })
        }
        ParsedConditionKind::AttackCrit => context.action_crit_count > 0,
        ParsedConditionKind::NoCrit => is_non_critical_hit(context),
        ParsedConditionKind::PerTeamEntityCritical => context.action_direct_criticals.count() > 0,
        ParsedConditionKind::BeforeCrit => context.action_crit_count > 0,
        ParsedConditionKind::TargetGuardBroken => context.action_guard_break_count > 0,
        ParsedConditionKind::GuardBroken => {
            !context.toughness_break_defeated
                && context.toughness_broken_uid != 0
                && condition_targets.contains(&context.toughness_broken_uid)
        }
        ParsedConditionKind::EntityBroken => managers.is_some_and(|managers| {
            condition_targets
                .iter()
                .any(|uid| managers.toughness.is_broken(*uid))
        }),
        ParsedConditionKind::HurtRestrained | ParsedConditionKind::HurtNotRestrained => {
            let (attacker_uid, defender_uid) =
                if context.hit_source_uid != 0 && context.hit_target_uid != 0 {
                    (context.hit_source_uid, context.hit_target_uid)
                } else if context.active_skill_is_attack && context.active_skill_source_uid != 0 {
                    (context.active_skill_source_uid, source_uid)
                } else {
                    return false;
                };
            if super::super::registry::find_key(condition.opcode, &condition.type_name).is_some_and(
                |definition| {
                    definition
                        .dependencies
                        .contains(&crate::engine::event::kind::EventKind::TargetAttacked)
                },
            ) && !condition_targets.contains(&defender_uid)
            {
                return false;
            }
            let Some(attacker) = pool.entity(attacker_uid) else {
                return false;
            };
            let Some(defender) = pool.entity(defender_uid) else {
                return false;
            };
            let restrained = context.hit_career_restraint.unwrap_or_else(|| {
                let forces_restraint = managers.is_some_and(|managers| {
                    managers
                        .buff
                        .active_features(&managers.hp)
                        .iter()
                        .filter(|feature| feature.owner_uid == attacker.uid)
                        .any(crate::engine::skill::buff_act::forces_career_restraint)
                });
                let afflatus = if attacker_uid == context.active_skill_source_uid {
                    context.active_attack_afflatus
                } else {
                    Default::default()
                };
                forces_restraint
                    || crate::engine::damage::handler::restrains_target_either(
                        pool.catalog(),
                        afflatus.primary.map_or(attacker.career, |career| career.get()),
                        afflatus.additional.map(|career| career.get()),
                        defender,
                    )
            });
            restrained == matches!(condition.kind, ParsedConditionKind::HurtRestrained)
        }
        ParsedConditionKind::EntityCount {
            scope,
            compare,
            count,
        } => entity_count_matches(*scope, *compare, *count, source_uid, managers, pool),
        ParsedConditionKind::ActionHitTargetCount { compare, count } => context
            .action_hit_target_count
            .is_some_and(|hits| compare_value(hits, *compare, *count)),
        ParsedConditionKind::AliveAlliedModelCount { model_id, minimum } => {
            targets::alive_allied_model_count(model_id, minimum, source_uid, pool)
        }
        ParsedConditionKind::SummonedCount {
            summoned_id,
            required_level,
            compare,
            count,
        } => targets::summoned_count(
            summoned_id,
            required_level,
            compare,
            count,
            source_uid,
            managers,
        ),
        ParsedConditionKind::GroupSummonedCount {
            owner_model_id,
            required_level,
            compare,
            count,
        } => targets::group_summoned_count(
            owner_model_id,
            required_level,
            compare,
            count,
            source_uid,
            managers,
            pool,
        ),
        ParsedConditionKind::BattleTagCount {
            tag_id,
            compare,
            threshold,
        } => targets::battle_tag_count(tag_id, compare, threshold, source_uid, managers, pool),
        ParsedConditionKind::TargetBattleTag(tag_id) => {
            targets::target_battle_tag(tag_id, condition_targets, managers, pool)
        }
        ParsedConditionKind::RoundEndUltimateTag(tag_id) => {
            targets::round_end_ultimate_tag(tag_id, condition_targets, pool)
        }
        ParsedConditionKind::TargetIdentity { mode, value } => {
            targets::target_identity(mode, value, source_uid, condition_targets, pool, context)
        }
        ParsedConditionKind::TeamContainsModels(model_ids) => {
            targets::team_contains_models(model_ids, source_uid, pool)
        }
        ParsedConditionKind::TeamModelPresence { model_ids, present } => {
            targets::team_model_presence(model_ids, present, source_uid, pool)
        }
        ParsedConditionKind::ExtraAction { mode, kinds } => {
            extra_action_kind_matches(context.extra_skill_kind, kinds)
                && match mode {
                    super::super::extra::ExtraActionConditionMode::OtherAllyAction => {
                        context.active_skill_source_uid != 0
                            && context.active_skill_source_uid != source_uid
                            && condition_targets.contains(&context.active_skill_source_uid)
                    }
                    super::super::extra::ExtraActionConditionMode::TargetedActor => {
                        context.active_skill_source_uid != 0
                            && condition_targets.contains(&context.active_skill_source_uid)
                    }
                    _ => true,
                }
        }
        ParsedConditionKind::InAnyMagicCircle => {
            current_magic_circle_id(source_uid, managers, pool, context) != 0
        }
        ParsedConditionKind::InMagicCircleId(ids) => {
            let field_id = current_magic_circle_id(source_uid, managers, pool, context);
            field_id != 0 && ids.contains(&field_id)
        }
        ParsedConditionKind::InActiveMagicCircle(id) => managers
            .zip(pool.team_type(source_uid))
            .is_some_and(|(managers, team)| {
                !managers.field.is_replacing(team)
                    && managers
                        .field
                        .get(team)
                        .is_some_and(|field| field.definition.field_id == *id)
            }),
        ParsedConditionKind::NotInMagicCircleId(ids) => {
            let field_id = current_magic_circle_id(source_uid, managers, pool, context);
            field_id == 0 || !ids.contains(&field_id)
        }
        ParsedConditionKind::AddedMagicCircle(ids) => {
            context.added_magic_circle_id != 0
                && (ids.contains(&0) || ids.contains(&context.added_magic_circle_id))
        }
        ParsedConditionKind::RemovedMagicCircle(ids) => {
            context.removed_magic_circle_id != 0
                && (ids.contains(&0) || ids.contains(&context.removed_magic_circle_id))
        }
        ParsedConditionKind::BuffFeatureTriggered { act_id } => {
            context.triggered_buff_act_id == *act_id
        }
        ParsedConditionKind::MasterHalo => condition_targets
            .iter()
            .any(|uid| has_master_halo(*uid, managers)),
        ParsedConditionKind::NoActionRound => {
            managers.is_some_and(|managers| !managers.card.acted_this_round(source_uid))
        }
        ParsedConditionKind::IdleEnemyCount => managers.is_some_and(|managers| {
            super::super::no_action_unit::count(source_uid, managers, pool) > 0
        }),
        ParsedConditionKind::Unsupported(_) => false,
    }
}

fn is_non_critical_hit(context: TargetContext) -> bool {
    context.hit_target_uid != 0 && context.action_crit_count == 0
}

fn received_damage_type_matches(
    pool: &TargetPool,
    condition_targets: &[i64],
    context: TargetContext,
    damage_type: crate::engine::skill::target::EntityDamageType,
) -> bool {
    context.hit_target_uid != 0
        && condition_targets.contains(&context.hit_target_uid)
        && pool
            .entity(context.hit_source_uid)
            .is_some_and(|attacker| attacker.damage_type == damage_type)
}
