use super::*;
use crate::engine::fight::rules::Side;
use crate::engine::{
    fight::rules::is_side_uid,
    skill::{
        behavior::{classify::BehaviorKind, registry::OutputOwner},
        rule::route::ConditionDriver,
    },
};

#[derive(Clone, Copy)]
pub(super) struct SetupSelection<'a> {
    pub(super) stage: SetupStage,
    pub(super) priority: i32,
    pub(super) owner_uids: Option<&'a [i64]>,
    pub(super) excluded_owner_uids: &'a [i64],
}
use crate::engine::skill::{effect::slot::SkillEffectSlot, subscriber::SetupSubscriber};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::engine::runtime) enum SetupFrameContainer {
    #[default]
    Standalone,
    RoundPhase,
    OpeningRoundPhase,
    RoundStartSettlement,
    RoundStartSync,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::engine::runtime) enum DefenderRoundStartPart {
    BeforePowerClear,
    AfterPowerClear,
}

#[derive(Clone, Copy)]
pub(super) enum SetupSkillFilter<'a> {
    All,
    SideRoundStart(i32),
    DefenderRoundStart(DefenderRoundStartPart),
    ParentOnly,
    ExcludeParent,
    Select(&'a dyn Fn(&SetupSubscriber, &SkillEffectSlot) -> bool),
}

impl SetupSkillFilter<'_> {
    fn includes(self, subscriber: &SetupSubscriber, slot: &SkillEffectSlot) -> bool {
        match self {
            Self::All | Self::SideRoundStart(_) => true,
            Self::DefenderRoundStart(part) => {
                let after_power_clear = !is_side_uid(subscriber.owner_uid)
                    && crate::engine::skill::condition::registry::find_key(
                        subscriber.key.opcode,
                        subscriber.key.type_name,
                    )
                    .is_some_and(|definition| definition.defender_setup_after_power_clear);
                after_power_clear == (part == DefenderRoundStartPart::AfterPowerClear)
            }
            Self::ParentOnly | Self::ExcludeParent => {
                let setup_parent = crate::engine::skill::behavior::registry::find(&slot.behavior)
                    .is_some_and(|definition| {
                        definition.output_owner
                            == crate::engine::skill::behavior::registry::OutputOwner::SetupParent
                    });
                setup_parent == matches!(self, Self::ParentOnly)
            }
            Self::Select(includes) => includes(subscriber, slot),
        }
    }
}

impl SetupFrameContainer {
    pub(super) fn owns_entity_scope(
        self,
        registered_scope: Option<crate::engine::skill::condition::registry::SetupFrameScope>,
        owner_uid: i64,
    ) -> bool {
        matches!(
            self,
            Self::RoundPhase | Self::RoundStartSettlement | Self::RoundStartSync
        ) || is_side_uid(owner_uid)
            || registered_scope
                == Some(crate::engine::skill::condition::registry::SetupFrameScope::Side)
    }

    pub(super) fn roots_entity_scope(
        self,
        registered_scope: Option<crate::engine::skill::condition::registry::SetupFrameScope>,
        owner_uid: i64,
    ) -> bool {
        self == Self::OpeningRoundPhase && !self.owns_entity_scope(registered_scope, owner_uid)
    }
}

pub fn run_setup_stage(
    managers: &mut BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    determinism: &mut RoundDeterminism,
    context: TargetContext,
    stage: SetupStage,
    priority: i32,
) -> Result<DrainResult, DrainError> {
    run_skill_then_buff_act_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage,
            priority,
            owner_uids: None,
            excluded_owner_uids: &[],
        },
        false,
        SetupSkillFilter::All,
        true,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub fn run_setup_stage_for_owners(
    battle: BattleAccess<'_>,
    stage: SetupStage,
    priority: i32,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_owned_setup_stage(battle, stage, priority, owner_uids, SetupSkillFilter::All)
}

