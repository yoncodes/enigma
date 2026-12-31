use std::{collections::HashMap, sync::OnceLock};

use crate::engine::entity::attr::AttrId;
use crate::engine::skill::buff_act::{effect_time::NO_DURATION_STAGE, registry::BuffActKind};

use super::{BuffStatus, feature::ResolvedBuffFeature};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum BuffIncludeType {
    ReplaceExisting = 1,
    ExistingRefresh = 2,
    OwnUid = 3,
    /// A timed grant replaces an existing timed rank of the same type, regardless of source.
    ReplaceTimedCopy = 4,
    PermanentMechanicCarrier = 5,
    SharedTypeFamily = 6,
    ReapplyReserve = 7,
    KeepExistingTypeFamily = 8,
    Count = 9,
    Stacked = 10,
    Layer = 11,
    Stacked12 = 12,
    GroupCapacity = 13,
    Stacked14 = 14,
    TimedIndependentStacks = 15,
    Counted = 16,
    CappedSeparateCopies = 17,
}

impl BuffIncludeType {
    const CONDITION_STACK_LAYER_TYPES: [Self; 2] = [Self::Stacked, Self::TimedIndependentStacks];
    const STACK_TYPES: [Self; 3] = [Self::Stacked, Self::Stacked12, Self::TimedIndependentStacks];
    const LAYER_TYPES: [Self; 4] = [
        Self::Stacked,
        Self::Layer,
        Self::Stacked12,
        Self::TimedIndependentStacks,
    ];
    const CAPPED_COPY_TYPES: [Self; 2] = [Self::Stacked14, Self::CappedSeparateCopies];

    fn id(self) -> i32 {
        self as i32
    }

