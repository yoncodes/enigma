use sonettobuf::{ActEffect, fight_hurt_info::ImmunityFromType};

use crate::engine::{
    fight::versions::{AbsorbHurtMapLayout, FightVersion, WireProfile},
    manager::{
        hp::{DamageImmunity, HpChanges, HpSegmentAdvance},
        shield::ShieldChanges,
    },
    packet::effect::EffectPacket,
};

pub(crate) fn projected_hurt_display_amount(changes: &HpChanges) -> Option<i32> {
    let hurt = changes.hp?.hurt?;
    if changes.fake_hp_consumed.is_none()
        && !changes.team_shared_shield_present
        && changes
            .shared_hurt
            .as_ref()
            .is_none_or(|shared| shared.shares.is_empty())
        && changes.publishes_hit
        && let Some(damage) = changes.damage
        && damage.hurt.display_amount.is_none()
        && matches!(
            damage.hurt.damage_from,
            crate::engine::manager::hp::HurtDamageFromType::Skill
                | crate::engine::manager::hp::HurtDamageFromType::SkillEffect
                | crate::engine::manager::hp::HurtDamageFromType::Buff
                | crate::engine::manager::hp::HurtDamageFromType::Additional
        )
        && changes
            .shield_absorbed
            .is_some_and(|shield| (1..damage.amount).contains(&shield.before))
    {
        return Some(damage.amount);
    }
    hurt.display_amount
}

pub(super) fn project_hp(
    changes: &HpChanges,
    writes_reduce_hp: bool,
    wire: WireProfile,
) -> Vec<ActEffect> {
    if let Some(config_effect) = changes.kill {
        if wire.version == FightVersion::V7
            && let Some(hp) = changes.hp
            && hp.hurt.is_some()
        {
            let hp = apply_hp_wire_layout(hp, writes_reduce_hp);
            let mut effect = EffectPacket::hp_with_hurt_info_and_toughness_layout(
                hp,
                changes.toughness,
                wire.version,
                wire.absorb,
            );
            if wire.schema.includes_immunity_from_type()
                && let Some(hurt) = &mut effect.hurt_info
            {
                hurt.immunity_from_type = Some(ImmunityFromType::None as i32);
            }
            return vec![effect];
        }
        return vec![EffectPacket::kill(changes.target_uid, config_effect)];
    }
    let mut effects = Vec::new();
    // A shared hit lands after its stack update and every ally's share.
    if let Some(shared) = &changes.shared_hurt {
        effects.extend(EffectPacket::recorded_buff_changes(&shared.consumed));
        for share in &shared.shares {
            effects.extend(project_hp(share, writes_reduce_hp, wire));
            if let Some(leech) = &share.leech {
                effects.extend(project_hp(leech, writes_reduce_hp, wire));
            }
        }
    }
    if let Some(shield) = changes
        .shield_absorbed
        .filter(|shield| wire.version == FightVersion::V6 && shield.absorbed > 0)
    {
        effects.push(EffectPacket::shield(
            shield.target_uid,
            shield.after,
            changes
                .damage
                .map(|damage| damage.hurt.hurt_effect_type)
                .unwrap_or_default(),
        ));
    }
    if let Some(shield) = changes.shield_granted {
        effects.push(EffectPacket::shield_value_change(
            shield.target_uid,
            shield.added,
        ));
    }
    let hp_effect = if let Some(hp) = changes.hp {
        let mut hp = apply_hp_wire_layout(hp, writes_reduce_hp);
        if let Some(hurt) = &mut hp.hurt {
            hurt.display_amount = projected_hurt_display_amount(changes);
        }
        Some(
            hp.hurt
                .filter(|hurt| {
                    hurt.damage_from == crate::engine::manager::hp::HurtDamageFromType::Buff
                })
                .map(|hurt| {
                    EffectPacket::damage_by_buff_act_with_hurt_info_layout(
                        hp,
                        hurt.buff_act_id,
                        wire.version,
                        wire.absorb,
                    )
                })
                .unwrap_or_else(|| {
                    EffectPacket::hp_with_hurt_info_and_toughness_layout(
                        hp,
                        changes.toughness,
                        wire.version,
                        wire.absorb,
                    )
                }),
        )
    } else {
        changes.damage.map(|damage| {
            EffectPacket::fully_absorbed_damage_with_toughness_layout(
                changes.target_uid,
                damage,
                changes.toughness,
                wire.version,
                wire.absorb,
            )
        })
    };
    if let Some(mut effect) = hp_effect {
        if wire.schema.includes_buff_act_heal_id()
            && changes
                .hp
                .is_some_and(|hp| hp.hurt.is_none() && hp.config_effect == 0)
            && changes.origin.domain == crate::engine::skill::rule::RuleDomain::BuffAct
        {
            effect.buff_act_id = Some(changes.origin.key.opcode);
        }
        if wire.schema.includes_immunity_from_type()
            && let Some(hurt) = &mut effect.hurt_info
        {
            hurt.immunity_from_type = Some(match changes.damage_immunity {
                None => ImmunityFromType::None as i32,
                Some(DamageImmunity::RippleBalance) => ImmunityFromType::Narcissus as i32,
            });
        }
        apply_absorbed_shield_wire(
            &mut effect,
            changes.fake_hp_consumed,
            changes.team_shared_shield_absorbed,
            changes.shield_absorbed,
            wire.version,
            wire.absorb,
        );
        effects.push(effect);
    }
    if let Some(removed) = &changes.team_shared_shield_removed {
        effects.extend(EffectPacket::recorded_buff_changes(removed));
    }
    if let Some(removed) = &changes.shield_broken {
        effects.push(EffectPacket::shield_delete(
            removed.absorption.target_uid,
            removed.absorption.after,
        ));
        effects.extend(EffectPacket::recorded_buff_changes(&removed.carrier));
    }
    if let Some(expired) = &changes.post_damage_expiry {
        effects.extend(EffectPacket::recorded_buff_changes(expired));
    }
    if let Some(max_hp) = changes.max_hp {
        let wire = (changes.origin.domain == crate::engine::skill::rule::RuleDomain::BuffAct)
            .then(|| {
                crate::engine::skill::buff_act::wire::find(
                    changes.origin.key.opcode,
                    changes.origin.key.type_name,
                )
                .and_then(|definition| definition.max_hp)
            })
            .flatten();
        let plan = wire.map_or(
            crate::engine::skill::buff_act::wire::MaxHpWirePlan {
                max_hp_repeats: 1,
                current_hp_repeats: 1,
                buff_act_id: 0,
            },
            |rule| {
                max_hp
                    .replaced_removal
                    .then(|| rule.replaced_removal_plan())
                    .flatten()
                    .unwrap_or_else(|| {
                        rule.plan(
                            changes.source_uid,
                            changes.target_uid,
                            max_hp.before_current,
                            max_hp.after_current,
                            max_hp.delta,
                        )
                    })
            },
        );
        for index in 0..plan.max_hp_repeats {
            effects.push(EffectPacket::max_hp_change(
                max_hp.target_uid,
                max_hp.after_max,
                plan.buff_act_id,
            ));
            if index < plan.current_hp_repeats {
                effects.push(EffectPacket::current_hp_change(
                    max_hp.target_uid,
                    max_hp.after_current,
                ));
            }
        }
        if let Some(source_max_hp) = max_hp.source_max_hp {
            effects.push(EffectPacket::max_hp_change(
                changes.source_uid,
                source_max_hp,
                0,
            ));
        }
    }
    if let Some(HpSegmentAdvance::Snapshot(entity)) = &changes.next_segment {
        effects.push(EffectPacket::multi_hp_change(entity.as_ref().clone()));
    }
    if let Some(death) = changes.death {
        effects.push(EffectPacket::dead(death.transition().target_uid));
    }
    effects
}