pub(in crate::engine::runtime) fn run_side_round_start_condition(
    battle: BattleAccess<'_>,
    team: i32,
    priority: i32,
    owner_uids: &[i64],
) -> Result<DrainResult, DrainError> {
    run_owned_setup_stage(
        battle,
        SetupStage::RoundStartCondition,
        priority,
        owner_uids,
        SetupSkillFilter::SideRoundStart(team),
    )
}

fn defender_round_interval_context(team: i32, context: TargetContext) -> TargetContext {
    if Side::Defender.is(team) {
        TargetContext {
            current_round: context
                .defender_start_round
                .unwrap_or_else(|| context.current_round.saturating_sub(1).max(0)),
            ..context
        }
    } else {
        context
    }
}

pub(in crate::engine::runtime) fn run_side_round_start_late(
    battle: BattleAccess<'_>,
    team: i32,
    owner_uids: &[i64],
    part: Option<DefenderRoundStartPart>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let interval_context = defender_round_interval_context(team, context);
    if part == Some(DefenderRoundStartPart::AfterPowerClear) {
        let mut state = SetupStageState::default();
        append_skill_setup_stages(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            &[
                (SetupStage::RoundStartLate, 0),
                (SetupStage::BuffSync, 0),
                (SetupStage::AfterRoundStart, 0),
            ],
            SetupScopeFilter {
                owner_uids: Some(owner_uids),
                excluded_owner_uids: &[],
                include_both_sides_opening: false,
                skill_filter: SetupSkillFilter::DefenderRoundStart(
                    DefenderRoundStartPart::AfterPowerClear,
                ),
            },
            SetupFrameContainer::Standalone,
            DefenderCardCleanupOwner::DeathAction,
            &mut state,
        )?;
        append_skill_setup_stages(
            BattleAccess::new(managers, pool, catalog, determinism, interval_context),
            &[(
                SetupStage::RoundStartLate,
                crate::engine::skill::rule::setup_priority::ROUND_START_INTERVAL,
            )],
            SetupScopeFilter {
                owner_uids: Some(owner_uids),
                excluded_owner_uids: &[],
                include_both_sides_opening: false,
                skill_filter: SetupSkillFilter::DefenderRoundStart(
                    DefenderRoundStartPart::AfterPowerClear,
                ),
            },
            SetupFrameContainer::Standalone,
            DefenderCardCleanupOwner::DeathAction,
            &mut state,
        )?;
        return Ok(state.result);
    }
    let mut result = run_skill_then_buff_act_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        SetupSelection {
            stage: SetupStage::RoundStartLate,
            priority: 0,
            owner_uids: Some(owner_uids),
            excluded_owner_uids: &[],
        },
        false,
        part.map_or(
            SetupSkillFilter::SideRoundStart(team),
            SetupSkillFilter::DefenderRoundStart,
        ),
        part != Some(DefenderRoundStartPart::AfterPowerClear),
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    let interval = run_skill_then_buff_act_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, interval_context),
        SetupSelection {
            stage: SetupStage::RoundStartLate,
            priority: crate::engine::skill::rule::setup_priority::ROUND_START_INTERVAL,
            owner_uids: Some(owner_uids),
            excluded_owner_uids: &[],
        },
        false,
        part.map_or(
            SetupSkillFilter::SideRoundStart(team),
            SetupSkillFilter::DefenderRoundStart,
        ),
        false,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )?;
    result.outcomes.extend(interval.outcomes);
    result.events.extend(interval.events);
    result.frames.extend(interval.frames);
    Ok(result)
}

