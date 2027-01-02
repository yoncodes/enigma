#[cfg(test)]
pub use rules::UidAllocationPolicy;

use std::collections::{HashMap, HashSet, VecDeque};

use sonettobuf::{BuffActInfo, BuffInfo, Fight, FightEntityInfo, FightTeam};

use crate::engine::buff::halo;
use crate::engine::entity::attr::AttrId;
use crate::engine::fight::versions::FightVersion;
use crate::engine::manager::hp::HpManager;

mod ally_action_grant;
mod apply;
pub(crate) mod array;
mod command;
mod definition;
mod family_priority;
mod feature;
mod grant_plan;
mod layer_halo_allies;
mod layer_settlement;
mod lifecycle;
pub(crate) mod moxie_field;
mod query;
mod result;
mod resync;
mod rules;
mod state;
mod status;
mod type_rule;
mod uid;
mod uid_policy;
mod update;

pub use crate::engine::skill::rule::CommandOrigin;
pub use command::{
    BuffAccrueAttackAttribute, BuffAccumulateActValue, BuffAccumulateCappedActState, BuffAmount,
    BuffBankExPointOverflow, BuffChangeDuration, BuffChanges, BuffChildUidReservation, BuffCommand,
    BuffCommandError, BuffConsume, BuffConvert, BuffCopyGrant, BuffDispel, BuffDurationAdvance,
    BuffDurationSelector, BuffEntryHaloFanout, BuffGrant, BuffGrantChild, BuffGrantRelation,
    BuffGrantUidReservation, BuffLifecycleTransition, BuffPublishPart, BuffRefreshDuration,
    BuffRefreshDurationBySelector, BuffRemove, BuffRemoveSelector, BuffReplace,
    BuffReplacementParts, BuffSelector, BuffSetAmount, BuffSetState, BuffSpecialCount,
    DecryptionKeyReceipt, DepletedBuff, DispelOrder, RelatedBuffGrant, SharedAttributeGrant,
    SourceRelativeBuffGrant, SpecialCountPublication,
};
pub(crate) use command::{BuffPlan, BurnApplication};
use definition::BuffDefinition;
pub use feature::BuffPassiveSkillLink;
pub use feature::{ActiveBuffFeature, BuffHpMaxAddRate, BuffPowerMaxAdd};
use feature::{
    active_feature, hp_max_add_rate, passive_skill_links, passive_skill_links_excluding,
    power_max_add,
};
pub(crate) use lifecycle::{BuffDurationTarget, BuffTakeAction, rouge2_event_type, rouge2_mode};
pub use result::{
    BuffActInfoMarkerResult, BuffActTriggerResult, BuffApplyResult, BuffDeleteReason,
    BuffFanoutResult, BuffFanoutUpdateResult, BuffMarkerResult, BuffRejectResult, BuffRejection,
    BuffRemoveResult, BuffReplaceResult, BuffShieldRemoveResult, BuffSyncResult, BuffTrimEntry,
    BuffUpdateResult, BuffWireEffectResult, LayerHaloAllyResult,
};
pub use rules::{BuffPolicy, BuffPolicyError, BuffStorage, DuplicateGrant, ExistingBuffMatch};
pub use status::BuffStatus;
use uid::{ATTACKER_BUFF_UID_START, BuffUidAllocator, DEFENDER_BUFF_UID_START};

pub fn configured_buff_layer_limit(buff_id: i32) -> Option<i32> {
    let definition = BuffDefinition::get(buff_id)?;
    let limit = definition.stack_max_layer();
    (limit > 0 && !definition.shares_timed_stack_cap() && !definition.trims_timed_stack_cap())
        .then_some(limit)
}

#[cfg(test)]
pub(crate) fn wire_markers(
    buff_id: i32,
    phase: crate::engine::skill::buff_act::wire::WirePhase,
) -> Vec<i32> {
    BuffDefinition::get(buff_id)
        .map(|definition| definition.wire_markers(phase))
        .unwrap_or_default()
}