pub(super) fn project_shield(changes: &ShieldChanges) -> Vec<ActEffect> {
    let shield = changes.hp.as_ref().and_then(|hp| hp.shield_granted);
    if let Some(buff) = &changes.buff {
        let mut effects = EffectPacket::recorded_buff_changes(buff);
        if let Some(shield) = shield
            && let Some(marker) = effects.iter_mut().find(|effect| {
                effect.effect_type == Some(sonettobuf::effect_type_enum::EffectType::Shield as i32)
            })
        {
            marker.effect_num = Some(shield.after);
        } else if let Some(shield) = shield {
            effects.insert(
                0,
                EffectPacket::shield_value_change(shield.target_uid, shield.added),
            );
        }
        changes
            .retired
            .iter()
            .map(|retired| EffectPacket::shield_delete(retired.target_uid, retired.value))
            .chain(effects)
            .collect()
    } else if let Some(shield) = changes.team_shared {
        vec![EffectPacket::buff_act_info(
            shield.owner_uid,
            shield.buff_uid,
            shield.buff_act_id,
            vec![shield.after],
            String::new(),
            0,
        )]
    } else {
        shield
            .map(|shield| EffectPacket::shield_value_change(shield.target_uid, shield.added))
            .into_iter()
            .collect()
    }
}

fn apply_absorbed_shield_wire(
    effect: &mut ActEffect,
    fake_hp: Option<crate::engine::manager::hp::FakeHpConsumption>,
    team_shared: Option<crate::engine::manager::hp::TeamSharedShieldAbsorption>,
    shield: Option<crate::engine::manager::hp::ShieldChange>,
    layout: FightVersion,
    absorb_map_layout: AbsorbHurtMapLayout,
) {
    if layout != FightVersion::V7
        || (fake_hp.is_none() && team_shared.is_none() && shield.is_none())
    {
        return;
    }
    let Some(hurt) = &mut effect.hurt_info else {
        return;
    };
    let team_shared = team_shared
        .map(|change| format!("{}#{}", change.buff_uid, change.consumed))
        .unwrap_or_default();
    let fake_hp = fake_hp
        .map(|change| format!("{}#{}", change.buff_uid, change.consumed))
        .unwrap_or_default();
    let shield = shield
        .map(|change| format!("{}#{}", change.buff_uid, change.absorbed))
        .unwrap_or_default();
    hurt.absorb_hurt_param = Some(match absorb_map_layout {
        AbsorbHurtMapLayout::TwoMaps => format!(
            r#"{{"reduceTeamShareShieldBuffMap":"{team_shared}","reduceShieldBuffMap":"{shield}"}}"#
        ),
        AbsorbHurtMapLayout::ThreeMaps => format!(
            r#"{{"consumeFakeHpBuffMap":"{fake_hp}","reduceTeamShareShieldBuffMap":"{team_shared}","reduceShieldBuffMap":"{shield}"}}"#
        ),
    });
}

fn apply_hp_wire_layout(
    mut change: crate::engine::manager::hp::HpChange,
    writes_reduce_hp: bool,
) -> crate::engine::manager::hp::HpChange {
    if !writes_reduce_hp && let Some(hurt) = &mut change.hurt {
        hurt.reduce_hp = 0;
    }
    change
}