fn run_owned_setup_stage(
    battle: BattleAccess<'_>,
    stage: SetupStage,
    priority: i32,
    owner_uids: &[i64],
    filter: SetupSkillFilter<'_>,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    run_skill_then_buff_act_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage,
            priority,
            owner_uids: Some(owner_uids),
            excluded_owner_uids: &[],
        },
        false,
        filter,
        true,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(crate) fn run_defender_array_sync(battle: BattleAccess<'_>) -> Result<DrainResult, DrainError> {
    run_skill_setup_stage_filtered(
        battle,
        SetupSelection {
            stage: SetupStage::DefenderArraySync,
            priority: 0,
            owner_uids: None,
            excluded_owner_uids: &[],
        },
        false,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(crate) fn run_opening_setup_stage_for_owners(
    battle: BattleAccess<'_>,
    stage: SetupStage,
    priority: i32,
    player_owner_uids: &[i64],
    includes: impl Fn(&SetupSubscriber) -> bool,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let select = |subscriber: &SetupSubscriber, _: &SkillEffectSlot| includes(subscriber);
    run_skill_then_buff_act_setup_stage_filtered(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage,
            priority,
            owner_uids: Some(player_owner_uids),
            excluded_owner_uids: &[],
        },
        true,
        SetupSkillFilter::Select(&select),
        true,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(crate) fn run_opening_setup_stages_for_owners(
    battle: BattleAccess<'_>,
    stages: &[(SetupStage, i32)],
    player_owner_uids: &[i64],
    includes: impl Fn(&SetupSubscriber) -> bool,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let select_side = |subscriber: &SetupSubscriber, _: &SkillEffectSlot| {
        is_side_uid(subscriber.owner_uid) && includes(subscriber)
    };
    let mut side_state = SetupStageState::default();
    append_skill_setup_stages(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        stages,
        SetupScopeFilter {
            owner_uids: Some(player_owner_uids),
            excluded_owner_uids: &[],
            include_both_sides_opening: true,
            skill_filter: SetupSkillFilter::Select(&select_side),
        },
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
        &mut side_state,
    )?;
    let select_entity = |subscriber: &SetupSubscriber, _: &SkillEffectSlot| {
        !is_side_uid(subscriber.owner_uid) && includes(subscriber)
    };
    let mut entity_state = SetupStageState::default();
    append_skill_setup_stages(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        stages,
        SetupScopeFilter {
            owner_uids: Some(player_owner_uids),
            excluded_owner_uids: &[],
            include_both_sides_opening: true,
            skill_filter: SetupSkillFilter::Select(&select_entity),
        },
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
        &mut entity_state,
    )?;
    for &(stage, priority) in stages {
        let (buff_stage, buff_owners) = if stage == SetupStage::OpeningRoundStart {
            (SetupStage::RoundStart, None)
        } else {
            (stage, Some(player_owner_uids))
        };
        append_buff_act_setup_stage(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupSelection {
                stage: buff_stage,
                priority,
                owner_uids: buff_owners,
                excluded_owner_uids: &[],
            },
            DefenderCardCleanupOwner::DeathAction,
            &mut entity_state,
        )?;
    }
    let mut combined = side_state.result;
    combined.outcomes.extend(entity_state.result.outcomes);
    combined.events.extend(entity_state.result.events);
    combined.frames.extend(entity_state.result.frames);
    Ok(combined)
}

#[derive(Default)]
struct SetupStageState {
    result: DrainResult,
    side_paths: Vec<(SetupSide, FramePath)>,
}

impl SetupStageState {
    fn append(&mut self, next: DrainResult) {
        self.result.outcomes.extend(next.outcomes);
        self.result.events.extend(next.events);
        self.result.frames = next.frames;
    }
}

const AFTER_ROUND_START: SetupSelection<'static> = SetupSelection {
    stage: SetupStage::AfterRoundStart,
    priority: 0,
    owner_uids: None,
    excluded_owner_uids: &[],
};

pub(crate) fn run_after_round_start_before_deal(
    battle: BattleAccess<'_>,
) -> Result<DrainResult, DrainError> {
    if battle.managers.fight_version() != crate::engine::fight::versions::FightVersion::V7 {
        return run_skill_then_buff_act_setup_stage_filtered(
            battle,
            AFTER_ROUND_START,
            false,
            SetupSkillFilter::All,
            true,
            SetupFrameContainer::Standalone,
            DefenderCardCleanupOwner::DeathAction,
        );
    }
    let defender_action_owners = battle.pool.defender_action_owner_uids(&battle.managers.hp);
    let filter_fn = |subscriber: &SetupSubscriber, slot: &SkillEffectSlot| {
        !(defender_action_owners.contains(&subscriber.owner_uid)
            && crate::engine::skill::condition::registry::find_key(
                subscriber.key.opcode,
                subscriber.key.type_name,
            )
            .is_some_and(|definition| definition.defender_setup_after_power_clear))
            && before_round_start_card(subscriber, slot)
    };
    run_skill_then_buff_act_setup_stage_filtered(
        battle,
        AFTER_ROUND_START,
        false,
        SetupSkillFilter::Select(&filter_fn),
        true,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
    )
}

pub(super) fn run_after_round_start_at(
    battle: BattleAccess<'_>,
    result: DrainResult,
    root: &FramePath,
) -> Result<DrainResult, DrainError> {
    let mut state = SetupStageState {
        result,
        side_paths: vec![(SetupSide::Attacker, root.clone())],
    };
    append_skill_setup_stage(
        battle,
        AFTER_ROUND_START,
        false,
        SetupSkillFilter::Select(&in_round_start_card),
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
        &mut state,
    )?;
    Ok(state.result)
}

pub(super) fn run_card_setup_at(
    battle: BattleAccess<'_>,
    result: DrainResult,
    root: &FramePath,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let selection = SetupSelection {
        stage: SetupStage::CardSetup,
        priority: 0,
        owner_uids: None,
        excluded_owner_uids: &[],
    };
    let mut state = SetupStageState {
        result,
        side_paths: vec![(SetupSide::Attacker, root.clone())],
    };
    append_skill_setup_stage(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        selection,
        false,
        SetupSkillFilter::All,
        SetupFrameContainer::Standalone,
        DefenderCardCleanupOwner::DeathAction,
        &mut state,
    )?;
    append_buff_act_setup_stage(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        selection,
        DefenderCardCleanupOwner::DeathAction,
        &mut state,
    )?;
    Ok(state.result)
}

fn in_round_start_card(subscriber: &SetupSubscriber, slot: &SkillEffectSlot) -> bool {
    crate::engine::skill::condition::registry::find_key(
        subscriber.key.opcode,
        subscriber.key.type_name,
    )
    .is_some_and(|definition| definition.runs_after_card_reactions(&slot.behavior.spec.key))
}

fn before_round_start_card(subscriber: &SetupSubscriber, slot: &SkillEffectSlot) -> bool {
    !in_round_start_card(subscriber, slot)
}

pub(super) fn run_skill_then_buff_act_setup_stage_filtered(
    battle: BattleAccess<'_>,
    selection: SetupSelection<'_>,

    include_both_sides_opening: bool,
    skill_filter: SetupSkillFilter<'_>,
    include_buff_acts: bool,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let SetupSelection {
        stage,
        priority,
        owner_uids,
        excluded_owner_uids,
    } = selection;
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut state = SetupStageState::default();
    append_skill_setup_stage(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage,
            priority,
            owner_uids,
            excluded_owner_uids,
        },
        include_both_sides_opening,
        skill_filter,
        frame_container,
        cleanup_owner,
        &mut state,
    )?;
    if include_buff_acts {
        append_buff_act_setup_stage(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage: if stage == SetupStage::OpeningRoundStart {
                    SetupStage::RoundStart
                } else {
                    stage
                },
                priority,
                owner_uids,
                excluded_owner_uids,
            },
            cleanup_owner,
            &mut state,
        )?;
    }
    Ok(state.result)
}

