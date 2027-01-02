#[cfg(test)]
pub(crate) use critical::raw_chance as raw_crit_chance;
#[cfg(test)]
pub(crate) use resolve::DamageFraction;

use crate::engine::{
    damage::{butterfly_damage, formula::scaled_butterfly_damage},
    entity::attr::AttrId,
    manager::hp::{
        DamageEffectKind, HpCommand, HpDamage, HpHeal, HpHealKind, HpLoss, HurtDamageFromType,
        HurtInfoData,
    },
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        buff_act::registry::BuffActKind,
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};
use sonettobuf::effect_type_enum::EffectType;

#[cfg(test)]
use crate::engine::manager::buff::BuffManager;

mod affinity;
pub(crate) mod consume_hp_origin;
mod critical;
pub(crate) mod fatal_heal;
pub(super) mod heal;
pub(crate) mod loss;
mod might;
mod origin;
mod resolve;

pub(crate) use affinity::restrains_target_either;
use affinity::{critical_technique_bonus, regular_multiplier};
pub(crate) use critical::{
    CriticalHealMultiplier, chance as crit_chance, damage_multiplier as crit_damage_multiplier,
    excess_rate as excess_crit_rate, heal_multiplier as crit_heal_multiplier,
};
pub use heal::MissingHpHeal;
pub(crate) use heal::{modified as modified_heal, modified_fraction as modified_fractional_heal};
pub(crate) use resolve::{
    DamageRequest, DamageRuntime, ProportionalAdditionalDamageRequest,
    resolve_additional_damage_command, resolve_attack_command, resolve_avoided_attack_command,
    resolve_configured_replacement_damage_command, resolve_proportional_additional_damage_command,
};
use resolve::{DirectOptions, direct_damage};

#[cfg(test)]
use affinity::technique_bonus;
#[cfg(test)]
use resolve::{composed_damage_rates, minimum_damage_for_direct_formula};

pub(crate) struct Handler;

pub fn supports_origin_damage(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [0 | 1, raw_attr, rate] if AttrId::from_raw(*raw_attr).is_some() && *rate >= 0
    )
}

pub(crate) fn supports_buff_group_damage(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 4
        && matches!(
            behavior.args.as_slice(),
            [1, attr, rate, group] if AttrId::from_raw(*attr).is_some() && *rate >= 0 && *group > 0
        )
}

pub fn supports_attribute_damage(behavior: &ParsedBehavior) -> bool {
    let [mode, raw_attr, rate] = behavior.args.as_slice() else {
        return false;
    };
    *rate > 0
        && matches!(
            (*mode, AttrId::from_raw(*raw_attr)),
            (
                0,
                Some(AttrId::LostHp | AttrId::Hp | AttrId::Attack | AttrId::RealityDef)
            ) | (1, Some(AttrId::CurrentHp | AttrId::Hp))
                | (2, Some(AttrId::Attack))
        )
}

pub fn supports_bloodlust(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [rate] if *rate > 0)
}

pub(crate) fn leech_rate(
    managers: &crate::engine::manager::BattleManagers,
    source_uid: i64,
    attack_rate: i32,
) -> i32 {
    attack_rate
        .saturating_add(managers.attribute.get(source_uid, AttrId::LeechRate))
        .saturating_add(managers.buff.attribute_delta(source_uid, AttrId::LeechRate))
}

pub(crate) fn leech_amount(
    managers: &crate::engine::manager::BattleManagers,
    source_uid: i64,
    damage: i32,
    attack_rate: i32,
) -> i32 {
    leech(managers, source_uid, attack_rate, damage).amount(damage)
}

pub(crate) fn leech_efficacy(
    managers: &crate::engine::manager::BattleManagers,
    source_uid: i64,
) -> i32 {
    let (healing_taken_delta, cure_up_delta) = heal::healing_taken_terms(source_uid, managers);
    let base_healing_taken = 1000_i32
        .saturating_add(healing_taken_delta)
        .saturating_sub(
            managers
                .buff
                .buff_act_scalar(source_uid, BuffActKind::InjuryAbsorb),
        )
        .max(0);
    let cure_up = 1000_i32.saturating_add(cure_up_delta).max(0);
    crate::engine::damage::scale_permille(base_healing_taken, cure_up)
}

