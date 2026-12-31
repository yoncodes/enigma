use crate::engine::fight::versions::FightVersion;
pub(crate) mod action_order;
pub mod assist_cooldown;
pub mod attribute;
pub mod battle_rule;
pub mod battle_trigger;
pub mod buff;
pub mod card;
pub(crate) mod cloth_skill;
pub mod clue;
pub mod conduit;
mod configured_rule_progress;
pub mod contract;
pub mod emanation;
pub mod emitter;
pub mod entity;
pub mod eureka;
pub mod ex_point;
pub mod field;
pub mod fight_progress;
pub mod fight_task;
pub mod gauge;
pub mod hedone_counter;
pub mod hp;
pub(crate) mod hp_batch;
pub mod indicator;
pub mod injury;
pub mod player;
pub mod qte;
pub mod revive;
mod ripple;
pub mod shield;
pub mod summon;
pub mod toughness;
pub mod upgrade;
pub mod wave;

use sonettobuf::{
    EnhanceInfoBox, Fight, FightEntityInfo, FightExPointInfo, FightHeroSpAttributeInfo,
    HeroSpAttribute,
};
use std::collections::HashMap;

use crate::catalog::MonsterResistances;

use self::{
    attribute::AttributeManager,
    buff::{
        BuffChanges, BuffCommand, BuffCommandError, BuffManager, BuffPlan, BuffRemove,
        BuffRemoveSelector, BuffSetState,
    },
    card::CardManager,
    conduit::ConduitManager,
    emanation::EmanationManager,
    emitter::EmitterManager,
    eureka::{EurekaCommand, EurekaManager},
    ex_point::{ExPointKind, ExPointManager},
    hp::HpManager,
    summon::SummonManager,
    upgrade::UpgradeManager,
};

/// Central ownership boundary for all durable battle state.
///
/// Skill handlers emit typed commands; only the relevant manager commits the
/// mutation and returns semantic changes for events and packet projection.
#[derive(Debug, Clone, Default)]
pub struct BattleManagers {
    catalog_data: Option<crate::catalog::BattleCatalog>,
    fight_version: FightVersion,
    terminal_outcome: Option<crate::engine::round::outcome::BattleOutcome>,
    pub(crate) action_order: action_order::ActionOrderManager,
    pub(crate) assist_cooldown: assist_cooldown::AssistCooldown,
    pub attribute: AttributeManager,
    pub(crate) outgoing_loss_rate:
        crate::engine::skill::buff_act::attr_by_lost_hp::OutgoingEvaluation,
    pub battle_rule: battle_rule::BattleRuleManager,
    pub(crate) battle_trigger: battle_trigger::BattleTriggerManager,
    pub(crate) buff: BuffManager,
    pub card: CardManager,
    pub clue: clue::ClueManager,
    pub(crate) cloth_skill: cloth_skill::ClothSkillManager,
    pub conduit: ConduitManager,
    pub contract: contract::ContractManager,
    pub emitter: EmitterManager,
    pub entity: entity::EntityManager,
    pub emanation: EmanationManager,
    pub hp: HpManager,
    pub indicator: indicator::IndicatorManager,
    pub injury: injury::InjuryManager,
    pub player: player::BattlePlayerManager,
    pub qte: qte::QteManager,
    pub ex_point: ExPointManager,
    pub eureka: EurekaManager,
    pub gauge: gauge::GaugeManager,
    pub hedone_counter: hedone_counter::HedoneCounterManager,
    pub nuo_di_ka: crate::engine::mechanic::nuo_di_ka::NuoDiKa,
    pub field: field::FieldManager,
    pub fight_progress: fight_progress::FightProgressManager,
    pub fight_task: fight_task::FightTaskManager,
    pub upgrade: UpgradeManager,
    pub summon: SummonManager,
    pub toughness: toughness::ToughnessManager,
    pub wave: wave::WaveManager,
    configured_rule_progress: configured_rule_progress::ConfiguredRuleProgressManager,
    rule_fires: HashMap<(i64, i32, crate::engine::skill::effect::RuleLimitOwner), i32>,
    round_rule_fires: HashMap<(i64, i32, crate::engine::skill::effect::RuleLimitOwner), i32>,
    buff_act_fires: HashMap<(i64, i64, crate::engine::skill::rule::DefinitionKey), i32>,
    rule_progress: HashMap<(i64, i64, rule_fire::ProgressRule, i32), i32>,
}