pub(super) fn run_combined_skill_then_buff_act_setup_stages(
    battle: BattleAccess<'_>,
    stages: &[(SetupStage, i32)],
    owner_uids: Option<&[i64]>,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut state = SetupStageState::default();
    append_skill_setup_stages(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        stages,
        SetupScopeFilter {
            owner_uids,
            excluded_owner_uids: &[],
            include_both_sides_opening: false,
            skill_filter: SetupSkillFilter::All,
        },
        frame_container,
        cleanup_owner,
        &mut state,
    )?;
    for &(stage, priority) in stages {
        append_buff_act_setup_stage(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            SetupSelection {
                stage,
                priority,
                owner_uids,
                excluded_owner_uids: &[],
            },
            cleanup_owner,
            &mut state,
        )?;
    }
    Ok(state.result)
}

pub(super) fn run_skill_setup_stage_filtered(
    battle: BattleAccess<'_>,
    selection: SetupSelection<'_>,

    include_both_sides_opening: bool,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
) -> Result<DrainResult, DrainError> {
    let SetupSelection {
        stage,
        priority,
        owner_uids,
        excluded_owner_uids,
    } = selection;
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut state = SetupStageState::default();
    append_skill_setup_stage(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage,
            priority,
            owner_uids,
            excluded_owner_uids,
        },
        include_both_sides_opening,
        SetupSkillFilter::All,
        frame_container,
        cleanup_owner,
        &mut state,
    )?;
    Ok(state.result)
}