pub(crate) fn leech(
    managers: &crate::engine::manager::BattleManagers,
    source_uid: i64,
    attack_rate: i32,
    hit_amount: i32,
) -> crate::engine::manager::hp::HpLeech {
    crate::engine::manager::hp::HpLeech {
        rate: leech_rate(managers, source_uid, attack_rate),
        efficacy: leech_efficacy(managers, source_uid),
        hit_amount,
    }
}

impl BehaviorHandler for Handler {
    fn references(behavior: &ParsedBehavior) -> crate::engine::skill::rule::RuleReferences {
        crate::engine::skill::rule::RuleReferences {
            skills: Vec::new(),
            buffs: behavior
                .spec
                .is(crate::engine::skill::behavior::registry::DAMAGE_REAL_LOST_LIFE_KEY)
                .then(|| behavior.arg(0))
                .flatten()
                .filter(|buff_id| *buff_id > 0)
                .into_iter()
                .collect(),
            models: Vec::new(),
            summons: Vec::new(),
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        Self::emit_ops_with_catalog(context, behavior, None)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &crate::engine::skill::effect::SkillEffectSlot,
        catalog: &crate::engine::skill::effect::SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        Self::emit_ops_with_catalog(context, &slot.behavior, Some(catalog))
    }
}

impl Handler {
    fn emit_ops_with_catalog(
        context: BehaviorOpContext<'_>,
        behavior: &ParsedBehavior,
        catalog: Option<&crate::engine::skill::effect::SkillEffectCatalog>,
    ) -> Option<Vec<RuleOp>> {
        let origin = crate::engine::skill::behavior::command_origin(behavior)?;
        let source_uid = context.source_uid;
        let target_uid = context.target_uid;
        let performs_extra_action = crate::engine::skill::action::performs_extra_action(
            context.target.active_card_index,
            context.target.active_skill_mode,
            context.target.extra_skill_kind,
        );
        let force_critical = || {
            if !performs_extra_action {
                return false;
            }
            let features = context.managers.buff.active_features(&context.managers.hp);
            crate::engine::skill::buff_act::must_crit_and_fix_temp_attr::forces_critical(
                &features,
                source_uid,
                performs_extra_action,
            )
        };
        let heal = |amount, kind| {
            if amount <= 0 {
                Vec::new()
            } else {
                vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(
                    HpHeal {
                        origin,
                        source_uid,
                        target_uid,
                        amount,
                        config_effect: behavior.config_effect,
                        kind,
                    },
                )))]
            }
        };
        match behavior.spec.kind {
            BehaviorKind::Heal if crate::engine::skill::behavior::registry::find(behavior).is_some() => {
                let is_crit = !heal::is_full_restore(behavior)
                    && context.determinism.roll_hidden_crit(
                        context.active_skill_id,
                        source_uid,
                        target_uid,
                        crit_chance(source_uid, target_uid, context.pool, context.managers, &[]),
                    );
                return heal::amount(
                    source_uid,
                    target_uid,
                    context.pool,
                    context.managers,
                    &context.modifiers.attack_attributes,
                    is_crit,
                    behavior,
                )
                .map(|amount| {
                    heal(
                        amount,
                        if is_crit {
                            HpHealKind::Critical
                        } else {
                            HpHealKind::Normal
                        },
                    )
                });
            }
            BehaviorKind::HealCantCrit
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::HEAL_CANT_CRIT_KEY) =>
            {
                return heal::noncritical_ops(context, behavior, origin);
            }
            BehaviorKind::HealCantCrit
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::MONSTER_HEAL_CANT_CRIT_KEY) =>
            {
                return heal::noncritical_ops(context, behavior, origin);
            }
            BehaviorKind::HealByTwoAttr
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::HEAL_BY_TWO_ATTR_KEY) =>
            {
                return heal::two_attribute_amount(
                    context.source_uid,
                    context.target_uid,
                    context.managers,
                    &context.modifiers.attack_attributes,
                    behavior,
                )
                .map(|amount| heal(amount, HpHealKind::Normal));
            }
            BehaviorKind::Bloodlust
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::BLOODLUST_KEY) =>
            {
                let [rate] = behavior.args.as_slice() else {
                    return None;
                };
                return Some(heal(
                    leech_amount(
                        context.managers,
                        source_uid,
                        context.target.action_damage_amount,
                        *rate,
                    ),
                    HpHealKind::Bloodlust,
                ));
            }
            BehaviorKind::OriginDamage | BehaviorKind::OriginDamageCanCrit
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::ORIGIN_DAMAGE_KEY)
                    || behavior
                        .spec
                        .is(crate::engine::skill::behavior::registry::ORIGIN_DAMAGE_CAN_CRIT_KEY) =>
            {
                let is_crit = behavior.spec.kind == BehaviorKind::OriginDamageCanCrit
                    && (force_critical()
                        || context.determinism.roll_hidden_crit(
                            context.active_skill_id,
                            source_uid,
                            target_uid,
                            crit_chance(
                                source_uid,
                                target_uid,
                                context.pool,
                                context.managers,
                                &[],
                            ),
                        ));
                let origin_attack_attributes =
                    context.modifiers.origin_attack_attributes(target_uid);
                let amount = origin::amount(
                    source_uid,
                    target_uid,
                    origin::OriginRuntime {
                        managers: context.managers,
                        pool: context.pool,
                        performs_extra_action,
                        origin_damage_rate_bonus: context.modifiers.origin_damage_rate_bonus,
                    },
                    &origin_attack_attributes,
                    is_crit,
                    behavior,
                )?;
                if amount <= 0 {
                    return Some(Vec::new());
                }
                let hurt = HurtInfoData {
                    from_uid: source_uid,
                    is_crit,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: if behavior.spec.kind == BehaviorKind::OriginDamage {
                        behavior.effect_id
                    } else {
                        context.active_skill_id
                    },
                    skill_id: context.target.active_skill_id,
                    damage_from: HurtDamageFromType::SkillEffect,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: if is_crit {
                        EffectType::Origincrit as i32
                    } else {
                        EffectType::Origindamage as i32
                    },
                    display_amount: None,
                };
                let command = HpCommand::Damage(HpDamage {
                    origin,
                    source_uid,
                    target_uid,
                    amount,
                    config_effect: behavior.config_effect,
                    effect_kind: DamageEffectKind::Genesis,
                    typed_attack: None,
                    assassinate: false,
                    ignore_riposte: false,
                    hurt,
                    leech: None,
                });
                return Some(vec![RuleOp::Command(BattleCommand::Hp(command))]);
            }
            BehaviorKind::OriginDamageByAttrAndBuffGroupSize
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::ORIGIN_DAMAGE_BY_ATTR_AND_BUFF_GROUP_SIZE_KEY) =>
            {
                let is_crit = force_critical()
                    || context.determinism.roll_hidden_crit(
                        context.active_skill_id,
                        source_uid,
                        target_uid,
                        crit_chance(source_uid, target_uid, context.pool, context.managers, &[]),
                    );
                let origin_attack_attributes =
                    context.modifiers.origin_attack_attributes(target_uid);
                let amount = origin::buff_group_amount(
                    source_uid,
                    target_uid,
                    origin::OriginRuntime {
                        managers: context.managers,
                        pool: context.pool,
                        performs_extra_action,
                        origin_damage_rate_bonus: 0,
                    },
                    &origin_attack_attributes,
                    is_crit,
                    behavior,
                )?;
                if amount <= 0 {
                    return Some(Vec::new());
                }
                return Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                    HpLoss {
                        origin,
                        source_uid,
                        target_uid,
                        amount,
                        config_effect: behavior.config_effect,
                        hurt: Some(HurtInfoData {
                            from_uid: source_uid,
                            is_crit,
                            career_restraint: false,
                            reduce_hp: 0,
                            effect_id: context.active_skill_id,
                            skill_id: context.target.active_skill_id,
                            damage_from: HurtDamageFromType::SkillEffect,
                            buff_act_id: 0,
                            buff_uid: 0,
                            hurt_effect_type: if is_crit {
                                EffectType::Origincrit as i32
                            } else {
                                EffectType::Origindamage as i32
                            },
                            display_amount: None,
                        }),
                    },
                )))]);
            }
            BehaviorKind::OriginDamageByTeamAttr
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::ORIGIN_DAMAGE_BY_TEAM_ATTR_KEY) =>
            {
                let amount = origin::team_attribute_amount(
                    source_uid,
                    target_uid,
                    origin::OriginRuntime {
                        managers: context.managers,
                        pool: context.pool,
                        performs_extra_action,
                        origin_damage_rate_bonus: 0,
                    },
                    behavior,
                )?;
                if amount <= 0 {
                    return Some(Vec::new());
                }
                return Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                    HpLoss {
                        origin,
                        source_uid,
                        target_uid,
                        amount,
                        config_effect: behavior.config_effect,
                        hurt: Some(HurtInfoData {
                            from_uid: source_uid,
                            is_crit: false,
                            career_restraint: false,
                            reduce_hp: 0,
                            effect_id: context.active_skill_id,
                            skill_id: context.target.active_skill_id,
                            damage_from: HurtDamageFromType::SkillEffect,
                            buff_act_id: 0,
                            buff_uid: 0,
                            hurt_effect_type: EffectType::Origindamage as i32,
                            display_amount: Some(amount),
                        }),
                    },
                )))]);
            }
            BehaviorKind::ButterflyDamage
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::BUTTERFLY_DAMAGE_KEY) =>
            {
                let [base_rate, raw_step, rate_per_step, raw_cap] = behavior.args.as_slice() else {
                    return None;
                };
                if *raw_step <= 0 || *raw_cap < 0 {
                    return None;
                }
                let gauge_raw = context
                    .managers
                    .gauge
                    .raw_value(crate::engine::mechanic::lingering_glow::key(
                        context.source_team,
                    ))
                    .unwrap_or_default();
                let allied_sources = context
                    .pool
                    .allies(source_uid)
                    .iter()
                    .map(|entity| entity.uid)
                    .collect::<Vec<_>>();
                let recorded_damage = context
                    .managers
                    .hp
                    .skill_damage_from_sources(target_uid, &allied_sources);
                let formula = if matches!((*raw_step, *raw_cap), (100_000, 600_000)) {
                    scaled_butterfly_damage
                } else {
                    butterfly_damage
                };
                let amount = formula(
                    recorded_damage,
                    *base_rate,
                    gauge_raw,
                    *raw_step,
                    *rate_per_step,
                    *raw_cap,
                );
                if amount <= 0 {
                    return Some(Vec::new());
                }
                return Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                    HpDamage {
                        origin,
                        source_uid,
                        target_uid,
                        amount,
                        config_effect: behavior.config_effect,
                        effect_kind: DamageEffectKind::Genesis,
                        typed_attack: None,
                        assassinate: false,
                        ignore_riposte: false,
                        hurt: HurtInfoData {
                            from_uid: source_uid,
                            is_crit: false,
                            career_restraint: false,
                            reduce_hp: 0,
                            effect_id: context.active_skill_id,
                            skill_id: context.active_skill_id,
                            damage_from: HurtDamageFromType::SkillEffect,
                            buff_act_id: 0,
                            buff_uid: 0,
                            hurt_effect_type: EffectType::Origindamage as i32,
                            display_amount: Some(amount),
                        },
                        leech: None,
                    },
                )))]);
            }
            BehaviorKind::LostAllLifeByAttr
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::LOST_ALL_LIFE_BY_ATTR_KEY) =>
            {
                let [raw_current_hp, current_rate, raw_max_hp, max_rate] = behavior.args.as_slice()
                else {
                    return None;
                };
                if AttrId::from_raw(*raw_current_hp) != Some(AttrId::CurrentHp)
                    || AttrId::from_raw(*raw_max_hp) != Some(AttrId::Hp)
                    || *current_rate < 0
                    || *max_rate < 0
                {
                    return None;
                }
                let source_max = context.managers.hp.max(source_uid).max(0);
                return Some(
                    context
                        .pool
                        .active_entities()
                        .filter_map(|entity| {
                            let hp = context.managers.hp.get(entity.uid);
                            let floor = crate::engine::damage::scale_permille(
                                hp.max,
                                context.managers.buff.lost_life_floor_permille(entity.uid),
                            );
                            let requested =
                                crate::engine::damage::scale_permille(hp.current, *current_rate)
                                    .min(crate::engine::damage::scale_permille(
                                        source_max, *max_rate,
                                    ))
                                    .min((hp.current - floor).max(0));
                            (requested > 0).then_some(RuleOp::Command(BattleCommand::Hp(
                                HpCommand::Lose(HpLoss {
                                    origin,
                                    source_uid,
                                    target_uid: entity.uid,
                                    amount: requested,
                                    config_effect: behavior.config_effect,
                                    hurt: Some(HurtInfoData {
                                        from_uid: source_uid,
                                        is_crit: false,
                                        career_restraint: false,
                                        reduce_hp: 0,
                                        effect_id: context.active_skill_id,
                                        skill_id: context.target.active_skill_id,
                                        damage_from: HurtDamageFromType::SkillEffect,
                                        buff_act_id: 0,
                                        buff_uid: 0,
                                        hurt_effect_type: 0,
                                        display_amount: None,
                                    }),
                                }),
                            )))
                        })
                        .collect(),
                );
            }
            BehaviorKind::DamageRealLostLife
                if behavior
                    .spec
                    .is(crate::engine::skill::behavior::registry::DAMAGE_REAL_LOST_LIFE_KEY) =>
            {
                let [replacement_buff_id, count_scope, rate_per_character] =
                    behavior.args.as_slice()
                else {
                    return None;
                };
                if *replacement_buff_id <= 0 || *count_scope != 3 || *rate_per_character <= 0 {
                    return None;
                }
                let replacement = crate::engine::skill::buff_act::attr_only_cal_damage_replace_attr_ad_creator::configured_skill_replacement(
                    context.managers.buff.definition_features(*replacement_buff_id),
                    source_uid,
                    &context.managers.hp,
                )?;
                let character_count = context
                    .pool
                    .active_entities()
                    .filter(|entity| context.managers.hp.current(entity.uid) > 0)
                    .count() as i32;
                let mut source = context.pool.entity(source_uid)?.clone();
                source.damage_type = crate::engine::skill::target::EntityDamageType::Reality;
                let target = context.pool.entity(target_uid)?;
                let mut target_modifiers = context.modifiers.clone();
                if let Some(catalog) = catalog {
                    let mut target_context = *context.target;
                    target_context.hit_source_uid = source_uid;
                    target_context.hit_skill_is_attack =
                        Some(catalog.is_attack(context.active_skill_id));
                    target_context.hit_target_uid = target_uid;
                    target_context.runtime_target_uid = target_uid;
                    crate::engine::skill::behavior::rate::emit_passive_hit_attributes(
                        &mut target_modifiers,
                        source_uid,
                        context.active_skill_id,
                        &source.passive_skills,
                        crate::engine::skill::behavior::rate::RateRuntime {
                            effects: catalog,
                            managers: context.managers,
                            pool: context.pool,
                            context: target_context,
                        },
                        context.determinism,
                        crate::engine::skill::behavior::rate::PassiveHitScope::default(),
                    );
                    let incoming_modifiers =
                        crate::engine::skill::behavior::rate::incoming_target_attack_modifiers(
                            source_uid,
                            target_uid,
                            context.active_skill_id,
                            crate::engine::skill::behavior::rate::RateRuntime {
                                effects: catalog,
                                managers: context.managers,
                                pool: context.pool,
                                context: *context.target,
                            },
                            context.determinism,
                        );
                    target_modifiers.merge(incoming_modifiers);
                }
                let mut attack_attributes = target_modifiers.primary_attack_attributes();
                attack_attributes.extend(
                    crate::engine::skill::buff_act::incoming_target_attack_attributes(
                        context.managers,
                        target_uid,
                        source.damage_type,
                        context
                            .managers
                            .catalog()
                            .skill_is_big(context.active_skill_id),
                    ),
                );
                let is_crit = context.determinism.roll_hidden_crit(
                    context.active_skill_id,
                    source_uid,
                    target_uid,
                    crit_chance(
                        source_uid,
                        target_uid,
                        context.pool,
                        context.managers,
                        &attack_attributes,
                    ),
                );
                let rate = character_count * *rate_per_character;
                let (kind, damage) = direct_damage(
                    DamageRequest {
                        source_uid,
                        action_owner_uid: source_uid,
                        target_uid,
                        skill_id: context.active_skill_id,
                        rate,
                        rate_terms: &[],
                        attack_bonus: target_modifiers.caster_attack_bonus,
                        attack_attributes: &attack_attributes,
                        career_ratio_bonus: target_modifiers.career_ratio_bonus,
                        attack_career: target_modifiers.attack_career,
                        additional_attack_career: target_modifiers.additional_attack_career,
                        force_career_restraint: target_modifiers.force_career_restraint,
                        critical_multiplier_remainder: 0,
                        is_conduit: context
                            .managers
                            .conduit
                            .owns_skill(source_uid, context.active_skill_id),
                        is_crit,
                        extra_skill_kind: context.target.extra_skill_kind,
                        performs_extra_action,
                    },
                    DamageRuntime {
                        fight_version: context.managers.fight_version(),
                        pool: context.pool,
                        attributes: &context.managers.attribute,
                        buffs: &context.managers.buff,
                        target_buffs: &context.managers.buff,
                        hp: &context.managers.hp,
                        fields: Some((&context.managers.field, context.managers.catalog())),
                        emitter: Some(&context.managers.emitter),
                        team_inspiration: 0,
                    },
                    &source,
                    target,
                    DirectOptions {
                        base_rate: rate,
                        added_rate: 0,
                        formula: replacement.formula,
                        attack_replacement: Some(replacement),
                    },
                );
                let mut ops = vec![
                    RuleOp::Command(BattleCommand::Buff(
                        crate::engine::manager::buff::BuffCommand::GrantUsingChildUid(
                            crate::engine::manager::buff::BuffGrant {
                                origin,
                                source_uid,
                                target_uid: source_uid,
                                buff_id: *replacement_buff_id,
                                amount: None,
                                occurrences: 1,
                                child_uid_reservations: 0,
                            },
                        ),
                    )),
                    RuleOp::Command(BattleCommand::Buff(
                        crate::engine::manager::buff::BuffCommand::RemoveAfterTrigger(
                            crate::engine::manager::buff::BuffRemove {
                                origin,
                                target_uid: source_uid,
                                selector: crate::engine::manager::buff::BuffRemoveSelector::ExactId(
                                    *replacement_buff_id,
                                ),
                            },
                        ),
                    )),
                ];
                if damage.amount > 0 {
                    ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                        HpDamage {
                            origin,
                            source_uid,
                            target_uid,
                            amount: damage.amount,
                            config_effect: behavior.config_effect,
                            effect_kind: if is_crit {
                                DamageEffectKind::Critical
                            } else {
                                DamageEffectKind::Normal
                            },
                            typed_attack: Some(kind),
                            assassinate: false,
                            ignore_riposte: false,
                            hurt: HurtInfoData {
                                from_uid: source_uid,
                                is_crit,
                                career_restraint: restrains_target_either(
                                    context.managers.catalog(),
                                    target_modifiers.attack_career.unwrap_or(source.career),
                                    target_modifiers.additional_attack_career,
                                    target,
                                ),
                                reduce_hp: 0,
                                effect_id: context.active_skill_id,
                                skill_id: context.target.active_skill_id,
                                damage_from: HurtDamageFromType::SkillEffect,
                                buff_act_id: 0,
                                buff_uid: 0,
                                hurt_effect_type: if is_crit {
                                    EffectType::Crit as i32
                                } else {
                                    EffectType::Damage as i32
                                },
                                display_amount: None,
                            },
                            leech: None,
                        },
                    ))));
                }
                return Some(ops);
            }
            _ => {}
        }
        if behavior
            .spec
            .is(crate::engine::skill::behavior::registry::DAMAGE_KEY)
        {
            let origin_attack_attributes = context
                .modifiers
                .origin_attack_attributes(context.target_uid);
            let amount = origin::amount(
                context.source_uid,
                context.target_uid,
                origin::OriginRuntime {
                    managers: context.managers,
                    pool: context.pool,
                    performs_extra_action,
                    origin_damage_rate_bonus: 0,
                },
                &origin_attack_attributes,
                false,
                behavior,
            )?;
            return Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                HpDamage {
                    origin,
                    source_uid: context.source_uid,
                    target_uid: context.target_uid,
                    amount,
                    config_effect: behavior.config_effect,
                    effect_kind: DamageEffectKind::Genesis,
                    typed_attack: None,
                    assassinate: false,
                    ignore_riposte: false,
                    hurt: HurtInfoData {
                        from_uid: context.source_uid,
                        is_crit: false,
                        career_restraint: false,
                        reduce_hp: 0,
                        effect_id: context.active_skill_id,
                        skill_id: context.target.active_skill_id,
                        damage_from: HurtDamageFromType::SkillEffect,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type: EffectType::Origindamage as i32,
                        display_amount: None,
                    },
                    leech: None,
                },
            )))]);
        }
        if !behavior
            .spec
            .is(crate::engine::skill::behavior::registry::DAMAGE2_KEY)
        {
            return None;
        }
        let amount = behavior.args.first().copied()?;
        if amount <= 0 {
            return Some(Vec::new());
        }
        Some(vec![RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
            HpLoss {
                origin,
                source_uid: context.source_uid,
                target_uid: context.target_uid,
                amount,
                config_effect: behavior.config_effect,
                hurt: Some(HurtInfoData {
                    from_uid: context.source_uid,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: context.active_skill_id,
                    skill_id: context.target.active_skill_id,
                    damage_from: if context.active_skill_id != 0 {
                        HurtDamageFromType::SkillEffect
                    } else {
                        HurtDamageFromType::Skill
                    },
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: 0,
                    display_amount: None,
                }),
            },
        )))])
    }
}