pub(crate) enum DynamicAttributes {
    All,
    ExcludeSettledLoss,
}

pub(crate) fn persistent_attribute_delta(
    buffs: &BuffManager,
    hp: &HpManager,
    uid: i64,
    attr_id: crate::engine::entity::attr::AttrId,
    dynamic: DynamicAttributes,
) -> i32 {
    use crate::engine::skill::buff_act::{self, attr_by_lost_hp::OutgoingEvaluation};

    let active_features = buffs.active_features(hp);
    buffs.attribute_delta(uid, attr_id)
        + active_features
            .iter()
            .filter(|feature| feature.owner_uid == uid)
            .map(|feature| {
                buff_act::add_attr_by_other_buff_layer::layer_attribute_delta(
                    feature, attr_id, buffs,
                )
            })
            .sum::<i32>()
        + active_features
            .iter()
            .filter(|feature| feature.owner_uid == uid)
            .map(|feature| {
                buff_act::fix_attr_by_sub_buff_layer::attribute_delta(feature, attr_id, buffs)
            })
            .sum::<i32>()
        + active_features
            .iter()
            .filter(|feature| feature.owner_uid == uid)
            .map(|feature| {
                if matches!(dynamic, DynamicAttributes::ExcludeSettledLoss)
                    && OutgoingEvaluation::applies(feature)
                {
                    0
                } else {
                    buff_act::dynamic_attribute_delta(feature, attr_id, buffs, hp, true)
                }
            })
            .sum::<i32>()
        + buff_act::raspberry::attribute_delta(buffs, uid, attr_id)
        + buff_act::moxie_might_field::team_might(buffs, hp, &active_features, uid, attr_id)
        + buff_act::attr_as_halo::team_delta(buffs, hp, &active_features, uid, attr_id)
}