pub(super) fn run_buff_act_setup_stage_filtered(
    battle: BattleAccess<'_>,
    selection: SetupSelection<'_>,
) -> Result<DrainResult, DrainError> {
    let SetupSelection {
        stage,
        priority,
        owner_uids,
        excluded_owner_uids,
    } = selection;
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let mut state = SetupStageState::default();
    append_buff_act_setup_stage(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        crate::engine::runtime::drain::entry::setup::SetupSelection {
            stage,
            priority,
            owner_uids,
            excluded_owner_uids,
        },
        DefenderCardCleanupOwner::DeathAction,
        &mut state,
    )?;
    Ok(state.result)
}

struct SetupScopeFilter<'a> {
    owner_uids: Option<&'a [i64]>,
    excluded_owner_uids: &'a [i64],
    include_both_sides_opening: bool,
    skill_filter: SetupSkillFilter<'a>,
}

fn append_skill_setup_stage(
    battle: BattleAccess<'_>,
    selection: SetupSelection<'_>,
    include_both_sides_opening: bool,
    skill_filter: SetupSkillFilter<'_>,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
    state: &mut SetupStageState,
) -> Result<(), DrainError> {
    append_skill_setup_stages(
        battle,
        &[(selection.stage, selection.priority)],
        SetupScopeFilter {
            owner_uids: selection.owner_uids,
            excluded_owner_uids: selection.excluded_owner_uids,
            include_both_sides_opening,
            skill_filter,
        },
        frame_container,
        cleanup_owner,
        state,
    )
}