#[derive(Debug, Clone)]
/// Owns active buff instances, storage policy, private act state, and buff UID allocation.
/// Callers submit `BuffCommand`s rather than choosing stacking, exclusion, or UID policy.
pub struct BuffManager {
    catalog_data: Option<crate::catalog::BattleCatalog>,
    buffs: Vec<ActiveBuff>,
    entities: Vec<TrackedEntity>,
    team_types: HashMap<i64, i32>,
    added_by_owner: HashMap<(i64, i32), i32>,
    added_by_owner_type: HashMap<(i64, i32), i32>,
    added_by_team: HashMap<(i32, i32), i32>,
    added_history: HashMap<i64, Vec<i32>>,
    triggered_buff_additions: Vec<(i64, i32)>,
    action_removals: Vec<crate::engine::event::payload::BuffChangeEvent>,
    diamond_bullet_triggers: HashMap<i64, i32>,
    diamond_bullet_casts_this_round: HashMap<i64, i32>,
    layer_settlement: layer_settlement::Ledger,
    act_states: HashMap<(i64, i32), state::DotState>,
    act_values: HashMap<(i64, i32), i32>,
    grant_values: HashMap<(i64, i32), i32>,
    attr_snapshots: HashMap<(i64, i64, AttrId), i32>,
    mode_attributes: HashMap<i32, i32>,
    mode_career: i32,
    transition_progress: HashMap<(i64, i32), i32>,
    // Pre-reserved grant UIDs keyed FIFO by (target_uid, buff_id). Only 1024
    // MonitorContinueChannel queues reservations (with all four operands
    // validated by the registry), and shipped 1024 reward buffs have no
    // competing grant source while the channel child resolves.
    reserved_grant_uids: HashMap<(i64, i32), VecDeque<i64>>,
    transaction: BuffTransactionState,
    fight_version: FightVersion,
    attacker: BuffUidAllocator,
    defender: BuffUidAllocator,
}

