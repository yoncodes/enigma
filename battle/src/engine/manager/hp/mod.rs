use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_DOT_MERGE_GROUP: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_dot_merge_group() -> u64 {
    NEXT_DOT_MERGE_GROUP.fetch_add(1, Ordering::Relaxed)
}

use sonettobuf::{Fight, FightEntityInfo};

use crate::engine::{
    event::payload::{BattleEvent, EntityDiedEvent, HitEvent},
    skill::rule::CommandOrigin,
};

use super::entities;

pub(crate) mod healing;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HpState {
    pub current: i32,
    pub max: i32,
    pub base_max: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HurtDamageFromType {
    None,
    Skill,
    SkillEffect,
    Buff,
    Additional,
    AbsorbHurt,
    ShareHurt,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HurtInfoData {
    pub from_uid: i64,
    pub is_crit: bool,
    pub career_restraint: bool,
    pub reduce_hp: i32,
    pub effect_id: i32,
    pub skill_id: i32,
    pub damage_from: HurtDamageFromType,
    pub buff_act_id: i32,
    pub buff_uid: i64,
    pub hurt_effect_type: i32,
    pub display_amount: Option<i32>,
}

impl HurtInfoData {
    pub(crate) fn credit_skill_effect(&mut self, skill_id: i32, effect_id: i32) {
        self.skill_id = skill_id;
        self.effect_id = effect_id;
        self.damage_from = HurtDamageFromType::SkillEffect;
        self.buff_act_id = 0;
        self.buff_uid = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DeadlyPoisonSettlement {
    pub compound_index: i32,
    pub induced: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpChange {
    pub target_uid: i64,
    pub before: i32,
    pub delta: i32,
    pub after: i32,
    pub max: i32,
    pub config_effect: i32,
    pub hurt: Option<HurtInfoData>,
    pub assassinate: bool,
    pub effect_type: i32,
    pub display_amount: Option<i32>,
    pub hurt_merge_flag: i32,
    pub deadly_poison: Option<DeadlyPoisonSettlement>,
}

impl HpChange {
    // A CURRENTHPCHANGE correction removes temporary HP; it is not damage taken.
    pub(crate) fn is_loss(&self) -> bool {
        self.delta < 0
            && self.effect_type != sonettobuf::effect_type_enum::EffectType::Currenthpchange as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldChange {
    pub target_uid: i64,
    pub buff_uid: i64,
    pub before: i32,
    pub absorbed: i32,
    pub after: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldGain {
    pub target_uid: i64,
    pub before: i32,
    pub added: i32,
    pub after: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DamageEffectKind {
    Normal,
    Critical,
    Genesis,
    Avoided,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkedHit {
    pub(crate) target_uid: i64,
    pub(crate) commands: Vec<HpCommand>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpDamage {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub amount: i32,
    pub config_effect: i32,
    pub effect_kind: DamageEffectKind,
    pub typed_attack: Option<crate::engine::damage::DamageKind>,
    pub assassinate: bool,
    pub ignore_riposte: bool,
    pub hurt: HurtInfoData,
    pub leech: Option<HpLeech>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpLeech {
    pub rate: i32,
    pub efficacy: i32,
    pub hit_amount: i32,
}

impl HpLeech {
    pub fn amount(self, damage: i32) -> i32 {
        crate::engine::damage::scale_permille(
            crate::engine::damage::scale_permille(damage, self.rate),
            self.efficacy,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpLoss {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub amount: i32,
    pub config_effect: i32,
    pub hurt: Option<HurtInfoData>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpKill {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub config_effect: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HpHeal {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub amount: i32,
    pub config_effect: i32,
    pub kind: HpHealKind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HpHealKind {
    #[default]
    Normal,
    Critical,
    Bloodlust,
    DamageHeal,
    Revive,
    InjuryBank,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentHpSet {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub value: i32,
    pub config_effect: i32,
    pub effect_type: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShieldGrant {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub amount: i32,
    pub max: i32,
    pub new_carrier_uid: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default)]
struct PersonalShield {
    value: i32,
    original_cap: Option<(i64, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamSharedShieldGain {
    pub buff_uid: i64,
    pub owner_uid: i64,
    pub buff_act_id: i32,
    pub before: i32,
    pub added: i32,
    pub after: i32,
    pub max: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamSharedShieldAbsorption {
    pub buff_uid: i64,
    pub owner_uid: i64,
    pub buff_act_id: i32,
    pub before: i32,
    pub consumed: i32,
    pub absorbed: i32,
    pub after: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FakeHpConsumption {
    pub buff_uid: i64,
    pub consumed: i32,
}

#[derive(Clone, Copy, Default)]
pub(super) struct DamageSettlement {
    pub team_shared: Option<TeamSharedShieldPlan>,
    pub loss_limit: Option<i32>,
    pub split: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TeamSharedShieldPlan {
    pub buff_uid: i64,
    pub owner_uid: i64,
    pub buff_act_id: i32,
    pub current: i32,
    pub block_rate: i32,
}

impl TeamSharedShieldPlan {
    pub(crate) fn absorption(self, damage: i32) -> Option<TeamSharedShieldAbsorption> {
        if self.current <= 0 || damage <= 0 || self.block_rate <= 0 {
            return None;
        }
        let required = (i64::from(damage) * 1000 + i64::from(self.block_rate) - 1)
            / i64::from(self.block_rate);
        let consumed = self
            .current
            .min(required.clamp(0, i64::from(i32::MAX)) as i32);
        let absorbed = damage.min(
            (i64::from(consumed) * i64::from(self.block_rate) / 1000).clamp(0, i64::from(i32::MAX))
                as i32,
        );
        (absorbed > 0).then_some(TeamSharedShieldAbsorption {
            buff_uid: self.buff_uid,
            owner_uid: self.owner_uid,
            buff_act_id: self.buff_act_id,
            before: self.current,
            consumed,
            absorbed,
            after: self.current - consumed,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxHpAdjust {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub delta: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HpCommand {
    Damage(HpDamage),
    MergedDotDamage {
        damage: HpDamage,
        merge_group: u64,
    },
    SettleAccumulatedDamage(HpDamage),
    PreCappedMultiHitDamage(HpDamage),
    Lose(HpLoss),
    MergedDotLoss {
        loss: HpLoss,
        merge_group: u64,
    },
    DeadlyPoisonLoss {
        loss: HpLoss,
        settlement: DeadlyPoisonSettlement,
    },
    OriginDamage(HpLoss),
    PayCost(HpLoss),
    Kill(HpKill),
    AttributedKill {
        kill: HpKill,
        hurt: HurtInfoData,
    },
    Heal(HpHeal),
    SetCurrent(CurrentHpSet),
    GrantShield(ShieldGrant),
    AdjustMax(MaxHpAdjust),
    // One instance can add Max HP to both the applier and its holder.
    AdjustSharedMax {
        buff_uid: i64,
        adjustment: MaxHpAdjust,
    },
    RestoreMax(MaxHpAdjust),
    // The HP transaction also captures the lender's displayed Max HP for this grant.
    GrantBorrowedMax {
        adjustment: MaxHpAdjust,
        restore_current: bool,
    },
    RemoveReplacedMax(MaxHpAdjust),
    AdjustCapacity(MaxHpAdjust),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeathTransition {
    pub source_uid: i64,
    pub target_uid: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingDeath {
    transition: DeathTransition,
    revision: u64,
}

impl PendingDeath {
    pub(crate) fn transition(self) -> DeathTransition {
        self.transition
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaxHpChange {
    pub target_uid: i64,
    pub before_current: i32,
    pub before_max: i32,
    pub delta: i32,
    pub after_current: i32,
    pub after_max: i32,
    pub replaced_removal: bool,
    pub(crate) source_max_hp: Option<i32>,
}

/// A hit split by ShareHurt before it landed: the consumed stack and each ally's share.
#[derive(Debug, Clone, PartialEq)]
pub struct SharedHurt {
    pub consumed: crate::engine::manager::buff::BuffChanges,
    pub shares: Vec<HpChanges>,
    pub damage_from: HurtDamageFromType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DamageImmunity {
    RippleBalance,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum HpSegmentAdvance {
    Settled,
    Snapshot(Box<FightEntityInfo>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct HpChanges {
    pub origin: CommandOrigin,
    pub source_uid: i64,
    pub target_uid: i64,
    pub damage: Option<DamageRecord>,
    pub(crate) damage_immunity: Option<DamageImmunity>,
    pub publishes_hit: bool,
    pub fake_hp_consumed: Option<FakeHpConsumption>,
    pub(crate) team_shared_shield_present: bool,
    pub team_shared_shield_absorbed: Option<TeamSharedShieldAbsorption>,
    pub team_shared_shield_removed: Option<crate::engine::manager::buff::BuffChanges>,
    pub shared_hurt: Option<Box<SharedHurt>>,
    pub shield_absorbed: Option<ShieldChange>,
    pub(crate) shield_broken: Option<Box<super::shield::ShieldBreak>>,
    pub(crate) post_damage_expiry: Option<Box<super::buff::BuffChanges>>,
    pub shield_granted: Option<ShieldGain>,
    pub max_hp: Option<MaxHpChange>,
    pub hp: Option<HpChange>,
    pub(crate) requested_loss: Option<i32>,
    pub toughness: Option<super::toughness::ToughnessChange>,
    pub kill: Option<i32>,
    pub death: Option<PendingDeath>,
    pub(crate) next_segment: Option<HpSegmentAdvance>,
    pub leech: Option<Box<HpChanges>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DamageRecord {
    pub amount: i32,
    pub config_effect: i32,
    pub effect_kind: DamageEffectKind,
    pub typed_attack: Option<crate::engine::damage::DamageKind>,
    pub assassinate: bool,
    pub ignore_riposte: bool,
    pub hurt: HurtInfoData,
    pub hurt_merge_flag: i32,
}

impl HpChanges {
    pub(crate) fn critical_damage(&self) -> bool {
        self.damage
            .is_some_and(|record| record.effect_kind == DamageEffectKind::Critical)
            || self
                .hp
                .and_then(|change| change.hurt)
                .is_some_and(|hurt| hurt.is_crit)
    }

    pub(crate) fn critical_primary_damage(&self) -> bool {
        self.damage
            .is_some_and(|record| record.effect_kind == DamageEffectKind::Critical)
            || self.hp.and_then(|change| change.hurt).is_some_and(|hurt| {
                hurt.is_crit
                    && hurt.hurt_effect_type
                        != sonettobuf::effect_type_enum::EffectType::Origincrit as i32
            })
    }

    pub(crate) fn critical_origin_damage(&self) -> bool {
        self.hp.and_then(|change| change.hurt).is_some_and(|hurt| {
            hurt.is_crit
                && hurt.hurt_effect_type
                    == sonettobuf::effect_type_enum::EffectType::Origincrit as i32
        })
    }

    /// Every HP change this commit made: ShareHurt shares first, then this change.
    pub fn with_shares(&self) -> impl Iterator<Item = &HpChanges> {
        self.shared_hurt
            .iter()
            .flat_map(|shared| shared.shares.iter())
            .chain(std::iter::once(self))
    }

    pub fn take_deaths_with_shares(&mut self) -> Vec<PendingDeath> {
        let mut deaths = self
            .shared_hurt
            .iter_mut()
            .flat_map(|shared| shared.shares.iter_mut())
            .filter_map(|share| share.death.take())
            .collect::<Vec<_>>();
        deaths.extend(self.death.take());
        deaths
    }

    pub fn caused_death(&self) -> bool {
        self.next_segment.is_none()
            && self
                .hp
                .is_some_and(|change| change.before > 0 && change.after == 0)
    }

    pub fn applied_damage(&self) -> i32 {
        if self.kill.is_some() {
            return 0;
        }
        self.shield_absorbed
            .map(|change| change.absorbed)
            .unwrap_or_default()
            + self
                .team_shared_shield_absorbed
                .map(|change| change.absorbed)
                .unwrap_or_default()
            + self
                .hp
                .filter(HpChange::is_loss)
                .map(|change| change.delta.saturating_abs())
                .unwrap_or_default()
    }

    pub fn events(&self) -> Vec<BattleEvent> {
        let mut events = Vec::with_capacity(3);
        let share_count = self
            .shared_hurt
            .iter()
            .flat_map(|shared| &shared.shares)
            .filter(|share| share.hp.is_some_and(|change| change.delta < 0))
            .count() as i32;
        if let Some(shared) = &self.shared_hurt {
            events.extend(shared.consumed.events());
            for share in &shared.shares {
                events.extend(share.events());
                events.extend(share.leech.iter().flat_map(|leech| leech.events()));
            }
            let amount = shared
                .shares
                .iter()
                .filter_map(|share| share.hp.filter(|change| change.delta < 0))
                .map(|change| change.delta.saturating_abs())
                .sum();
            if amount > 0 {
                events.push(BattleEvent::DamageShared {
                    origin: shared
                        .shares
                        .first()
                        .map_or(self.origin, |share| share.origin),
                    source_uid: self.source_uid,
                    target_uid: self.target_uid,
                    recipients: shared
                        .shares
                        .iter()
                        .filter(|share| share.hp.is_some_and(|change| change.delta < 0))
                        .map(|share| {
                            crate::engine::event::payload::ShareRecipient::new(share.target_uid)
                        })
                        .collect(),
                    action_receipts: Vec::new(),
                    amount,
                    share_count,
                    damage_from: shared.damage_from,
                });
            }
        }
        if self.kill.is_none()
            && let Some(change) = self.hp.filter(HpChange::is_loss)
        {
            events.push(BattleEvent::HpLost {
                origin: self.origin,
                source_uid: self.source_uid,
                skill_id: change.hurt.map(|hurt| hurt.skill_id).unwrap_or_default(),
                target_uid: self.target_uid,
                amount: change.delta.saturating_abs(),
                requested_loss: self.requested_loss,
                damage_from: change
                    .hurt
                    .map_or(HurtDamageFromType::None, |hurt| hurt.damage_from),
                buff_uid: change
                    .hurt
                    .map(|hurt| hurt.buff_uid)
                    .filter(|buff_uid| *buff_uid != 0),
            });
        }
        if let Some(change) = self.hp.filter(|change| change.delta > 0) {
            events.push(BattleEvent::HpHealed {
                origin: self.origin,
                source_uid: self.source_uid,
                target_uid: self.target_uid,
                amount: change.delta,
            });
        }
        if let Some(damage) = self.damage.filter(|damage| {
            self.publishes_hit
                && damage.effect_kind != DamageEffectKind::Avoided
                && damage.hurt.damage_from != HurtDamageFromType::Buff
        }) {
            events.push(BattleEvent::Hit(HitEvent {
                origin: self.origin,
                source_uid: self.source_uid,
                target_uid: self.target_uid,
                skill_id: damage.hurt.skill_id,
                amount: self
                    .hp
                    .filter(|change| change.delta < 0)
                    .map(|change| change.delta.saturating_abs())
                    .unwrap_or_default(),
                resolved_damage: damage.amount,
                shield_absorbed: self
                    .shield_absorbed
                    .map(|change| change.absorbed)
                    .unwrap_or_default()
                    .saturating_add(
                        self.team_shared_shield_absorbed
                            .map(|change| change.absorbed)
                            .unwrap_or_default(),
                    ),
                is_crit: damage.effect_kind == DamageEffectKind::Critical,
                career_restraint: damage.hurt.career_restraint,
                damage_from: damage.hurt.damage_from,
                typed_attack: damage.typed_attack,
                share_count,
                received_share_count: 0,
                action_receipts: Vec::new(),
                defeat: self.death,
                assassinate: damage.assassinate,
                ignore_riposte: damage.ignore_riposte,
            }));
        }
        if self.toughness.is_some_and(|change| change.broke) {
            events.push(BattleEvent::ToughnessBroken {
                source_uid: self.source_uid,
                target_uid: self.target_uid,
                skill_id: self
                    .damage
                    .map(|damage| damage.hurt.skill_id)
                    .unwrap_or_default(),
                target_defeated: self.caused_death(),
            });
        }
        if let Some(removed) = &self.team_shared_shield_removed {
            events.extend(removed.events());
        }
        if let Some(removed) = &self.shield_broken {
            events.extend(removed.carrier.events());
        }
        if let Some(expired) = &self.post_damage_expiry {
            events.extend(expired.events());
        }
        if let Some(death) = self.death {
            let death = death.transition();
            events.push(BattleEvent::EntityDied(EntityDiedEvent {
                source_uid: death.source_uid,
                target_uid: death.target_uid,
            }));
        }
        events
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HpCommandError {
    InvalidCommand,
    InvalidFoundationCounterState,
    InvalidFoundationState,
    InvalidRippleBalance,
    UnsupportedRippleInteraction(i64),
    UnsupportedFoundationInteraction,
    UnsupportedSegmentLoss {
        target_uid: i64,
        origin: CommandOrigin,
    },
    MissingTarget(i64),
    InvalidTeamSharedState,
    InvalidPersonalShieldState,
    InvalidShareHurtState,
    InvalidHpLossState,
    InjuryBankDidNotConverge,
    MissingInjuryBankOutcome,
}

#[derive(Debug, Clone, Default)]
pub struct HpManager {
    states: HashMap<i64, HpState>,
    stat_max: HashMap<i64, i32>,
    shared_max: HashMap<(i64, i64), i32>,
    revisions: HashMap<i64, u64>,
    action_start: HashMap<(i64, i32), HpState>,
    shields: HashMap<i64, PersonalShield>,
    segments: HashMap<i64, (i32, i32)>,
    damage_taken: HashMap<i64, i32>,
    round_damage_taken: HashMap<i64, i64>,
    skill_damage_taken: HashMap<(i64, i64), i32>,
    total_damage_dealt: HashMap<i64, i64>,
    total_damage_taken: HashMap<i64, i64>,
    total_healing_done: HashMap<i64, i64>,
    next_hurt_merge_flag: i32,
    hurt_merge_groups: HashMap<u64, i32>,
    terminated_merge_groups: HashSet<(u64, i64)>,
    round_deaths: Vec<i64>,
    previous_round_deaths: Vec<i64>,
    order: Vec<i64>,
}

impl HpManager {
    pub(super) fn hurt_merge_flag_for_group(&mut self, group: u64) -> i32 {
        if let Some(&flag) = self.hurt_merge_groups.get(&group) {
            return flag;
        }
        self.next_hurt_merge_flag = self.next_hurt_merge_flag.saturating_add(1);
        let flag = self.next_hurt_merge_flag;
        self.hurt_merge_groups.insert(group, flag);
        flag
    }

    pub(crate) fn reserve_hurt_merge_flags(&mut self, count: i32) {
        if count > 0 {
            self.next_hurt_merge_flag = self.next_hurt_merge_flag.saturating_add(count);
        }
    }

    pub(crate) fn is_merged_dot_group_terminated(&self, group: u64, target_uid: i64) -> bool {
        self.terminated_merge_groups.contains(&(group, target_uid))
    }
}

mod command;
mod state;

#[cfg(test)]
mod tests;