    fn from_id(id: i32) -> Option<Self> {
        Some(match id {
            1 => Self::ReplaceExisting,
            2 => Self::ExistingRefresh,
            3 => Self::OwnUid,
            4 => Self::ReplaceTimedCopy,
            5 => Self::PermanentMechanicCarrier,
            6 => Self::SharedTypeFamily,
            7 => Self::ReapplyReserve,
            8 => Self::KeepExistingTypeFamily,
            9 => Self::Count,
            10 => Self::Stacked,
            11 => Self::Layer,
            12 => Self::Stacked12,
            13 => Self::GroupCapacity,
            14 => Self::Stacked14,
            15 => Self::TimedIndependentStacks,
            16 => Self::Counted,
            17 => Self::CappedSeparateCopies,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::ReplaceExisting => "ReplaceExisting",
            Self::ExistingRefresh => "ExistingRefresh",
            Self::OwnUid => "OwnUid",
            Self::ReplaceTimedCopy => "ReplaceTimedCopy",
            Self::PermanentMechanicCarrier => "PermanentMechanicCarrier",
            Self::SharedTypeFamily => "SharedTypeFamily",
            Self::ReapplyReserve => "ReapplyReserve",
            Self::KeepExistingTypeFamily => "KeepExistingTypeFamily",
            Self::Count => "Count",
            Self::Stacked => "Stacked",
            Self::Layer => "Layer",
            Self::Stacked12 => "Stacked12",
            Self::GroupCapacity => "GroupCapacity",
            Self::Stacked14 => "Stacked14",
            Self::TimedIndependentStacks => "TimedIndependentStacks",
            Self::Counted => "Counted",
            Self::CappedSeparateCopies => "CappedSeparateCopies",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BuffDefinition {
    id: i32,
    type_id: i32,
    pub(super) group: i32,
    is_no_show: bool,
    pub(super) status_id: i32,
    pub status: BuffStatus,
    // The buff type's "cannot be dispelled"; targeted removals still apply.
    pub(super) cannot_remove: bool,
    pub duration: i32,
    count: i32,
    exclude_type_ids: Vec<i32>,
    exclude_status_ids: Vec<i32>,
    include_entries: Vec<(i32, i32)>,
    include_types_valid: bool,
    attribute_deltas: Vec<(AttrId, i32)>,
    features: Vec<ResolvedBuffFeature>,
    has_features: bool,
    pub act_common_params: String,
    pub take_stage: i32,
    take_act: String,
}

impl BuffDefinition {
    pub(super) fn include_entry_name(include_type: i32, value: i32) -> String {
        let name = if include_type == BuffIncludeType::ReapplyReserve.id() && value > 0 {
            "SameTypeCapacity"
        } else {
            BuffIncludeType::from_id(include_type)
                .map(BuffIncludeType::name)
                .unwrap_or("Unknown")
        };
        if value > 0 {
            format!("{name}({include_type}#{value})")
        } else {
            format!("{name}({include_type})")
        }
    }

    pub fn get(buff_id: i32) -> Option<Self> {
        static DEFINITIONS: OnceLock<HashMap<i32, BuffDefinition>> = OnceLock::new();
        let db = crate::catalog::BattleCatalog::try_global()?.game_data();
        DEFINITIONS
            .get_or_init(|| {
                db.skill_buff
                    .all()
                    .iter()
                    .map(|row| (row.id, Self::from_row(db, row)))
                    .collect()
            })
            .get(&buff_id)
            .cloned()
    }

    pub(super) fn configured(game: &config::GameDB, buff_id: i32) -> Option<Self> {
        game.skill_buff
            .get(buff_id)
            .map(|row| Self::from_row(game, row))
    }

    fn from_row(game: &config::GameDB, row: &config::skill_buff::SkillBuff) -> Self {
        let effective_type_id = if row.type_id != 0 {
            row.type_id
        } else {
            row.id
        };
        let buff_type = game.skill_bufftype.get(effective_type_id);
        let include_types = buff_type
            .map(|row| row.include_types.as_str())
            .unwrap_or_default();
        let exclude_types = buff_type
            .map(|row| row.exclude_types.as_str())
            .unwrap_or_default();
        let features = row.features.as_str();
        let status_id = buff_type.map(|row| row.r#type).unwrap_or(row.is_good_buff);
        let include_entries = parse_include_entries(include_types);
        let include_types_valid = include_entries.is_ok();
        let mut resolved_features = super::feature::resolve_features_from(Some(game), features);
        let has_description =
            crate::engine::skill::buff_act::registry::has_authored_description(game, &row.desc);
        for feature in &mut resolved_features {
            if let Some(definition) = feature.values.first().and_then(|act_id| {
                crate::engine::skill::buff_act::registry::find(*act_id, &feature.act_type)
            }) {
                let carrier_supported = definition.supports_carrier(game, row);
                if !carrier_supported {
                    feature.wire = None;
                }
                feature.arguments_supported &=
                    carrier_supported && (!definition.description_required || has_description);
            }
        }
        Self {
            id: row.id,
            type_id: row.type_id,
            group: buff_type.map(|row| row.group).unwrap_or_default(),
            is_no_show: row.is_no_show != 0,
            status_id,
            status: BuffStatus::from_id(status_id),
            cannot_remove: buff_type.is_some_and(|row| row.cannot_remove),
            duration: row.during_time,
            count: row.effect_count,
            exclude_type_ids: parse_exclude_type_ids(exclude_types),
            exclude_status_ids: parse_exclude_status_ids(exclude_types),
            include_entries: include_entries.unwrap_or_default(),
            include_types_valid,
            attribute_deltas: parse_attribute_deltas(game, features),
            features: resolved_features,
            has_features: !features.trim().is_empty(),
            act_common_params: initial_act_common_params(game, features),
            take_stage: buff_type.map(|row| row.take_stage).unwrap_or_default(),
            take_act: buff_type
                .map(|row| row.take_act.clone())
                .unwrap_or_default(),
        }
    }

    pub fn effective_type_id(&self) -> i32 {
        if self.type_id != 0 {
            self.type_id
        } else {
            self.id
        }
    }

    pub(super) fn id(&self) -> i32 {
        self.id
    }

    pub fn uses_stack_layer(&self) -> bool {
        self.is_stackable_type() || self.is_layer_type()
    }

    pub(super) fn accepts_explicit_grant_amount(&self) -> bool {
        self.uses_stack_layer()
            || (!self.uses_stack_layer()
                && self.count > 0
                && self.effective_type_id() == self.id
                && self.status_id == 5
                && self.has_include_type(BuffIncludeType::ExistingRefresh)
                && self.has_features
                && self
                    .features
                    .iter()
                    .any(|feature| feature.kind == Some(BuffActKind::Bullet))
                && self.take_act.is_empty())
    }

    pub fn exclude_type_ids(&self) -> &[i32] {
        &self.exclude_type_ids
    }

    pub fn exclude_status_ids(&self) -> &[i32] {
        &self.exclude_status_ids
    }

    pub(in crate::engine::manager::buff) fn is_pure_exclusion_carrier(&self) -> bool {
        !self.has_features
            && (!self.exclude_type_ids.is_empty() || !self.exclude_status_ids.is_empty())
    }

    pub(super) fn features(&self) -> &[ResolvedBuffFeature] {
        &self.features
    }

    #[cfg(test)]
    pub(super) fn replace_features_for_test(&mut self, features: Vec<ResolvedBuffFeature>) {
        self.features = features;
    }

    pub(super) fn take_action(&self) -> Option<super::BuffTakeAction> {
        super::BuffTakeAction::parse(&self.take_act)
    }

    pub(super) fn stack_transition(&self) -> Option<(i32, i32)> {
        use crate::engine::skill::buff_act::registry::BuffActKind;

        self.features.iter().find_map(|feature| {
            (feature.kind == Some(BuffActKind::BuffReplace))
                .then(|| Some((*feature.values.get(1)?, *feature.values.get(2)?)))?
        })
    }

    #[cfg(test)]
    pub(super) fn wire_markers(
        &self,
        phase: crate::engine::skill::buff_act::wire::WirePhase,
    ) -> Vec<i32> {
        self.wire_markers_for(phase, None)
    }

    pub(super) fn command_add_wire_markers(&self) -> Vec<i32> {
        self.wire_markers_for(
            crate::engine::skill::buff_act::wire::WirePhase::Add,
            Some(crate::engine::event::kind::EventKind::BuffAdded),
        )
    }

    fn wire_markers_for(
        &self,
        phase: crate::engine::skill::buff_act::wire::WirePhase,
        transaction_event: Option<crate::engine::event::kind::EventKind>,
    ) -> Vec<i32> {
        if phase == crate::engine::skill::buff_act::wire::WirePhase::Refresh
            && self.has_initial_state_refresh_projection()
        {
            return Vec::new();
        }
        self.features
            .iter()
            .enumerate()
            .filter(|(index, feature)| {
                (phase == crate::engine::skill::buff_act::wire::WirePhase::Static
                    || !mutates_max_hp(feature))
                    && !self.transaction_owns_feature_marker(*index, feature, transaction_event)
            })
            .flat_map(|(_, feature)| feature.wire_markers(phase).iter().copied())
            .collect()
    }

    pub(super) fn transaction_owns_feature_marker(
        &self,
        index: usize,
        feature: &ResolvedBuffFeature,
        event: Option<crate::engine::event::kind::EventKind>,
    ) -> bool {
        if !transaction_owns_marker(feature, event) {
            return false;
        }
        if event == Some(crate::engine::event::kind::EventKind::BuffAdded)
            && feature.kind == Some(BuffActKind::CantGetExskill)
        {
            return self.features[..index].iter().any(|prior| {
                prior.arguments_supported
                    && prior.values.first().copied().is_some_and(|prior_act_id| {
                        crate::engine::skill::buff_act::precedes_cant_get_exskill_grant_marker(
                            prior_act_id,
                            &prior.act_type,
                        )
                    })
            });
        }
        true
    }

    pub(super) fn command_refresh_wire_markers(
        &self,
        transaction_event: Option<crate::engine::event::kind::EventKind>,
    ) -> Vec<i32> {
        let phase = crate::engine::skill::buff_act::wire::WirePhase::Refresh;
        let command_owns_attribute_markers = self.command_owns_attribute_refresh_markers();
        if self.has_initial_state_refresh_projection() {
            return Vec::new();
        }
        self.features
            .iter()
            .enumerate()
            .filter(|(index, feature)| {
                !(mutates_max_hp(feature)
                    || self.is_layer_type() && feature.kind == Some(BuffActKind::Dot))
                    && (!self.transaction_owns_feature_marker(*index, feature, transaction_event)
                        || (command_owns_attribute_markers
                            && feature.kind == Some(BuffActKind::Attr)))
            })
            .flat_map(|(_, feature)| feature.wire_markers(phase).iter().copied())
            .collect()
    }

    pub(super) fn command_owns_attribute_refresh_markers(&self) -> bool {
        self.has_initial_state_refresh_projection()
            || (self.features.iter().any(|feature| {
                matches!(
                    feature.kind,
                    Some(
                        BuffActKind::RealHarmFix
                            | BuffActKind::RealHurtFix
                            | BuffActKind::ShareHurt
                    )
                )
            }) && !self.features.iter().any(mutates_max_hp))
    }

    fn has_initial_state_refresh_projection(&self) -> bool {
        self.features.iter().any(|feature| {
            feature.arguments_supported
                && feature.initial_state.is_some()
                && feature
                    .wire
                    .is_some_and(|wire| wire.projects_initial_state_on_refresh)
        })
    }

    pub(super) fn projects_initial_state_on_refresh(&self, act_id: i32) -> bool {
        self.features.iter().any(|feature| {
            feature.arguments_supported
                && feature.values.first() == Some(&act_id)
                && feature.initial_state.is_some()
                && feature
                    .wire
                    .is_some_and(|wire| wire.projects_initial_state_on_refresh)
        })
    }

    pub(super) fn marker_effect_num(
        &self,
        effect_type: i32,
        act_common_params: Option<&str>,
    ) -> i32 {
        use sonettobuf::effect_type_enum::EffectType;

        let kind = match EffectType::try_from(effect_type) {
            Ok(EffectType::Exskillpointchange) => Some(BuffActKind::ExSkillPointChange),
            Ok(EffectType::Skillleveljudgeadd) => Some(BuffActKind::SkillLevelJudgeAdd),
            _ => None,
        };
        if let Some(kind) = kind {
            return self
                .features
                .iter()
                .filter(|feature| feature.kind == Some(kind) && feature.arguments_supported)
                .filter_map(|feature| feature.values.get(1))
                .sum();
        }
        crate::engine::buff::marker::effect_num(effect_type, act_common_params)
    }

    pub(super) fn state_snapshot_wire(&self, params: Option<&str>) -> Vec<(i32, Option<String>)> {
        self.features
            .iter()
            .filter_map(|feature| feature.wire)
            .flat_map(|wire| {
                wire.markers(crate::engine::skill::buff_act::wire::WirePhase::Refresh)
                    .iter()
                    .copied()
                    .map(move |effect_type| (effect_type, wire.snapshot_reserve_str(params)))
            })
            .collect()
    }

    pub(super) fn state_snapshot_wire_for_buff_act(
        &self,
        key: crate::engine::skill::rule::DefinitionKey,
        params: Option<&str>,
    ) -> Vec<(i32, Option<String>)> {
        self.features
            .iter()
            .filter_map(|feature| feature.wire)
            .filter(|wire| wire.key == key)
            .flat_map(|wire| {
                wire.markers(crate::engine::skill::buff_act::wire::WirePhase::Refresh)
                    .iter()
                    .copied()
                    .map(move |effect_type| (effect_type, wire.snapshot_reserve_str(params)))
            })
            .collect()
    }

    pub(super) fn state_snapshot_effect_num(
        &self,
        effect_type: i32,
        before_params: Option<&str>,
        after_params: Option<&str>,
    ) -> i32 {
        use crate::engine::skill::buff_act::registry::BuffActKind;

        if effect_type == sonettobuf::effect_type_enum::EffectType::Expointoverflowbank as i32
            && self
                .features
                .iter()
                .any(|feature| feature.kind == Some(BuffActKind::ExPointOverflowBank))
        {
            let state = |params: Option<&str>| {
                params
                    .and_then(|raw| raw.rsplit('#').next())
                    .and_then(|value| value.parse::<i32>().ok())
                    .unwrap_or_default()
            };
            return state(after_params) - state(before_params);
        }
        if effect_type == sonettobuf::effect_type_enum::EffectType::Storageinjury as i32
            && self
                .features
                .iter()
                .any(|feature| feature.kind == Some(BuffActKind::InjuryBank))
        {
            return after_params
                .and_then(|raw| raw.split('#').nth(1))
                .and_then(|value| value.parse::<i32>().ok())
                .unwrap_or_default();
        }
        0
    }

    pub(super) fn fanout_markers(
        &self,
        phase: crate::engine::skill::buff_act::wire::WirePhase,
    ) -> Vec<i32> {
        use crate::engine::skill::buff_act::registry::BuffActKind;
        use sonettobuf::effect_type_enum::EffectType;

        let mut markers = Vec::new();
        for feature in &self.features {
            match feature.kind {
                Some(BuffActKind::HaloBase) => markers.push(EffectType::Haloslave as i32),
                Some(BuffActKind::MasterHalo | BuffActKind::LayerMasterHalo) => {
                    markers.push(EffectType::Layerslavehalo as i32);
                }
                Some(BuffActKind::SlaveHalo) => markers.push(EffectType::Slavehalo as i32),
                _ if !mutates_max_hp(feature) => {
                    markers.extend(feature.wire_markers(phase).iter().copied());
                }
                _ => {}
            }
        }
        markers
    }

    #[cfg(test)]
    pub(super) fn fanout_wire_markers(
        &self,
        phase: crate::engine::skill::buff_act::wire::WirePhase,
    ) -> Vec<i32> {
        use crate::engine::skill::buff_act::registry::BuffActKind;

        self.features
            .iter()
            .filter(|feature| {
                !matches!(
                    feature.kind,
                    Some(
                        BuffActKind::HaloBase
                            | BuffActKind::MasterHalo
                            | BuffActKind::LayerMasterHalo
                            | BuffActKind::SlaveHalo
                    )
                ) && !mutates_max_hp(feature)
            })
            .flat_map(|feature| feature.wire_markers(phase).iter().copied())
            .collect()
    }

    pub(super) fn refreshes_unchanged(&self) -> bool {
        self.features
            .iter()
            .filter_map(|feature| feature.wire)
            .any(|wire| wire.refreshes_unchanged)
    }

    pub(super) fn pre_add_wire_effects(&self, target_uid: i64) -> Vec<super::BuffWireEffectResult> {
        self.features
            .iter()
            .filter_map(|feature| feature.wire?.pre_add)
            .map(|effect| super::BuffWireEffectResult {
                target_uid,
                effect_type: effect.effect_type,
                effect_num: effect.effect_num,
                effect_num1: effect.effect_num1,
            })
            .collect()
    }

    pub(super) fn initial_wire_states(
        &self,
        target_uid: i64,
        buff_uid: i64,
        team_type: i32,
        current_hp: i32,
    ) -> Vec<super::BuffActInfoMarkerResult> {
        use crate::engine::skill::buff_act::registry::BuffActInitialStateRule;

        self.features
            .iter()
            .filter_map(|feature| {
                if !feature.arguments_supported {
                    return None;
                }
                feature.wire?;
                let act_id = feature.values.first().copied()?;
                let (params, str_param, marker_team) = match feature.initial_state? {
                    BuffActInitialStateRule::CrystalSelection => (
                        vec![
                            feature.values.get(1).copied().unwrap_or_default(),
                            feature.values.get(2).copied().unwrap_or_default(),
                            0,
                        ],
                        String::new(),
                        team_type,
                    ),
                    BuffActInitialStateRule::ConduitCardSelection => (
                        crate::engine::skill::buff_act::conduit_select::initial_params(
                            feature.values.get(1..)?,
                        )?,
                        String::new(),
                        team_type,
                    ),
                    BuffActInitialStateRule::BattleSelection => (
                        feature
                            .values
                            .get(1..)?
                            .iter()
                            .copied()
                            .chain(std::iter::once(0))
                            .collect(),
                        String::new(),
                        0,
                    ),
                    BuffActInitialStateRule::ButterflyAllowedSkillKinds => (
                        feature.values.get(3..)?.to_vec(),
                        format!("{},0,0", feature.values.get(1)?),
                        team_type,
                    ),
                    BuffActInitialStateRule::ZeroInteger => (vec![0], String::new(), 0),
                    BuffActInitialStateRule::HeatScale => (vec![0], String::new(), 0),
                    BuffActInitialStateRule::CurrentHpPermille => (
                        Vec::new(),
                        (current_hp * feature.values.get(1).copied().unwrap_or_default() / 1000)
                            .to_string(),
                        0,
                    ),
                    BuffActInitialStateRule::SourceAttackThreshold
                    | BuffActInitialStateRule::SourceAttackAttribute
                    | BuffActInitialStateRule::SourceAttack
                    | BuffActInitialStateRule::FoundationCounter
                    | BuffActInitialStateRule::RippleCapacity => return None,
                    BuffActInitialStateRule::FirstArgument => (
                        vec![feature.values.get(1).copied().unwrap_or_default()],
                        String::new(),
                        0,
                    ),
                    BuffActInitialStateRule::SecondArgument => (
                        vec![feature.values.get(2).copied().unwrap_or_default()],
                        String::new(),
                        0,
                    ),
                    BuffActInitialStateRule::StringCounter => (Vec::new(), "0".to_owned(), 0),
                    BuffActInitialStateRule::GrantValue => return None,
                    BuffActInitialStateRule::LostHpToFakeHp => return None,
                    BuffActInitialStateRule::HedoneEnergy => {
                        let config = crate::engine::skill::buff_act::hedone_card::parse(
                            feature.values.get(1..)?,
                        )?;
                        (vec![0, config.storage_limit, 0], String::new(), 0)
                    }
                };
                Some(super::BuffActInfoMarkerResult {
                    target_uid,
                    buff_uid,
                    act_id,
                    params,
                    str_param: Some(str_param),
                    team_type: marker_team,
                })
            })
            .collect()
    }

    pub(super) fn projects_initial_wire_state(&self, act_id: i32) -> bool {
        self.features.iter().any(|feature| {
            feature.arguments_supported
                && feature.values.first() == Some(&act_id)
                && feature.initial_state.is_some()
                && feature.wire.is_some_and(|wire| wire.initial_state_marker)
        })
    }

    pub(super) fn has_effect_count(&self) -> bool {
        self.count > 0
    }

    // Excluded entries name buff types: Master Assassin's "2#229501" rejects Apprentice
    // Assassin 2295013 of type 229501, and Vajra's Boon's "2#2130005" is "Immune to Fragile".
    pub fn blocks_type(&self, type_id: i32) -> bool {
        self.exclude_type_ids.contains(&type_id)
    }

    pub fn blocks_status_id(&self, status_id: i32) -> bool {
        self.exclude_status_ids.contains(&status_id)
    }

    pub fn attribute_deltas(&self) -> &[(AttrId, i32)] {
        &self.attribute_deltas
    }

    pub(super) fn initial_planned_act_info(
        &self,
        source_attack: Option<i32>,
        target_max_hp: i32,
        grant_values: &[(i32, i32)],
    ) -> Option<Vec<sonettobuf::BuffActInfo>> {
        let values = self
            .features
            .iter()
            .filter_map(|feature| {
                use crate::engine::skill::buff_act::registry::BuffActInitialStateRule;

                let initial_state = feature.initial_state?;
                let act_id = *feature.values.first()?;
                match initial_state {
                    BuffActInitialStateRule::SourceAttackThreshold => Some(sonettobuf::BuffActInfo {
                        act_id: Some(act_id),
                        param: Vec::new(),
                        str_param: Some(
                            crate::engine::skill::buff_act::real_damage_kill::initial_source_attack_threshold(
                                source_attack?,
                                target_max_hp,
                                feature.values.get(1..)?,
                            )?
                            .to_string(),
                        ),
                    }),
                    BuffActInitialStateRule::SourceAttackAttribute => {
                        let (attr_id, value) =
                            crate::engine::skill::buff_act::attr_from_entity_no_layer::snapshot(
                                source_attack?,
                                &feature.values,
                            )?;
                        Some(sonettobuf::BuffActInfo {
                            act_id: Some(act_id),
                            param: Vec::new(),
                            str_param: Some(format!("{}#{value}", attr_id.id())),
                        })
                    }
                    BuffActInitialStateRule::SourceAttack => Some(sonettobuf::BuffActInfo {
                        act_id: Some(act_id),
                        param: vec![source_attack?.max(0)],
                        str_param: Some(String::new()),
                    }),
                    BuffActInitialStateRule::RippleCapacity =>
                        crate::engine::skill::buff_act::ripple_accrual::initial_act_info(
                            source_attack?,
                            &feature.values,
                        ),
                    BuffActInitialStateRule::FoundationCounter => Some(
                        crate::engine::skill::buff_act::foundation_counter::initial_act_info(
                            source_attack?,
                            &feature.values,
                        )?,
                    ),
                    BuffActInitialStateRule::GrantValue => {
                        let value = grant_values
                            .iter()
                            .find_map(|(actual, value)| (*actual == act_id).then_some(*value))?;
                        Some(sonettobuf::BuffActInfo {
                            act_id: Some(act_id),
                            param: vec![value],
                            str_param: Some(String::new()),
                        })
                    }
                    BuffActInitialStateRule::LostHpToFakeHp => {
                        Some(crate::engine::skill::buff_act::lost_hp_to_fake_hp::initial_act_info(
                            source_attack?,
                            &feature.values,
                        )?)
                    }
                    _ => None,
                }
            })
            .collect::<Vec<_>>();
        (!values.is_empty()).then_some(values)
    }

    pub fn count(&self, intent_count: i32) -> i32 {
        if intent_count > 0 {
            intent_count
        } else {
            self.count
        }
    }

    pub fn layer(&self, intent_layer: i32, layer_specified: bool, intent_count: i32) -> i32 {
        self.cap_layer(self.raw_layer(intent_layer, layer_specified, intent_count))
    }

    pub(super) fn raw_layer(
        &self,
        intent_layer: i32,
        layer_specified: bool,
        intent_count: i32,
    ) -> i32 {
        if self.uses_stack_layer() {
            if layer_specified {
                intent_layer
            } else if intent_count > 0 {
                intent_count
            } else if self.count > 0 {
                self.count
            } else {
                1
            }
        } else if self.uses_typed_count() {
            0
        } else if layer_specified {
            intent_layer
        } else {
            0
        }
    }

    pub fn cap_layer(&self, layer: i32) -> i32 {
        let max = BuffIncludeType::LAYER_TYPES
            .into_iter()
            .find_map(|kind| {
                self.include_entries.iter().find_map(|(actual, value)| {
                    (*actual == kind.id() && *value > 0).then_some(*value)
                })
            })
            .unwrap_or_default();
        if max > 0 { layer.min(max) } else { layer }
    }

    pub(super) fn stack_max_layer(&self) -> i32 {
        BuffIncludeType::LAYER_TYPES
            .into_iter()
            .find_map(|kind| {
                self.include_entries
                    .iter()
                    .find_map(|(actual, value)| (*actual == kind.id()).then_some(*value))
            })
            .unwrap_or_default()
    }

    pub(super) fn reserves_child_after_first_apply(&self) -> bool {
        !self.has_include_type(BuffIncludeType::OwnUid)
            && self.has_features
            && !self.features.iter().any(|feature| {
                matches!(
                    feature.kind,
                    Some(
                        BuffActKind::BuffReplace
                            | BuffActKind::HaloBase
                            | BuffActKind::ShellProcess
                    )
                )
            })
            && !self
                .features
                .iter()
                .any(|feature| feature.kind == Some(BuffActKind::ExtraValueElectricTransform))
            && self.uses_stack_layer()
            && self.is_no_show
            && self.stack_max_layer() == 3
            && !self
                .features
                .iter()
                .any(|feature| feature.kind == Some(BuffActKind::Attr))
    }

    pub(super) fn reserves_child_before_explicit_layer_apply(&self) -> bool {
        self.is_no_show
            && self.uses_child_uid()
            && self.stack_max_layer() == 16
            && self.has_features
    }

    pub(super) fn reserves_child_before_reapply(&self) -> bool {
        self.count > 0
            && self.has_include_type(BuffIncludeType::ReplaceExisting)
            && self
                .features
                .iter()
                .any(|feature| feature.kind == Some(BuffActKind::AddToTarget))
    }

    pub(super) fn is_stackable_type(&self) -> bool {
        BuffIncludeType::STACK_TYPES
            .into_iter()
            .any(|include| self.has_include_type(include))
    }

    pub(super) fn counts_stacked_layers_in_conditions(&self) -> bool {
        BuffIncludeType::CONDITION_STACK_LAYER_TYPES
            .into_iter()
            .any(|include| self.has_include_type(include))
    }

    pub(super) fn has_untimed_stack_cap(&self) -> bool {
        self.duration == 0
            && self.has_include_type(BuffIncludeType::Stacked)
            && self.stack_max_layer() > 0
    }

    pub(super) fn non_attack_duration(&self) -> Option<crate::engine::skill::action::SkillPhase> {
        self.features()
            .iter()
            .filter(|feature| feature.arguments_supported)
            .find_map(|feature| {
                let act = crate::engine::skill::buff_act::registry::find(
                    *feature.values.first()?,
                    &feature.act_type,
                )?;
                let (take_stage, phase) = act.runtime.execution.non_attack_duration?;
                (take_stage == self.take_stage).then_some(phase)
            })
    }

    pub(super) fn emits_existing_layer_on_refresh(&self) -> bool {
        [BuffIncludeType::Layer, BuffIncludeType::Stacked12]
            .into_iter()
            .any(|kind| self.has_include_type(kind))
    }

    pub(super) fn merges_timed_layers(&self) -> bool {
        [BuffIncludeType::Layer, BuffIncludeType::Stacked12]
            .into_iter()
            .any(|kind| self.has_include_type(kind))
    }

    pub(super) fn shares_timed_stack_cap(&self) -> bool {
        self.duration > 0 && self.has_include_type(BuffIncludeType::Stacked)
    }

    pub(super) fn trims_timed_stack_cap(&self) -> bool {
        self.duration > 0 && self.has_include_type(BuffIncludeType::TimedIndependentStacks)
    }

    pub(super) fn reserves_child_on_layer_refresh(&self) -> bool {
        self.status != BuffStatus::Special
            || self.is_layer_type()
            || self.features.iter().any(|feature| {
                matches!(
                    feature.kind,
                    Some(BuffActKind::BuffReplace | BuffActKind::ShellProcess)
                )
            })
    }

    pub(super) fn is_layer_type(&self) -> bool {
        self.has_include_type(BuffIncludeType::Layer)
    }

    pub(super) fn clears_layer_on_depletion(&self, before_layer: Option<i32>) -> bool {
        self.is_layer_type()
            || (before_layer != Some(1)
                && !self.is_no_show
                && (self.has_include_type(BuffIncludeType::Stacked)
                    || (self.has_include_type(BuffIncludeType::TimedIndependentStacks)
                        && self.duration == 0)))
    }

    pub(super) fn uses_typed_count(&self) -> bool {
        (self.has_include_type(BuffIncludeType::Counted)
            || (!self.uses_stack_layer()
                && !self.has_include_type(BuffIncludeType::ReplaceExisting)
                && !self.has_include_type(BuffIncludeType::Stacked14)
                && self.count > 0
                && !self.reapplies_consumable_charge()))
            && self.count > 0
    }

    // Include type 2 on a timed buff without count or layers: a re-grant prolongs the held copy.
    pub(super) fn prolongs_duration(&self) -> bool {
        self.has_include_type(BuffIncludeType::ExistingRefresh)
            && self.duration > 0
            && self.count == 0
            && !self.uses_stack_layer()
    }

    pub(super) fn reserves_normal_uid_on_count_refresh(&self) -> bool {
        self.has_include_type(BuffIncludeType::ExistingRefresh)
    }

    pub(super) fn reserves_child_uid_on_count_refresh(&self) -> bool {
        self.has_include_type(BuffIncludeType::Counted)
    }

    pub(super) fn uses_shared_type_family(&self) -> bool {
        self.has_include_type(BuffIncludeType::SharedTypeFamily)
    }

    pub(super) fn keeps_existing_type_family(&self) -> bool {
        self.has_include_type(BuffIncludeType::KeepExistingTypeFamily)
    }

    pub(super) fn matches_type_family(&self) -> bool {
        self.uses_shared_type_family() || self.keeps_existing_type_family()
    }

    pub(super) fn unresolved_include_entries(&self) -> Vec<(i32, i32)> {
        self.include_entries
            .iter()
            .filter_map(|(include_type, value)| {
                match *include_type {
                    1 | 2 | 3 | 4 | 6 | 10 | 11 | 12 | 14 | 15 | 16 | 17 => false,
                    kind if kind == BuffIncludeType::PermanentMechanicCarrier.id() => false,
                    kind if kind == BuffIncludeType::ReapplyReserve.id() => false,
                    kind if kind == BuffIncludeType::GroupCapacity.id() => {
                        self.shared_group_capacity().is_none()
                    }
                    kind if kind == BuffIncludeType::KeepExistingTypeFamily.id() => false,
                    kind if kind == BuffIncludeType::Count.id() => true,
                    _ => true,
                }
                .then_some((*include_type, *value))
            })
            .collect()
    }

    pub(super) fn normal_reservations_before_reapply(&self) -> i32 {
        if self.is_no_show
            && self.duration == 1
            && self.replaces_existing_copy()
            && !self.reapplies_as_new()
            && self.features.iter().any(|feature| {
                feature.kind
                    == Some(crate::engine::skill::buff_act::registry::BuffActKind::EmitterNumChange)
            })
            && self
                .include_entries
                .contains(&(BuffIncludeType::ReapplyReserve.id(), 0))
        {
            2
        } else {
            0
        }
    }

    pub(super) fn normal_reservations_after_first_apply(&self) -> i32 {
        if self.duration <= 0 || self.take_stage == NO_DURATION_STAGE {
            return 0;
        }
        self.features
            .iter()
            .map(|feature| feature.timed_apply_uid_reservations)
            .max()
            .unwrap_or_default()
    }

    pub(super) fn uses_child_uid(&self) -> bool {
        self.uses_calculation_child_uid()
            || (self.uses_stack_layer() && !self.has_include_type(BuffIncludeType::OwnUid))
    }

    fn uses_calculation_child_uid(&self) -> bool {
        self.is_no_show
            && self.features.iter().any(|feature| {
                matches!(
                    feature.kind,
                    Some(
                        crate::engine::skill::buff_act::registry::BuffActKind::AttrOnlyCalDamageReplaceAttrAdCreator
                            | crate::engine::skill::buff_act::registry::BuffActKind::LifeAttackFixRate
                    )
                )
            })
    }

    pub(super) fn include_types_valid(&self) -> bool {
        self.include_types_valid
    }

    pub(super) fn include_entries(&self) -> &[(i32, i32)] {
        &self.include_entries
    }

    pub(super) fn matches_type_category(&self, type_id: i32) -> bool {
        self.status_id == type_id
            || self
                .include_entries
                .iter()
                .any(|(include_type, _)| *include_type == type_id)
    }

    pub(super) fn is_visible(&self) -> bool {
        !self.is_no_show
    }

    pub(super) fn syncs_single_stack_duration(&self) -> bool {
        self.act_common_params.is_empty()
            && self.has_features
            && self.has_attr_feature(AttrId::Penetration)
    }

    pub(super) fn reapplies_as_new(&self) -> bool {
        self.shared_group_capacity().is_some()
            || self.same_type_capacity().is_some()
            || self.capped_separate_copy_limit().is_some()
            || self.reapplies_consumable_charge()
            || (!self.uses_stack_layer()
                && self.count == 0
                && !self.has_include_type(BuffIncludeType::ReplaceExisting)
                && !self.has_include_type(BuffIncludeType::OwnUid)
                && !self.has_include_type(BuffIncludeType::ReplaceTimedCopy)
                && (((!self.is_no_show || self.has_include_type(BuffIncludeType::ReapplyReserve))
                    && self.duration > 0)
                    || (self.has_include_type(BuffIncludeType::ReapplyReserve)
                        && (!self.exclude_type_ids.is_empty()
                            || !self.exclude_status_ids.is_empty()))))
    }

    pub(super) fn replaces_timed_rank(&self) -> bool {
        self.duration > 0 && self.has_include_type(BuffIncludeType::ReplaceTimedCopy)
    }

    fn reapplies_consumable_charge(&self) -> bool {
        self.is_no_show
            && self.status == BuffStatus::Equipment
            && self.count > 0
            && !self.take_act.is_empty()
            && !self.has_include_type(BuffIncludeType::ReplaceExisting)
    }

    pub(super) fn stacks_as_copies(&self) -> bool {
        self.has_include_type(BuffIncludeType::Stacked14)
    }

    pub(super) fn expands_reapply_reserve_as_copies(&self) -> bool {
        !self.uses_stack_layer()
            && self.duration > 0
            && self.count == 0
            && self.has_include_type(BuffIncludeType::ReapplyReserve)
            && !self.has_include_type(BuffIncludeType::ReplaceExisting)
            && !self.has_include_type(BuffIncludeType::ReplaceTimedCopy)
    }

    pub(super) fn repeats_as_individual_grants(&self) -> bool {
        !self.uses_stack_layer() && self.has_include_type(BuffIncludeType::ReplaceExisting)
    }

    pub(super) fn capped_separate_copy_limit(&self) -> Option<i32> {
        self.include_entries
            .iter()
            .find_map(|(include_type, value)| {
                (BuffIncludeType::CAPPED_COPY_TYPES
                    .iter()
                    .any(|kind| kind.id() == *include_type)
                    && *value > 0)
                    .then_some(*value)
            })
    }

    pub(super) fn same_type_capacity(&self) -> Option<i32> {
        self.include_entries
            .iter()
            .find_map(|(include_type, value)| {
                (*include_type == BuffIncludeType::ReapplyReserve.id() && *value > 0)
                    .then_some(*value)
            })
    }

    pub(super) fn shared_group_capacity(&self) -> Option<(i32, i32)> {
        self.include_entries
            .iter()
            .find_map(|(include_type, value)| {
                (*include_type == BuffIncludeType::GroupCapacity.id()
                    && self.group > 0
                    && *value > 0)
                    .then_some((self.group, *value))
            })
    }

    pub(super) fn preserves_action_lifetime(&self) -> bool {
        self.duration == 0
            && ((self.is_no_show && !self.has_features)
                || self.features.iter().any(|feature| {
                    matches!(
                        feature.kind,
                        Some(
                            crate::engine::skill::buff_act::registry::BuffActKind::HaloBase
                                | crate::engine::skill::buff_act::registry::BuffActKind::MasterHalo
                                | crate::engine::skill::buff_act::registry::BuffActKind::LayerMasterHalo
                                | crate::engine::skill::buff_act::registry::BuffActKind::HeatScaleDecrCounter
                        )
                    )
                }))
    }

    pub(super) fn preserves_regrant(&self) -> bool {
        self.preserves_action_lifetime()
            && !(self.is_no_show
                && !self.has_features
                && (self.cannot_remove || self.take_act.is_empty())
                && self.has_include_type(BuffIncludeType::ReplaceExisting))
    }

    pub(super) fn retains_existing_timed_channel(&self) -> bool {
        self.status == BuffStatus::Channel
            && self.duration > 0
            && self.count == 0
            && !self.is_no_show
            && self.include_entries.is_empty()
            && self.stack_transition().is_none()
            && !self.blocks_status_id(self.status_id)
            && !self.blocks_type(self.effective_type_id())
    }

    pub(super) fn retains_existing_timed_hidden_marker(&self) -> bool {
        self.is_no_show
            && self.duration > 0
            && self.count == 0
            && !self.has_features
            && self.include_entries.is_empty()
            && self.stack_transition().is_none()
            && !self.blocks_status_id(self.status_id)
            && !self.blocks_type(self.effective_type_id())
    }

    pub(super) fn retains_existing_timed_hidden_counter(&self) -> bool {
        self.status == BuffStatus::Counter
            && self.is_no_show
            && self.duration > 0
            && self.count == 0
            && self.include_entries.is_empty()
            && self.stack_transition().is_none()
            && !self.blocks_status_id(self.status_id)
            && !self.blocks_type(self.effective_type_id())
    }

    pub(super) fn retains_existing_permanent_buff(&self) -> bool {
        // A self-excluding buff deletes its own copy on grant, so keeping would drop it.
        self.duration == 0
            && self.include_entries.is_empty()
            && self.stack_transition().is_none()
            && !self.blocks_status_id(self.status_id)
            && !self.blocks_type(self.effective_type_id())
    }

    pub(super) fn reserves_normal_uid_on_kept_reapply(&self) -> bool {
        (self.stacks_as_copies() && self.capped_separate_copy_limit().is_some())
            || self.retains_existing_permanent_buff()
            || self
                .features
                .iter()
                .any(|feature| feature.kind == Some(BuffActKind::HeatScaleDecrCounter))
    }

    pub(super) fn is_enhanced_passive_variant_of(&self, incoming: &Self) -> bool {
        self.id != incoming.id
            && self.duration == 0
            && incoming.duration == 0
            && self.effective_type_id() == incoming.effective_type_id()
            && self.features.len() > incoming.features.len()
            && incoming
                .features
                .iter()
                .all(|feature| self.features.contains(feature))
            && incoming.features.iter().any(|feature| {
                feature.kind == Some(BuffActKind::AddPassiveSkills)
                    && feature.arguments_supported
                    && feature.values.get(1..).is_some_and(|incoming_skills| {
                        incoming_skills.iter().any(|skill_id| {
                            self.features.iter().any(|resident| {
                                resident.kind == Some(BuffActKind::AddPassiveSkills)
                                    && resident.arguments_supported
                                    && resident.values.get(1..).is_some_and(|resident_skills| {
                                        resident_skills.contains(skill_id)
                                    })
                            })
                        })
                    })
            })
    }

    pub(super) fn replaces_existing_copy(&self) -> bool {
        !self.uses_stack_layer() && !self.uses_typed_count()
    }

    fn has_attr_feature(&self, attr_id: AttrId) -> bool {
        self.features.iter().any(|feature| {
            feature.kind == Some(BuffActKind::Attr)
                && matches!(feature.values.as_slice(), [_, value, ..] if *value == attr_id as i32)
        })
    }

    fn has_include_type(&self, include_type: BuffIncludeType) -> bool {
        self.include_entries
            .iter()
            .any(|(actual, _)| *actual == include_type.id())
    }
}

fn transaction_owns_marker(
    feature: &super::feature::ResolvedBuffFeature,
    event: Option<crate::engine::event::kind::EventKind>,
) -> bool {
    use crate::engine::{event::subscription::PublicationPhase, skill::buff_act::registry};

    let (Some(event), Some(act_id)) = (event, feature.values.first().copied()) else {
        return false;
    };
    registry::find(act_id, &feature.act_type).is_some_and(|definition| {
        definition.transaction.handler.is_some()
            && definition.transaction.wire_marker_events.contains(&event)
            && registry::runtime_publication(act_id, &feature.act_type, event)
                == PublicationPhase::AfterPublish
    })
}

fn mutates_max_hp(feature: &super::feature::ResolvedBuffFeature) -> bool {
    use crate::engine::{entity::attr::AttrId, skill::buff_act::registry::BuffActKind};

    match feature.kind {
        Some(BuffActKind::Attr | BuffActKind::EachChangeAttr) => {
            feature
                .values
                .get(1)
                .and_then(|value| AttrId::from_raw(*value))
                == Some(AttrId::Hp)
        }
        Some(BuffActKind::Rouge2AttrToRole) => true,
        _ => false,
    }
}

fn parse_exclude_type_ids(raw: &str) -> Vec<i32> {
    parse_exclude_values(raw, "2")
}

fn parse_exclude_status_ids(raw: &str) -> Vec<i32> {
    parse_exclude_values(raw, "1")
}

fn parse_exclude_values(raw: &str, expected_prefix: &str) -> Vec<i32> {
    raw.split('|')
        .filter_map(|entry| entry.trim().split_once('#'))
        .filter(|(prefix, _)| prefix.trim() == expected_prefix)
        .flat_map(|(_, values)| values.split(|ch| ch == ',' || ch as u32 == 0xff0c))
        .filter_map(|token| token.trim().parse::<i32>().ok())
        .filter(|id| *id > 0)
        .collect()
}

fn parse_attribute_deltas(game: &config::GameDB, features: &str) -> Vec<(AttrId, i32)> {
    features
        .split('|')
        .filter_map(|feature| {
            let values = feature
                .split('#')
                .filter_map(|value| value.trim().parse().ok())
                .collect::<Vec<i32>>();
            match values.as_slice() {
                [act_id, attr_id, value]
                    if game
                        .buff_act
                        .get(*act_id)
                        .and_then(|act| {
                            crate::engine::skill::buff_act::registry::kind(*act_id, &act.r#type)
                        })
                        == Some(BuffActKind::Attr) =>
                {
                    Some((AttrId::from_raw(*attr_id)?, *value))
                }
                [act_id, value]
                    if game
                        .buff_act
                        .get(*act_id)
                        .and_then(|act| {
                            crate::engine::skill::buff_act::registry::kind(*act_id, &act.r#type)
                        })
                        == Some(
                            crate::engine::skill::buff_act::registry::BuffActKind::RealHarmSkillEffectFix,
                        ) =>
                {
                    Some((AttrId::GenesisDmgBonus, *value))
                }
                _ => None,
            }
        })
        .collect()
}

fn parse_include_entries(raw: &str) -> Result<Vec<(i32, i32)>, ()> {
    if raw.trim().is_empty() || raw.trim() == "0" {
        return Ok(Vec::new());
    }
    let mut output = Vec::new();
    for entry in raw
        .split(['|', ',', ';', ' '])
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let mut parts = entry.split('#').map(str::trim);
        let include_type = parts.next().ok_or(())?.parse::<i32>().map_err(|_| ())?;
        if include_type <= 0 {
            return Err(());
        }
        let value = match parts.next() {
            Some(raw_value) if has_include_value(include_type) => {
                raw_value.parse::<i32>().map_err(|_| ())?
            }
            Some(_) => return Err(()),
            None => 0,
        };
        if parts.next().is_some() {
            return Err(());
        }
        output.push((include_type, value));
    }
    Ok(output)
}

fn has_include_value(include_type: i32) -> bool {
    matches!(include_type, 7 | 10 | 11 | 12 | 13 | 14 | 15 | 17)
}

fn initial_act_common_params(game: &config::GameDB, features: &str) -> String {
    features
        .split('|')
        .map(str::trim)
        .filter(|raw| !raw.is_empty())
        .filter_map(|raw| raw.split('#').next()?.trim().parse::<i32>().ok())
        .find_map(|act_id| {
            let act = game.buff_act.get(act_id)?;
            let params = crate::engine::skill::buff_act::registry::find(act_id, &act.r#type)?
                .state
                .lifecycle
                .initial_common_params?;
            Some(format!("{act_id}#{params}"))
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
