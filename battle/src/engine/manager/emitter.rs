use std::collections::HashMap;

use sonettobuf::{CardInfo, EnhanceInfoBox, Fight, FightEntityInfo, HeroAttribute};

use crate::engine::{
    entity::attr::AttrId,
    manager::{
        attribute::AttributeManager,
        buff::{ActiveBuffFeature, BuffManager},
        card::PlayedCard,
        hp::HpManager,
    },
    mechanic::impromptu::ImpromptuDefinition,
    skill::buff_act::{is_kind, registry::BuffActKind},
};

pub const UID: i64 = 99998;

pub(crate) fn activation_entity() -> FightEntityInfo {
    let attr = HeroAttribute {
        hp: Some(0),
        attack: Some(0),
        defense: Some(0),
        mdefense: Some(0),
        technic: Some(0),
        multi_hp_idx: Some(0),
        multi_hp_num: Some(0),
    };
    FightEntityInfo {
        uid: Some(UID),
        model_id: Some(0),
        skin: Some(0),
        position: Some(0),
        entity_type: Some(6),
        user_id: Some(0),
        ex_point: Some(0),
        ex_point_max: Some(0),
        level: Some(0),
        current_hp: Some(1),
        attr: Some(attr),
        ex_skill: Some(0),
        shield_value: Some(0),
        expoint_max_add: Some(0),
        buff_harm_statistic: Some(0),
        equip_uid: Some(0),
        trial_equip: Some(Default::default()),
        ex_skill_level: Some(0),
        base_attr: Some(attr),
        ex_skill_point_change: Some(0),
        team_type: Some(1),
        enhance_info_box: Some(EnhanceInfoBox {
            uid: Some(UID),
            ..Default::default()
        }),
        trial_id: Some(0),
        career: Some(0),
        status: Some(0),
        guard: Some(-1),
        sub_cd: Some(0),
        ex_point_type: Some(0),
        destiny_stone: Some(0),
        destiny_rank: Some(0),
        custom_unit_id: Some(0),
        ..Default::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmitterCard {
    pub card_index: i32,
    pub skill_id: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmitterAttack {
    pub index: i32,
    pub max: i32,
    pub split_count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmitterEnergyChange {
    pub requested_delta: i32,
    pub applied_delta: i32,
    pub after: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmitterSkillRate {
    pub act_id: i32,
    pub rate: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitterOperation {
    Enable(ImpromptuDefinition),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmitterCommand {
    pub origin: crate::engine::skill::rule::CommandOrigin,
    pub operation: EmitterOperation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmitterChange {
    pub origin: crate::engine::skill::rule::CommandOrigin,
    pub enabled_before: bool,
    pub enabled_after: bool,
}

#[derive(Debug, Clone, Default)]
pub struct EmitterManager {
    definition: Option<ImpromptuDefinition>,
    energy: i32,
    ally_uids: Vec<i64>,
    ally_attributes: HashMap<AttrId, i32>,
}

impl EmitterManager {
    pub fn seed(&mut self, fight: &Fight) {
        self.ally_uids = fight
            .attacker
            .as_ref()
            .map(|team| {
                team.entitys
                    .iter()
                    .filter_map(|entity| entity.uid)
                    .collect()
            })
            .unwrap_or_default();
    }

    pub(crate) fn living_ally_uids(&self, hp: &HpManager) -> Vec<i64> {
        self.ally_uids
            .iter()
            .copied()
            .filter(|uid| hp.current(*uid) > 0)
            .collect()
    }

    pub fn execute_command(&mut self, command: EmitterCommand) -> EmitterChange {
        let enabled_before = self.definition.is_some();
        match command.operation {
            EmitterOperation::Enable(definition) => self.enable(definition),
        }
        EmitterChange {
            origin: command.origin,
            enabled_before,
            enabled_after: self.definition.is_some(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.definition.is_some()
    }

    pub fn enable(&mut self, definition: ImpromptuDefinition) {
        self.definition = Some(definition);
    }

    pub fn inspiration_from_eureka(&self, applied_delta: i32) -> i32 {
        if self.definition.is_some() {
            (-applied_delta).max(0)
        } else {
            0
        }
    }

    pub fn collect_energy(&mut self, played: &[PlayedCard]) -> Option<EmitterEnergyChange> {
        if self.definition.is_none() || played.is_empty() {
            return None;
        }
        let delta = played
            .iter()
            .map(|played| played.card.energy.unwrap_or_default())
            .sum();
        Some(self.add_energy(delta))
    }

    pub fn can_spend(&self, cost: i32) -> bool {
        self.energy >= cost
    }

    pub fn energy(&self) -> i32 {
        self.energy
    }

    pub fn sync_fight(&self, fight: &mut Fight, inspiration_energy: Option<i32>) {
        if !self.is_enabled() {
            return;
        }
        let Some(attacker) = fight.attacker.as_mut() else {
            return;
        };
        if attacker.emitter.is_none() {
            attacker.emitter = Some(activation_entity());
        }
        attacker.emitter_info = Some(sonettobuf::EmitterInfo {
            energy: Some(inspiration_energy.unwrap_or(self.energy)),
        });
    }

    pub fn snapshot_ally_attributes(&mut self, buffs: &BuffManager, hp: &HpManager) {
        self.ally_attributes.clear();
        for attr_id in [
            AttrId::CriticalRate,
            AttrId::CriticalResistRate,
            AttrId::CriticalDmg,
            AttrId::CriticalDef,
            AttrId::DmgBonus,
            AttrId::DmgTakenReduction,
            AttrId::DmgHeal,
            AttrId::HealingDone,
            AttrId::LeechRate,
            AttrId::Penetration,
            AttrId::UltimateMight,
            AttrId::FinalDmgBonus,
            AttrId::FinalDmgReduction,
            AttrId::IncantationMight,
            AttrId::PlaymodeDmgIncrease,
            AttrId::PlaymodeDmgImmunity,
            AttrId::ReboundDmg,
            AttrId::ExtraDmg,
            AttrId::ReuseDmg,
        ] {
            self.ally_attributes.insert(
                attr_id,
                average_ally_derived_attribute(&self.ally_uids, buffs, hp, attr_id),
            );
        }
    }

    pub fn ally_attribute(&self, attr_id: AttrId) -> i32 {
        self.ally_attributes
            .get(&attr_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn add_energy(&mut self, delta: i32) -> EmitterEnergyChange {
        let before = self.energy;
        self.energy = self.energy.saturating_add(delta).max(0);
        EmitterEnergyChange {
            requested_delta: delta,
            applied_delta: self.energy - before,
            after: self.energy,
        }
    }

    pub fn finish_skill(&mut self) -> EmitterEnergyChange {
        self.add_energy(-self.energy)
    }

    pub fn skill_rate(&self, source_uid: i64, skill_id: i32) -> Option<EmitterSkillRate> {
        let definition = self.definition?;
        (source_uid == UID && skill_id == definition.skill_id() && self.energy > 0).then_some(
            EmitterSkillRate {
                act_id: definition.damage_up_act_id(),
                rate: definition.damage_rate(self.energy),
            },
        )
    }

    pub fn queue_card(&self, played_count: usize) -> Option<EmitterCard> {
        let definition = self.definition?;
        (self.energy > 0 && played_count > 0).then_some(EmitterCard {
            card_index: played_count as i32 + 1,
            skill_id: definition.skill_id(),
        })
    }

    pub fn card(&self, skill_id: i32) -> CardInfo {
        CardInfo {
            uid: Some(UID),
            skill_id: Some(skill_id),
            card_effect: Some(0),
            temp_card: Some(false),
            enchants: Vec::new(),
            card_type: Some(0),
            hero_id: Some(0),
            status: Some(0),
            target_uid: Some(0),
            extra_info: None,
            energy: Some(0),
            extra_infos: Vec::new(),
            area_red_or_blue: Some(0),
            heat_id: Some(0),
            music_note: None,
            card_dataes: Vec::new(),
        }
    }

    pub fn begin_attack(
        &self,
        source_uid: i64,
        index: i32,
        max: i32,
        split_count: i32,
    ) -> Option<EmitterAttack> {
        if self.definition.is_none() || source_uid != UID {
            return None;
        }
        Some(EmitterAttack {
            index,
            max,
            split_count,
        })
    }
}

pub fn average_ally_attribute_delta(
    emitter: &EmitterManager,
    attributes: &crate::engine::manager::attribute::AttributeManager,
    buffs: &BuffManager,
    hp: &HpManager,
    attr_id: AttrId,
) -> i32 {
    average_ally_attribute_delta_with(emitter, attributes, buffs, hp, attr_id, |_| 0)
}

pub(crate) fn average_ally_critical_rate_delta(
    managers: &crate::engine::manager::BattleManagers,
) -> i32 {
    average_ally_attribute_delta_with(
        &managers.emitter,
        &managers.attribute,
        &managers.buff,
        &managers.hp,
        AttrId::CriticalRate,
        |uid| crate::engine::skill::buff_act::equip_attr::critical_rate_delta(managers, uid),
    )
}

pub(crate) fn average_ally_base_attack(
    emitter: &EmitterManager,
    attributes: &AttributeManager,
    hp: &HpManager,
) -> Option<i32> {
    let allies = emitter.living_ally_uids(hp);
    if allies.is_empty() {
        return None;
    }
    Some(
        (allies
            .iter()
            .map(|uid| i64::from(attributes.base(*uid, AttrId::Attack)))
            .sum::<i64>()
            / allies.len() as i64) as i32,
    )
}

fn average_ally_attribute_delta_with(
    emitter: &EmitterManager,
    attributes: &crate::engine::manager::attribute::AttributeManager,
    buffs: &BuffManager,
    hp: &HpManager,
    attr_id: AttrId,
    extra_for_ally: impl Fn(i64) -> i32,
) -> i32 {
    let allies = emitter.living_ally_uids(hp);
    if allies.is_empty() {
        return 0;
    }
    if matches!(
        attr_id,
        AttrId::Hp
            | AttrId::Attack
            | AttrId::RealityDef
            | AttrId::MentalDef
            | AttrId::CriticalTechnique
    ) {
        return allies
            .iter()
            .map(|uid| i64::from(buffs.attribute_delta(*uid, attr_id)))
            .sum::<i64>()
            .checked_div(allies.len() as i64)
            .unwrap_or_default() as i32;
    }
    let features = buffs.active_features(hp);
    let delta = allies
        .iter()
        .map(|uid| {
            attributes
                .get(*uid, attr_id)
                .saturating_add(buffs.attribute_delta(*uid, attr_id))
                .saturating_add(buffs.fixed_attribute_delta(*uid, attr_id))
                .saturating_add(ally_derived_attribute(*uid, &features, buffs, hp, attr_id))
                .saturating_add(extra_for_ally(*uid))
        })
        .map(i64::from)
        .sum::<i64>()
        .checked_div(allies.len() as i64)
        .unwrap_or_default()
        .saturating_sub(i64::from(attributes.get(UID, attr_id)));
    delta.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

pub(crate) fn average_ally_attack_rate_remainder(
    emitter: &EmitterManager,
    buffs: &BuffManager,
    hp: &HpManager,
) -> Option<(i64, i64)> {
    let allies = emitter.living_ally_uids(hp);
    let count = i64::try_from(allies.len()).ok()?;
    if count <= 0 {
        return None;
    }
    let sum = allies
        .iter()
        .map(|uid| i64::from(buffs.attribute_delta(*uid, AttrId::Attack)))
        .sum::<i64>();
    Some((sum % count, count))
}

pub(crate) fn average_ally_flat_attack(
    emitter: &EmitterManager,
    attributes: &AttributeManager,
    buffs: &BuffManager,
    hp: &HpManager,
    features: &[ActiveBuffFeature],
) -> i32 {
    let allies = emitter.living_ally_uids(hp);
    if allies.is_empty() {
        return 0;
    }
    allies
        .iter()
        .map(|uid| {
            i64::from(buffs.fixed_attribute_delta(*uid, AttrId::Attack))
                + i64::from(crate::engine::skill::buff_act::fix_attr_add_from::credit(
                    attributes,
                    features,
                    *uid,
                    AttrId::Attack,
                ))
        })
        .sum::<i64>()
        .checked_div(allies.len() as i64)
        .unwrap_or_default() as i32
}

fn average_ally_derived_attribute(
    ally_uids: &[i64],
    buffs: &BuffManager,
    hp: &HpManager,
    attr_id: AttrId,
) -> i32 {
    let allies: Vec<i64> = ally_uids
        .iter()
        .copied()
        .filter(|uid| hp.current(*uid) > 0)
        .collect();
    if allies.is_empty() {
        return 0;
    }
    let features = buffs.active_features(hp);
    allies
        .iter()
        .map(|uid| ally_derived_attribute(*uid, &features, buffs, hp, attr_id))
        .map(i64::from)
        .sum::<i64>()
        .checked_div(allies.len() as i64)
        .unwrap_or_default() as i32
}

pub(crate) fn ally_derived_attribute(
    uid: i64,
    features: &[crate::engine::manager::buff::ActiveBuffFeature],
    buffs: &BuffManager,
    hp: &HpManager,
    attr_id: AttrId,
) -> i32 {
    features
        .iter()
        .filter(|feature| feature.owner_uid == uid)
        .map(|feature| {
            if is_kind(feature, BuffActKind::AttrByShield) {
                crate::engine::skill::buff_act::attack_attribute_delta(feature, attr_id, buffs, hp)
            } else if is_kind(feature, BuffActKind::AttrByHeatScale) {
                crate::engine::skill::buff_act::attr_by_heat_scale::attribute_delta(
                    feature, attr_id, buffs,
                )
            } else {
                0
            }
        })
        .sum()
}

#[cfg(test)]
mod tests;