pub(crate) fn supports_butterfly_damage(behavior: &ParsedBehavior) -> bool {
    matches!(behavior.args.as_slice(), [_, step, _, cap] if *step > 0 && *cap >= 0)
}

pub(crate) fn supports_heal(behavior: &ParsedBehavior) -> bool {
    match behavior.args.as_slice() {
        [amount] => *amount >= 0,
        [mode @ (0 | 1), raw_attr, rate] => {
            *mode <= 1 && AttrId::from_raw(*raw_attr).is_some() && *rate >= 0
        }
        _ => false,
    }
}

pub(crate) fn supports_attr_heal(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [mode @ (0 | 1), raw_attr, rate]
            if *mode <= 1 && AttrId::from_raw(*raw_attr).is_some() && *rate >= 0
    )
}

pub(crate) fn supports_two_attr_heal(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [1, raw_missing_hp, missing_rate, 0, raw_max_hp, max_hp_rate]
            if AttrId::from_raw(*raw_missing_hp) == Some(AttrId::LostHp)
                && AttrId::from_raw(*raw_max_hp) == Some(AttrId::Hp)
                && *missing_rate >= 0
                && *max_hp_rate >= 0
    )
}

pub(crate) fn supports_team_attr_damage(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [1, raw_attr, rate] if AttrId::from_raw(*raw_attr).is_some() && *rate >= 0
    )
}

pub(crate) fn supports_lost_all_life_by_attr(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [raw_current_hp, current_rate, raw_max_hp, max_rate]
            if AttrId::from_raw(*raw_current_hp) == Some(AttrId::CurrentHp)
                && AttrId::from_raw(*raw_max_hp) == Some(AttrId::Hp)
                && *current_rate >= 0
                && *max_rate >= 0
    )
}

pub(crate) fn supports_damage_real_lost_life(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [replacement_buff_id, 3, rate_per_character]
            if *replacement_buff_id > 0 && *rate_per_character > 0
    )
}

#[cfg(test)]
mod tests;