pub(crate) fn flat_feature_attribute_delta(
    buffs: &BuffManager,
    attributes: &attribute::AttributeManager,
    features: &[buff::ActiveBuffFeature],
    uid: i64,
    attr_id: crate::engine::entity::attr::AttrId,
) -> i32 {
    let snapshots = features
        .iter()
        .filter(|feature| feature.owner_uid == uid)
        .map(|feature| {
            crate::engine::skill::buff_act::injury_bank::snapshotted_attribute_delta(
                feature, attr_id, buffs,
            )
        })
        .sum::<i32>();
    snapshots.saturating_add(crate::engine::skill::buff_act::fix_attr_add_from::credit(
        attributes, features, uid, attr_id,
    ))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PendingHitLeech {
    pub(crate) heal: hp::HpHeal,
    pub(crate) rate: i32,
    pub(crate) damage: i32,
}

pub(crate) struct HpExecution {
    pub(crate) redirected: Option<Box<HpExecution>>,
    pub changes: hp::HpChanges,
    pub(super) resolved_heal: Option<hp::healing::ResolvedHeal>,
    pub(crate) injury_bank: Vec<hp_ops::injury_bank::Settlement>,
    pub before_hp_markers: Vec<buff::BuffActInfoMarkerResult>,
    pub after_hp_markers: Vec<buff::BuffActInfoMarkerResult>,
    pub parent_after_hp_markers: Vec<buff::BuffActInfoMarkerResult>,
    pub indicator: Option<crate::engine::skill::rule::output::EffectMarker>,
    pub(crate) shield_counter_credits: Vec<crate::engine::skill::buff_act::shield_counter::Credit>,
    pub(crate) pending_leech: Option<PendingHitLeech>,
}

struct HpCommit {
    changes: hp::HpChanges,
    resolved_heal: Option<hp::healing::ResolvedHeal>,
    injury_bank: Vec<hp_ops::injury_bank::Settlement>,
    shield_counter_credits: Vec<crate::engine::skill::buff_act::shield_counter::Credit>,
    before_hp_markers: Vec<buff::BuffActInfoMarkerResult>,
    after_hp_markers: Vec<buff::BuffActInfoMarkerResult>,
    parent_after_hp_markers: Vec<buff::BuffActInfoMarkerResult>,
    pending_leech: Option<PendingHitLeech>,
}

fn hp_loss(changes: &hp::HpChanges) -> Option<(i64, i32)> {
    if changes.kill.is_some() {
        return None;
    }
    let change = changes.hp.filter(hp::HpChange::is_loss)?;
    Some((change.target_uid, change.delta.saturating_abs()))
}

impl BattleManagers {
    pub(crate) fn try_catalog(&self) -> Option<crate::catalog::BattleCatalog> {
        self.catalog_data
    }

    pub(crate) fn catalog(&self) -> crate::catalog::BattleCatalog {
        if let Some(catalog) = self.try_catalog() {
            return catalog;
        }
        #[cfg(test)]
        return crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        #[cfg(not(test))]
        panic!("battle managers were not constructed with a catalog")
    }

    pub(crate) fn fight_version(&self) -> FightVersion {
        self.fight_version
    }

    pub(crate) fn terminal_outcome(&self) -> Option<crate::engine::round::outcome::BattleOutcome> {
        self.terminal_outcome
    }

    pub(crate) fn commit_terminal(
        &mut self,
        outcome: crate::engine::round::outcome::BattleOutcome,
    ) -> bool {
        if self.terminal_outcome.is_some() {
            return false;
        }
        self.terminal_outcome = Some(outcome);
        true
    }
    pub(crate) fn origin_attribute(
        &self,
        uid: i64,
        attr_id: crate::engine::entity::attr::AttrId,
    ) -> i32 {
        use crate::engine::entity::attr::AttrId;

        let hp = self.hp.get(uid);
        match attr_id {
            AttrId::LostHp => (hp.max - hp.current).max(0),
            AttrId::CurrentHp => hp.current,
            AttrId::Hp => hp.max,
            AttrId::Attack | AttrId::RealityDef | AttrId::MentalDef | AttrId::CriticalTechnique => {
                let base = i64::from(self.attribute.base(uid, attr_id));
                let flat = i64::from(self.buff.fixed_attribute_delta(uid, attr_id))
                    + i64::from(flat_feature_attribute_delta(
                        &self.buff,
                        &self.attribute,
                        &self.buff.active_features(&self.hp),
                        uid,
                        attr_id,
                    ));
                let delta = i64::from(
                    self.attribute.get(uid, attr_id)
                        + self.persistent_attribute_delta(uid, attr_id),
                );
                (base + flat + base * delta / 1000).clamp(0, i64::from(i32::MAX)) as i32
            }
            AttrId::CriticalRate | AttrId::CriticalDmg => self
                .attribute
                .get(uid, attr_id)
                .saturating_add(self.persistent_attribute_delta(uid, attr_id))
                .saturating_add(self.buff.fixed_attribute_delta(uid, attr_id)),
            _ => self.attribute.get(uid, attr_id) + self.persistent_attribute_delta(uid, attr_id),
        }
    }

    pub(crate) fn persistent_attribute_delta(
        &self,
        uid: i64,
        attr_id: crate::engine::entity::attr::AttrId,
    ) -> i32 {
        persistent_attribute_delta(&self.buff, &self.hp, uid, attr_id, DynamicAttributes::All)
    }

    // A grant the target partly resists rolls its resistance like a crit.

    fn attack(&self, uid: i64) -> i32 {
        let attack = crate::engine::entity::attr::AttrId::Attack;
        let base = self.attribute.base(uid, attack);
        let active_features = self.buff.active_features(&self.hp);
        let dynamic = active_features
            .iter()
            .filter(|feature| feature.owner_uid == uid)
            .map(|feature| {
                crate::engine::skill::buff_act::attack_attribute_delta(
                    feature, attack, &self.buff, &self.hp,
                )
            })
            .sum::<i32>();
        let flat = self.buff.fixed_attribute_delta(uid, attack)
            + flat_feature_attribute_delta(
                &self.buff,
                &self.attribute,
                &active_features,
                uid,
                attack,
            );
        let rate = 1000
            + self.attribute.get(uid, attack)
            + self.buff.attribute_delta(uid, attack)
            + dynamic;
        base * rate.max(0) / 1000 + flat
    }

    pub(crate) fn execute_indicator(
        &mut self,
        command: indicator::IndicatorCommand,
    ) -> Option<crate::engine::skill::rule::output::EffectMarker> {
        let indicator_id = command.indicator_id;
        let marker = self.indicator.add(command)?;
        self.fight_task
            .record_indicator(indicator_id, self.indicator.value(indicator_id));
        Some(marker)
    }

    pub(crate) fn execute_indicator_clear(
        &mut self,
        command: indicator::IndicatorClearCommand,
    ) -> Option<crate::engine::skill::rule::output::EffectMarker> {
        let indicator_id = command.indicator_id;
        let marker = self.indicator.clear(command)?;
        self.fight_task.record_indicator(indicator_id, 0);
        Some(marker)
    }

    fn record_damage_indicator(
        &mut self,
        target_uid: i64,
        amount: i32,
    ) -> Option<crate::engine::skill::rule::output::EffectMarker> {
        let marker = self.indicator.record_damage(target_uid, amount)?;
        let indicator_id = marker.target_uid as i32;
        self.fight_task
            .record_indicator(indicator_id, self.indicator.value(indicator_id));
        Some(marker)
    }

    pub(crate) fn execute_gauge(
        &mut self,
        command: gauge::GaugeCommand,
    ) -> Result<gauge::GaugeChange, gauge::GaugeCommandError> {
        self.gauge.execute_command(command)
    }

    pub(crate) fn start_raw_gauge_batch(
        &mut self,
        id: gauge::GaugeBatchId,
        commands: Vec<gauge::GaugeCommand>,
    ) -> Result<gauge::GaugeChange, gauge::GaugeCommandError> {
        self.gauge.start_raw_batch(id, commands)
    }

    pub(crate) fn continue_raw_gauge_batch(
        &mut self,
        id: gauge::GaugeBatchId,
    ) -> Result<gauge::GaugeChange, gauge::GaugeCommandError> {
        self.gauge.continue_raw_batch(id)
    }

    pub(crate) fn commit_raw_gauge_batch(
        &mut self,
        id: gauge::GaugeBatchId,
    ) -> Result<gauge::GaugeBatchChanges, gauge::GaugeCommandError> {
        self.gauge.commit_raw_batch(id)
    }

    pub(crate) fn execute_emitter(
        &mut self,
        command: emitter::EmitterCommand,
    ) -> emitter::EmitterChange {
        let change = self.emitter.execute_command(command);
        if !change.enabled_before && change.enabled_after {
            self.hp.register(&emitter::activation_entity());
        }
        change
    }

    pub(crate) fn execute_card(
        &mut self,
        command: card::CardCommand,
    ) -> Result<card::CardChanges, card::CardCommandError> {
        let skill_group_replacement = match &command {
            card::CardCommand::ReplaceOwnerSkills(replace) => self
                .entity
                .snapshot(replace.owner_uid)
                .filter(|entity| {
                    (!replace.replacement_group1.is_empty()
                        || !replace.replacement_group2.is_empty())
                        && (replace.replacement_group1.is_empty()
                            || entity.skill_group1 == replace.base_group1)
                        && (replace.replacement_group2.is_empty()
                            || entity.skill_group2 == replace.base_group2)
                })
                .map(|mut entity| {
                    if !replace.replacement_group1.is_empty() {
                        entity.skill_group1 = replace.replacement_group1.clone();
                    }
                    if !replace.replacement_group2.is_empty() {
                        entity.skill_group2 = replace.replacement_group2.clone();
                    }
                    entity
                }),
            _ => None,
        };
        let mut changes = self.card.execute_command(command)?;
        if !changes.expired_indices.is_empty() {
            self.store_expired_precasts(&mut changes);
        }
        if let Some(entity) = skill_group_replacement {
            let owner_uid = entity.uid.unwrap_or_default();
            self.entity.update(entity);
            changes.entity = self.entity_snapshot(owner_uid);
        }
        if changes.kind == card::CardChangeKind::HandRankChanged
            && let Some(owner_uid) = changes.rank_results.iter().find_map(|result| match result {
                card::CardRankResult::Changed(change) => Some(change.owner_uid),
                card::CardRankResult::Failed(_) => None,
            })
        {
            changes.entity = self.entity_snapshot(owner_uid);
        }
        Ok(changes)
    }

    pub(crate) fn execute_field(
        &mut self,
        command: field::FieldCommand,
    ) -> Result<field::FieldChange, field::FieldCommandError> {
        self.field.execute_command(command)
    }

    pub(crate) fn execute_summon(
        &mut self,
        command: summon::SummonCommand,
    ) -> Result<summon::SummonChanges, summon::SummonCommandError> {
        self.summon
            .execute_command_with_catalog(Some(self.catalog()), command)
    }

    pub(crate) fn execute_upgrade(
        &mut self,
        command: upgrade::UpgradeCommand,
    ) -> Result<upgrade::UpgradeChange, upgrade::UpgradeCommandError> {
        self.upgrade.execute_command(self.catalog(), command)
    }

    /// Seeds every manager from the initial fight snapshot exactly once.
    pub(crate) fn seeded_with_catalog(
        catalog: crate::catalog::BattleCatalog,
        fight: &Fight,
        fight_version: FightVersion,
    ) -> anyhow::Result<Self> {
        let mut managers = Self {
            catalog_data: Some(catalog),
            fight_version,
            player: player::BattlePlayerManager::seed(catalog, fight),
            ..Self::default()
        };
        managers.assist_cooldown = assist_cooldown::AssistCooldown::seed(fight);
        managers.attribute.seed_with_catalog(catalog, fight);
        managers.emitter.seed(fight);
        managers.battle_rule = battle_rule::BattleRuleManager::seed(catalog, fight);
        managers.battle_trigger = battle_trigger::BattleTriggerManager::seed(catalog, fight)?;
        managers.hp.seed(fight);
        managers.toughness.seed_configured(catalog, fight);
        managers.ex_point.seed_configured(catalog, fight);
        managers.eureka.seed(fight);
        managers.buff.set_catalog(catalog);
        managers.buff.seed_snapshot(fight, fight_version);
        for uid in entities(fight)
            .chain(
                fight
                    .attacker
                    .iter()
                    .chain(fight.defender.iter())
                    .filter_map(|team| team.assist_boss.as_ref()),
            )
            .filter_map(|entity| entity.uid)
        {
            let capacity = crate::engine::skill::buff_act::raspberry::cloak_hp(&managers, uid);
            managers.hp.seed_capacity(uid, capacity);
        }
        crate::engine::skill::buff_act::each_change_attr::seed(&mut managers);
        managers.card.set_catalog(catalog);
        managers.card.seed(fight);
        managers.cloth_skill = cloth_skill::ClothSkillManager::seed(fight);
        managers.conduit = ConduitManager::configured(catalog, fight);
        managers.entity = entity::EntityManager::configured(catalog, fight);
        managers.entity.seed_defender_entries(fight, &managers.hp);
        managers.fight_progress.seed(fight);
        managers.fight_task = fight_task::FightTaskManager::seed(catalog, fight)?;
        managers.wave = wave::WaveManager::seed_with_catalog(catalog, fight);
        managers.qte.seed_with_catalog(catalog, fight);
        managers.clue.seed(fight);
        Ok(managers)
    }

    #[cfg(test)]
    pub fn seeded(fight: &Fight) -> Self {
        Self::seeded_with_catalog(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            fight,
            FightVersion::declared(fight.version).unwrap_or_default(),
        )
        .expect("test fight must have a valid task snapshot")
    }
}

pub fn entities(fight: &Fight) -> impl Iterator<Item = &FightEntityInfo> {
    fight
        .attacker
        .iter()
        .chain(fight.defender.iter())
        .flat_map(|team| {
            team.entitys
                .iter()
                .chain(&team.sub_entitys)
                .chain(&team.sp_entitys)
        })
}

pub fn entities_mut(fight: &mut Fight) -> impl Iterator<Item = &mut FightEntityInfo> {
    fight
        .attacker
        .iter_mut()
        .chain(fight.defender.iter_mut())
        .flat_map(|team| {
            team.entitys
                .iter_mut()
                .chain(&mut team.sub_entitys)
                .chain(&mut team.sp_entitys)
        })
}

#[cfg(test)]
mod tests;

mod buff_ops;
mod entity_ops;
mod ex_point_ops;
pub(crate) mod hp_ops;
mod projection;
pub(crate) mod rule_fire;

#[cfg(test)]
use projection::base_hero_sp_attribute;