fn append_skill_setup_stages(
    battle: BattleAccess<'_>,
    stages: &[(SetupStage, i32)],
    scope: SetupScopeFilter<'_>,
    frame_container: SetupFrameContainer,
    cleanup_owner: DefenderCardCleanupOwner,
    state: &mut SetupStageState,
) -> Result<(), DrainError> {
    let Some(&(stage, priority)) = stages.first() else {
        return Ok(());
    };
    let SetupScopeFilter {
        owner_uids,
        excluded_owner_uids,
        include_both_sides_opening,
        skill_filter,
    } = scope;
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let context = context_for_setup_stage(context, stage);
    let trigger = FrameTrigger::Setup { stage, priority };
    let current_pool = pool.runtime_view(managers);
    let round_start_team = match skill_filter {
        SetupSkillFilter::SideRoundStart(team) => Some(team),
        SetupSkillFilter::DefenderRoundStart(_) => Some(Side::Defender.team_type()),
        _ => None,
    };
    let subscribers = dispatcher::dispatch_compiled_setup_stages(
        &current_pool,
        managers,
        catalog,
        stages,
        round_start_team,
    )?;
    let subscribers = subscribers.into_iter().filter(|(subscriber, _)| {
        let slot = catalog
            .get(subscriber.skill_id)
            .and_then(|effect| effect.slots.get(subscriber.slot_index));
        let schedule_uid = subscriber
            .enemy_array_side_uid
            .unwrap_or(subscriber.owner_uid);
        let scheduled_owner = owner_uids.is_none_or(|uids| uids.contains(&schedule_uid));
        !excluded_owner_uids.contains(&subscriber.owner_uid)
            && (scheduled_owner
                || (include_both_sides_opening
                    && crate::engine::skill::condition::registry::opening_owner_eligibility(
                        subscriber.key.opcode,
                        subscriber.key.type_name,
                    )
                    .is_some_and(|eligibility| {
                        slot.is_some_and(|slot| eligibility.includes_defender(slot))
                    })))
            && slot.is_some_and(|slot| skill_filter.includes(subscriber, slot))
    });
    let subscribers = subscribers.collect::<Vec<_>>();
    let mut frames = std::mem::take(&mut state.result.frames);
    let side_paths = &mut state.side_paths;
    let mut owner_paths = Vec::<(SetupSide, i64, FramePath)>::new();
    let mut skill_frame_groups = std::collections::HashMap::new();
    let mut queue = VecDeque::new();
    for (subscriber, op) in subscribers {
        let side = if current_pool.source_is_attacker(subscriber.owner_uid) {
            SetupSide::Attacker
        } else {
            SetupSide::Defender
        };
        let registered_scope = crate::engine::skill::condition::registry::find_key(
            subscriber.key.opcode,
            subscriber.key.type_name,
        )
        .map(|definition| definition.setup_frame_scope);
        let direct_battle_rule = is_side_uid(subscriber.owner_uid)
            && managers
                .battle_rule
                .owns_skill(subscriber.owner_uid, subscriber.skill_id)
            && ((frame_container == SetupFrameContainer::RoundStartSettlement
                && subscriber.stage == SetupStage::RoundStart
                && catalog
                    .get(subscriber.skill_id)
                    .is_some_and(|effect| effect.slots.iter().all(is_round_start_grant)))
                || (frame_container == SetupFrameContainer::RoundStartSync
                    && subscriber.stage == SetupStage::RoundStartLate));
        let owner_path = if direct_battle_rule {
            None
        } else if frame_container.roots_entity_scope(registered_scope, subscriber.owner_uid) {
            Some(
                match owner_paths.iter().find(|(known_side, uid, _)| {
                    *known_side == side && *uid == subscriber.owner_uid
                }) {
                    Some((_, _, path)) => path.clone(),
                    None => {
                        let path = push_root(
                            &mut frames,
                            FrameOwner::SetupEntity {
                                owner_uid: subscriber.owner_uid,
                            },
                            trigger.clone(),
                        );
                        owner_paths.push((side, subscriber.owner_uid, path.clone()));
                        path
                    }
                },
            )
        } else {
            let side_path = match side_paths.iter().find(|(known, _)| *known == side) {
                Some((_, path)) => path.clone(),
                None => {
                    let path = push_root(&mut frames, FrameOwner::SetupSide(side), trigger.clone());
                    side_paths.push((side, path.clone()));
                    path
                }
            };
            if frame_container.owns_entity_scope(registered_scope, subscriber.owner_uid) {
                Some(side_path)
            } else {
                Some(
                    match owner_paths.iter().find(|(known_side, uid, _)| {
                        *known_side == side && *uid == subscriber.owner_uid
                    }) {
                        Some((_, _, path)) => path.clone(),
                        None => {
                            let path = push_child(
                                &mut frames,
                                &side_path,
                                FrameOwner::SetupEntity {
                                    owner_uid: subscriber.owner_uid,
                                },
                                trigger.clone(),
                            );
                            owner_paths.push((side, subscriber.owner_uid, path.clone()));
                            path
                        }
                    },
                )
            }
        };
        let skill_instance = (
            subscriber.owner_uid,
            subscriber.skill_id,
            subscriber.occurrence,
        );
        let owner = FrameOwner::Skill {
            source_uid: subscriber.owner_uid,
            skill_id: subscriber.skill_id,
            card_index: 0,
            target_uid: Some(subscriber.owner_uid),
        };
        let frame_group =
            Rc::clone(skill_frame_groups.entry(skill_instance).or_insert_with(|| {
                let path = direct_battle_rule.then(|| {
                    side_paths.clear();
                    push_root(&mut frames, owner.clone(), trigger.clone())
                });
                Rc::new(RefCell::new(path))
            }));
        queue.push_back(QueuedOp {
            op,
            trigger: SkillOpTrigger::Setup {
                stage: subscriber.stage,
                priority: subscriber.priority,
            },
            skill_execution: None,
            frame_path: None,
            parent_path: owner_path,
            frame_group: Some(frame_group),
            independent_parent_group: None,
            frame_owner: Some(owner),
            subscriber: None,
            caster_frame: None,
        });
    }
    let stage_result = drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        cleanup_owner,
    )?;
    state.append(stage_result);
    Ok(())
}