impl Default for BuffManager {
    fn default() -> Self {
        Self {
            catalog_data: None,
            buffs: Vec::new(),
            entities: Vec::new(),
            team_types: HashMap::new(),
            added_by_owner: HashMap::new(),
            added_by_owner_type: HashMap::new(),
            added_by_team: HashMap::new(),
            added_history: HashMap::new(),
            triggered_buff_additions: Vec::new(),
            action_removals: Vec::new(),
            diamond_bullet_triggers: HashMap::new(),
            diamond_bullet_casts_this_round: HashMap::new(),
            layer_settlement: layer_settlement::Ledger::default(),
            act_states: HashMap::new(),
            act_values: HashMap::new(),
            grant_values: HashMap::new(),
            attr_snapshots: HashMap::new(),
            mode_attributes: HashMap::new(),
            mode_career: 0,
            transition_progress: HashMap::new(),
            reserved_grant_uids: HashMap::new(),
            transaction: BuffTransactionState::default(),
            fight_version: FightVersion::default(),
            attacker: BuffUidAllocator::new(ATTACKER_BUFF_UID_START),
            defender: BuffUidAllocator::new(DEFENDER_BUFF_UID_START),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct BuffTransactionState {
    depth: usize,
    progressed_stack_buff_ids: HashSet<i32>,
    capped_stack_attempts: HashSet<(i64, i32)>,
}

pub(crate) struct StagedReplacementBuff {
    index: usize,
    buff: ActiveBuff,
}

impl BuffManager {
    pub fn diamond_bullet_triggers(&self, owner_uid: i64) -> i32 {
        self.diamond_bullet_triggers
            .get(&owner_uid)
            .copied()
            .unwrap_or_default()
    }

    pub fn diamond_bullet_casts_this_round(&self, owner_uid: i64) -> i32 {
        self.diamond_bullet_casts_this_round
            .get(&owner_uid)
            .copied()
            .unwrap_or_default()
    }

    pub(crate) fn clear_round_diamond_bullet_casts(&mut self) {
        self.diamond_bullet_casts_this_round.clear();
    }

    pub(crate) fn stage_unpublished_replacement(
        &mut self,
        target_uid: i64,
        buff_uid: i64,
    ) -> Option<StagedReplacementBuff> {
        let index = self.buffs.iter().position(|active| {
            active.owner_uid == target_uid && active.buff.uid == Some(buff_uid)
        })?;
        let buff = self.buffs.remove(index);
        Some(StagedReplacementBuff { index, buff })
    }

    pub(crate) fn restore_unpublished_replacement(&mut self, staged: StagedReplacementBuff) {
        let index = staged.index.min(self.buffs.len());
        self.buffs.insert(index, staged.buff);
    }

    fn tracks_single_transition(definition: &BuffDefinition) -> bool {
        matches!(definition.stack_transition(), Some((threshold, replacement))
            if threshold > 0 && replacement > 0)
            && BuffPolicy::from_definition(definition).storage == BuffStorage::Single
    }

    fn reconcile_transition_progress(&mut self) {
        let active = self
            .buffs
            .iter()
            .filter_map(|buff| {
                let definition = buff.definition.as_ref()?;
                Self::tracks_single_transition(definition).then_some((
                    (buff.owner_uid, buff.buff.buff_id?),
                    count_or_layer_from(&buff.buff, Some(definition)).max(1),
                ))
            })
            .collect::<HashMap<_, _>>();

        self.transition_progress
            .retain(|key, _| active.contains_key(key));
        for (key, initial) in active {
            self.transition_progress.entry(key).or_insert(initial);
        }
    }

    pub(crate) fn set_catalog(&mut self, catalog: crate::catalog::BattleCatalog) {
        self.catalog_data = Some(catalog);
    }

    pub(crate) fn try_catalog(&self) -> Option<crate::catalog::BattleCatalog> {
        self.catalog_data
    }

    pub(crate) fn uses_shared_uid_lane(&self) -> bool {
        uid::uses_shared_lane(self.fight_version)
    }

    fn catalog(&self) -> crate::catalog::BattleCatalog {
        if let Some(catalog) = self.catalog_data {
            return catalog;
        }
        #[cfg(test)]
        return crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        #[cfg(not(test))]
        panic!("buff manager was not constructed with a catalog")
    }

    pub(crate) fn begin_transaction(&mut self) {
        if self.transaction.depth == 0 {
            self.transaction.progressed_stack_buff_ids.clear();
            self.transaction.capped_stack_attempts.clear();
        }
        self.transaction.depth += 1;
    }

    pub(crate) fn end_transaction(&mut self) {
        debug_assert!(self.transaction.depth > 0);
        self.transaction.depth = self.transaction.depth.saturating_sub(1);
        if self.transaction.depth == 0 {
            self.transaction.progressed_stack_buff_ids.clear();
            self.transaction.capped_stack_attempts.clear();
        }
    }

    fn transaction_has_stack_progress(&self, buff_id: i32) -> bool {
        self.transaction.depth > 0
            && self
                .transaction
                .progressed_stack_buff_ids
                .contains(&buff_id)
    }

    fn record_transaction_stack_progress(&mut self, buff_id: i32) {
        if self.transaction.depth > 0 {
            self.transaction.progressed_stack_buff_ids.insert(buff_id);
        }
    }

    fn transaction_has_capped_stack_attempt(&self, owner_uid: i64, buff_id: i32) -> bool {
        self.transaction.depth > 0
            && self
                .transaction
                .capped_stack_attempts
                .contains(&(owner_uid, buff_id))
    }

    fn record_transaction_capped_stack_attempt(&mut self, owner_uid: i64, buff_id: i32) {
        if self.transaction.depth > 0 {
            self.transaction
                .capped_stack_attempts
                .insert((owner_uid, buff_id));
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct ActiveBuff {
    owner_uid: i64,
    team_type: i32,
    type_id: i32,
    definition: Option<BuffDefinition>,
    fanout_emitter_uid: Option<i64>,
    fanout_carrier_uid: Option<i64>,
    array_owner: Option<array::ArrayBuffOwner>,
    effective: bool,
    moxie_field: Option<moxie_field::MoxieField>,
    buff: BuffInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TrackedEntity {
    uid: i64,
    model_id: i32,
    team_type: i32,
    career: i32,
    active: bool,
}

/// Values resolved outside the buff manager before a grant is planned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct GrantInputs {
    pub source_attack: Option<i32>,
    pub source_max_hp: Option<i32>,
    pub resist_roll: Option<ResistRoll>,
}

/// A partial-resistance roll for one grant, rolled like a crit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ResistRoll {
    pub target_uid: i64,
    pub buff_id: i32,
    pub resisted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BuffAddArgs {
    layer: i32,
    count: i32,
    layer_specified: bool,
}

#[derive(Debug, Clone, Copy)]
struct BuffRoute {
    source_uid: i64,
    target_uid: i64,
    buff_id: i32,
}

impl BuffRoute {
    fn new(source_uid: i64, target_uid: i64, buff_id: i32) -> Self {
        Self {
            source_uid,
            target_uid,
            buff_id,
        }
    }
}

impl BuffAddArgs {
    fn layer(layer: i32) -> Self {
        Self {
            layer,
            count: 0,
            layer_specified: true,
        }
    }

    fn count(count: i32) -> Self {
        Self {
            layer: 0,
            count,
            layer_specified: false,
        }
    }
}

fn attribute_amount(buff: &BuffInfo, definition: Option<&BuffDefinition>) -> i32 {
    if definition.is_some_and(BuffDefinition::stacks_as_copies) {
        return 1;
    }
    buff.layer
        .filter(|layer| *layer > 0)
        .or_else(|| buff.count.filter(|count| *count > 0))
        .unwrap_or(1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum LayerHaloWireType {
    Master = 1,
    Slave = 2,
}

fn buff_wire_type(
    catalog: crate::catalog::BattleCatalog,
    buff_id: i32,
    source_uid: i64,
    target_uid: i64,
) -> i32 {
    if halo::has_layer_master(catalog, buff_id) {
        if source_uid == target_uid {
            LayerHaloWireType::Master as i32
        } else {
            LayerHaloWireType::Slave as i32
        }
    } else {
        0
    }
}

fn is_layer_halo_slave(buff: &BuffInfo) -> bool {
    buff.r#type == Some(LayerHaloWireType::Slave as i32)
}

fn layer_halo_carrier_uid(active: &ActiveBuff) -> Option<i64> {
    active
        .fanout_carrier_uid
        .filter(|_| is_layer_halo_slave(&active.buff))
}

impl BuffManager {
    fn follows_layer_halo_master(&self, active: &ActiveBuff) -> bool {
        layer_halo_carrier_uid(active).is_some_and(|carrier_uid| {
            self.buffs
                .iter()
                .any(|master| master.buff.uid == Some(carrier_uid))
        })
    }
}

fn fallback_type_id(buff: &BuffInfo) -> i32 {
    buff.buff_id
        .filter(|id| *id != 0)
        .or(buff.r#type.filter(|id| *id != 0))
        .unwrap_or_default()
}

fn count_or_layer(buff: &BuffInfo) -> i32 {
    let definition = buff.buff_id.and_then(BuffDefinition::get);
    count_or_layer_from(buff, definition.as_ref())
}

fn count_or_layer_from(buff: &BuffInfo, definition: Option<&BuffDefinition>) -> i32 {
    match definition {
        Some(definition) if definition.stacks_as_copies() => 1,
        Some(definition) if definition.uses_stack_layer() => buff.layer.unwrap_or_default().max(0),
        Some(definition) if definition.uses_typed_count() => buff.count.unwrap_or_default().max(0),
        _ => buff
            .count
            .filter(|count| *count > 0)
            .or_else(|| buff.layer.filter(|layer| *layer > 0))
            .unwrap_or(1),
    }
}

impl BuffManager {
    fn reserve_grant_uid(&mut self, target_uid: i64, buff_id: i32, uid: i64) {
        self.reserved_grant_uids
            .entry((target_uid, buff_id))
            .or_default()
            .push_back(uid);
    }

    fn reserved_grant_uid(&self, target_uid: i64, buff_id: i32) -> Option<i64> {
        self.reserved_grant_uids
            .get(&(target_uid, buff_id))?
            .front()
            .copied()
    }

    fn take_reserved_grant_uid(&mut self, target_uid: i64, buff_id: i32) -> Option<i64> {
        let key = (target_uid, buff_id);
        let queue = self.reserved_grant_uids.get_mut(&key)?;
        let uid = queue.pop_front();
        let empty = queue.is_empty();
        if empty {
            self.reserved_grant_uids.remove(&key);
        }
        uid
    }

    fn record_added(
        &mut self,
        owner_uid: i64,
        buff_id: i32,
        amount: i32,
    ) -> Option<crate::engine::event::payload::BuffAddedTotals> {
        let totals = self.count_added(owner_uid, buff_id, amount)?;
        self.record_acquisition(owner_uid, buff_id);
        Some(totals)
    }

    fn count_added(
        &mut self,
        owner_uid: i64,
        buff_id: i32,
        amount: i32,
    ) -> Option<crate::engine::event::payload::BuffAddedTotals> {
        if amount <= 0 {
            return None;
        }
        let owner_total = {
            let entry = self.added_by_owner.entry((owner_uid, buff_id)).or_default();
            *entry += amount;
            *entry
        };
        let team_total = self.team_type(owner_uid).map(|team_type| {
            let entry = self.added_by_team.entry((team_type, buff_id)).or_default();
            *entry += amount;
            *entry
        });
        let type_id = self.catalog().buff_type_id(buff_id);
        let owner_type_total = {
            let total = self
                .added_by_owner_type
                .entry((owner_uid, type_id))
                .or_default();
            *total = total.saturating_add(amount);
            *total
        };
        Some(crate::engine::event::payload::BuffAddedTotals {
            added_amount: amount,
            owner_total,
            team_total,
            owner_type_total,
        })
    }

    fn record_acquisition(&mut self, owner_uid: i64, buff_id: i32) {
        self.added_history
            .entry(owner_uid)
            .or_default()
            .push(buff_id);
    }

    pub(crate) fn replace_action_removals(
        &mut self,
        removals: Vec<crate::engine::event::payload::BuffChangeEvent>,
    ) -> Vec<crate::engine::event::payload::BuffChangeEvent> {
        std::mem::replace(&mut self.action_removals, removals)
    }

    pub(crate) fn action_removed_type_count(&self, owner_uid: i64, type_id: i32) -> usize {
        self.action_removals
            .iter()
            .filter(|change| {
                change.target_uid == owner_uid
                    && self.catalog().buff_type_id(change.buff_id) == type_id
            })
            .count()
    }

    pub(crate) fn clear_triggered_buff_additions(&mut self) {
        self.triggered_buff_additions.clear();
    }

    pub(crate) fn record_triggered_buff_addition(&mut self, target_uid: i64, buff_id: i32) {
        if target_uid != 0 && buff_id > 0 {
            self.triggered_buff_additions.push((target_uid, buff_id));
        }
    }

    pub fn has_triggered_buff_on_other(&self, owner_uid: i64, buff_id: i32) -> bool {
        self.triggered_buff_additions
            .iter()
            .any(|&(target_uid, added_id)| {
                target_uid != owner_uid
                    && (added_id == buff_id || self.catalog().buff_type_id(added_id) == buff_id)
            })
    }

    pub fn added_history_for_owner(&self, owner_uid: i64) -> &[i32] {
        self.added_history
            .get(&owner_uid)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub fn added_count_for_owner(&self, owner_uid: i64, buff_ids: &[i32]) -> i32 {
        buff_ids
            .iter()
            .map(|buff_id| {
                self.added_by_owner
                    .get(&(owner_uid, *buff_id))
                    .copied()
                    .unwrap_or(0)
            })
            .sum()
    }

    pub fn added_type_count_for_owner(&self, owner_uid: i64, type_ids: &[i32]) -> i32 {
        self.added_by_owner_type
            .iter()
            .filter(|((uid, type_id), _)| *uid == owner_uid && type_ids.contains(type_id))
            .map(|(_, amount)| *amount)
            .sum()
    }

    pub fn added_count_for_team(&self, team_type: i32, buff_ids: &[i32]) -> i32 {
        buff_ids
            .iter()
            .map(|buff_id| {
                self.added_by_team
                    .get(&(team_type, *buff_id))
                    .copied()
                    .unwrap_or(0)
            })
            .sum()
    }
}

fn typed_count_repeat(
    definition: &BuffDefinition,
    layer: i32,
    layer_specified: bool,
    count: i32,
) -> i32 {
    if !definition.uses_typed_count() {
        1
    } else if count > 0 {
        count
    } else if layer_specified && layer > 0 {
        layer
    } else {
        1
    }
}

pub(crate) fn configured_timed_stacks(game: &config::GameDB, buff_id: i32) -> Option<bool> {
    BuffDefinition::configured(game, buff_id).map(|definition| definition.trims_timed_stack_cap())
}

pub(crate) fn grants_stacks_as_copies(buff_id: i32) -> bool {
    BuffDefinition::get(buff_id).is_some_and(|definition| {
        definition.stacks_as_copies()
            || definition.expands_reapply_reserve_as_copies()
            || definition.shared_group_capacity().is_some()
    })
}

pub(crate) fn repeats_as_individual_grants(buff_id: i32) -> bool {
    BuffDefinition::get(buff_id).is_some_and(|definition| definition.repeats_as_individual_grants())
}

#[cfg(test)]
pub(crate) fn emits_existing_layer_on_refresh(buff_id: i32) -> bool {
    BuffDefinition::get(buff_id)
        .is_some_and(|definition| definition.emits_existing_layer_on_refresh())
}

#[cfg(test)]
mod tests;