fn is_round_start_grant(slot: &SkillEffectSlot) -> bool {
    crate::engine::skill::behavior::registry::find(&slot.behavior).is_some_and(|definition| {
        definition.kind == BehaviorKind::AddBuff && definition.output_owner == OutputOwner::Skill
    }) && slot.compiled_route.as_ref().is_ok_and(|route| {
        route.branches.iter().all(|branch| {
            matches!(branch.driver, Some(ConditionDriver::Setup(setup))
                if setup.stage == SetupStage::RoundStart && setup.priority == 1)
        })
    }) && slot
        .compiled_subscriptions()
        .is_ok_and(|subscriptions| subscriptions.is_empty())
}

fn append_buff_act_setup_stage(
    battle: BattleAccess<'_>,
    selection: SetupSelection<'_>,

    cleanup_owner: DefenderCardCleanupOwner,
    state: &mut SetupStageState,
) -> Result<(), DrainError> {
    let SetupSelection {
        stage,
        priority,
        owner_uids,
        excluded_owner_uids,
    } = selection;
    let BattleAccess {
        managers,
        pool,
        catalog,
        determinism,
        context,
    } = battle;
    let context = context_for_setup_stage(context, stage);
    let trigger = FrameTrigger::Setup { stage, priority };
    let mut frames = std::mem::take(&mut state.result.frames);
    let side_paths = &mut state.side_paths;
    let mut queue = VecDeque::new();
    let setup_subscribers = dispatcher::dispatch_buff_act_setup(
        pool,
        managers,
        catalog,
        stage,
        priority,
        context.defender_start_round,
    );
    let setup_subscribers = setup_subscribers
        .into_iter()
        .filter(|(subscriber, _)| {
            !excluded_owner_uids.contains(&subscriber.feature.owner_uid)
                && owner_uids.is_none_or(|uids| uids.contains(&subscriber.feature.owner_uid))
        })
        .map(|(subscriber, ops)| {
            let definition = required_buff_act_definition(
                Some(subscriber.key.opcode),
                subscriber.key.type_name,
            )?;
            Ok((subscriber, ops, definition))
        })
        .collect::<Result<Vec<_>, DrainError>>()?;
    let mut setup_subscribers = setup_subscribers;
    setup_subscribers.sort_by_key(|(_, _, definition)| {
        let (scope, order) = definition.setup_frame(stage, priority);
        (
            matches!(
                scope,
                crate::engine::skill::buff_act::registry::SetupFrameScope::IndependentStep
            ),
            order,
        )
    });
    for (subscriber, ops, definition) in setup_subscribers {
        let ops = ops.ok_or(DrainError::MissingBuffActOp(subscriber.key.opcode))?;
        let feature = subscriber.feature;
        let buff_act_path = match definition.setup_frame(stage, priority).0 {
            crate::engine::skill::buff_act::registry::SetupFrameScope::IndependentStep => {
                push_root(
                    &mut frames,
                    FrameOwner::SetupBuffAct {
                        owner_uid: feature.owner_uid,
                        buff_id: feature.buff_id,
                        key: subscriber.key,
                    },
                    trigger.clone(),
                )
            }
            crate::engine::skill::buff_act::registry::SetupFrameScope::RootSubscriberFrame => {
                push_root(
                    &mut frames,
                    FrameOwner::BuffAct {
                        owner_uid: feature.owner_uid,
                        source_uid: feature.source_uid,
                        buff_uid: feature.buff_uid,
                        buff_id: feature.buff_id,
                        key: subscriber.key,
                    },
                    trigger.clone(),
                )
            }
            scope => {
                let side = if pool.source_is_attacker(feature.owner_uid) {
                    SetupSide::Attacker
                } else {
                    SetupSide::Defender
                };
                let side_path = match side_paths.iter().find(|(known, _)| *known == side) {
                    Some((_, path)) => path.clone(),
                    None => {
                        let path =
                            push_root(&mut frames, FrameOwner::SetupSide(side), trigger.clone());
                        side_paths.push((side, path.clone()));
                        path
                    }
                };
                match scope {
                    crate::engine::skill::buff_act::registry::SetupFrameScope::RootMechanicFrame => {
                        push_root(&mut frames, FrameOwner::SetupMechanic, trigger.clone())
                    }
                    crate::engine::skill::buff_act::registry::SetupFrameScope::SideSubscriberFrame => {
                        push_child(
                            &mut frames,
                            &side_path,
                            FrameOwner::BuffAct {
                                owner_uid: feature.owner_uid,
                                source_uid: feature.source_uid,
                                buff_uid: feature.buff_uid,
                                buff_id: feature.buff_id,
                                key: subscriber.key,
                            },
                            trigger.clone(),
                        )
                    }
                    crate::engine::skill::buff_act::registry::SetupFrameScope::MechanicFrame => {
                        push_child(
                            &mut frames,
                            &side_path,
                            FrameOwner::SetupMechanic,
                            trigger.clone(),
                        )
                    }
                    crate::engine::skill::buff_act::registry::SetupFrameScope::SubscriberFrame => {
                        let owner_path = push_child(
                            &mut frames,
                            &side_path,
                            FrameOwner::SetupEntity {
                                owner_uid: feature.owner_uid,
                            },
                            trigger.clone(),
                        );
                        push_child(
                            &mut frames,
                            &owner_path,
                            FrameOwner::BuffAct {
                                owner_uid: feature.owner_uid,
                                source_uid: feature.source_uid,
                                buff_uid: feature.buff_uid,
                                buff_id: feature.buff_id,
                                key: subscriber.key,
                            },
                            trigger.clone(),
                        )
                    }
                    crate::engine::skill::buff_act::registry::SetupFrameScope::IndependentStep
                    | crate::engine::skill::buff_act::registry::SetupFrameScope::RootSubscriberFrame => {
                        unreachable!("root setup routes use a root frame")
                    }
                }
            }
        };
        for op in ops {
            let (frame_path, parent_path) = match op {
                RuleOp::Skill(_) => (None, Some(buff_act_path.clone())),
                _ => (Some(buff_act_path.clone()), None),
            };
            queue.push_back(QueuedOp {
                op,
                trigger: SkillOpTrigger::Setup { stage, priority },
                skill_execution: None,
                frame_path,
                parent_path,
                frame_group: None,
                independent_parent_group: None,
                frame_owner: None,
                subscriber: None,
                caster_frame: None,
            });
        }
    }
    let buff_act_result = drain_queue(
        BattleAccess::new(managers, pool, catalog, determinism, context),
        &mut queue,
        frames,
        cleanup_owner,
    )?;
    state.append(buff_act_result);
    Ok(())
}

pub(super) fn context_for_setup_stage(
    mut context: TargetContext,
    stage: SetupStage,
) -> TargetContext {
    if stage == SetupStage::RoundTransitionStart {
        context.current_round = context.current_round.saturating_sub(1).max(0);
    }
    context
}
