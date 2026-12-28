use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    event::payload::BattleEvent,
    fight::versions::FightVersion,
    manager::{
        ex_point::{ExPointChange, ExPointCommand},
        field::FieldChangeKind,
        hp::HpState,
    },
    skill::{
        action::{
            ActionPayment, SkillExecutionMode, SkillInvocation, SkillRequest, SkillStart,
            SkillTarget,
        },
        behavior::{BehaviorOpContext, registry::DIRECT_USE_SKILL_KEY},
        condition::extra::{ExtraSkillKind, skill_kind_from_is_extra},
        cost,
        effect::{SkillEffectCatalog, SkillEffectSlot},
        rule::{CommandOrigin, RuleDomain, output::RuleOp},
        target::{
            TargetResolver,
            request::{ACTION_TARGET_CODE, SELECTED_TARGET_CODE},
        },
    },
};

const DIRECT_USE_SKILL_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::Behavior,
    key: DIRECT_USE_SKILL_KEY,
};

pub(super) fn aim(
    context: &BehaviorOpContext<'_>,
    slot: &SkillEffectSlot,
    catalog: &SkillEffectCatalog,
    skill_id: i32,
) -> i64 {
    let inherited = context.target_uid;
    let logic = catalog.logic_request(skill_id);
    if context.managers.fight_version() == FightVersion::V7
        && slot.target.code == ACTION_TARGET_CODE
        && slot.target.raw.is_empty()
        && logic.code == SELECTED_TARGET_CODE
        && logic.raw.is_empty()
        && catalog.is_attack(skill_id)
        && matches!(
            context.event,
            Some(BattleEvent::AllyAction(action))
                if action.is_attack && action.target_uid == inherited
        )
        && matches!(
            context.managers.hp.get(inherited),
            HpState {
                current: 0,
                max: 1..,
                ..
            }
        )
        && context
            .pool
            .team_type(inherited)
            .is_some_and(|team| team != context.source_team)
        && let Some(replacement) = TargetResolver::retarget_stale_explicit(
            context.source_uid,
            inherited,
            context.pool,
            context.managers,
        )
    {
        return replacement;
    }
    inherited
}

fn is_incoming_hit(context: &BehaviorOpContext<'_>) -> bool {
    matches!(
        context.event,
        Some(BattleEvent::Hit(hit)) if hit.target_uid == context.source_uid
    )
}

fn direct_ultimate_payment(
    context: &BehaviorOpContext<'_>,
    catalog: Option<&SkillEffectCatalog>,
    skill_id: i32,
) -> Option<ActionPayment> {
    let is_big_skill = catalog
        .map(|catalog| catalog.is_big_skill(skill_id))
        .unwrap_or_else(|| context.managers.catalog().skill_is_big(skill_id));
    if !is_big_skill || context.managers.catalog().skill_big_skill_point(skill_id) <= 0 {
        return None;
    }
    let caster = context.pool.entity(context.source_uid)?;
    let required = cost::moxie(context.managers, caster, skill_id);
    let spent = context
        .managers
        .ex_point
        .get(context.source_uid)
        .max(0)
        .min(required);
    (spent > 0).then(|| ActionPayment::ExPoint {
        cost: ExPointCommand::Spend(ExPointChange {
            origin: DIRECT_USE_SKILL_ORIGIN,
            source_uid: context.source_uid,
            target_uid: context.source_uid,
            delta: -spent,
            config_effect: 0,
            effect_type: EffectType::Expointchange as i32,
        }),
        composition: Vec::new(),
    })
}

pub(super) fn invocation(
    context: &BehaviorOpContext<'_>,
    catalog: Option<&SkillEffectCatalog>,
    skill_id: i32,
    target: i64,
) -> SkillInvocation {
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: context.source_uid,
        skill_id,
    }
    .into();
    invocation.target = SkillTarget::Explicit(target);
    invocation.mode = SkillExecutionMode::Active;
    invocation.frame_target = Some(target);
    let default_kind = if is_incoming_hit(context) {
        ExtraSkillKind::Riposte
    } else {
        ExtraSkillKind::ExtraAction
    };
    invocation.extra_skill_kind = context
        .managers
        .entity
        .skill_kind(context.source_uid, skill_id)
        .or_else(|| {
            catalog
                .map(|catalog| catalog.extra_kind(skill_id))
                .or_else(|| {
                    context
                        .pool
                        .try_catalog()
                        .and_then(|catalog| catalog.skill_extra_kind(skill_id))
                })
                .and_then(skill_kind_from_is_extra)
        })
        .or(Some(default_kind));
    invocation
}

pub(super) fn attach_direct_ultimate_payment(
    invocation: &mut SkillInvocation,
    context: &BehaviorOpContext<'_>,
    catalog: Option<&SkillEffectCatalog>,
    skill_id: i32,
) {
    invocation.action_payment = direct_ultimate_payment(context, catalog, skill_id);
}

pub(super) fn cast(
    context: &BehaviorOpContext<'_>,
    catalog: Option<&SkillEffectCatalog>,
    skill_id: i32,
    target: i64,
) -> RuleOp {
    let mut invocation = invocation(context, catalog, skill_id, target);
    let runs_immediately = match context.event {
        Some(BattleEvent::FieldChanged(change)) => change.kind == FieldChangeKind::Replacing,
        Some(BattleEvent::Hit(hit)) => hit.target_uid == context.source_uid,
        Some(BattleEvent::EntityTransformed { target_uid, .. }) => {
            *target_uid == context.source_uid
        }
        Some(BattleEvent::HpLost { target_uid, .. }) => *target_uid == context.source_uid,
        Some(BattleEvent::EntityDied(death)) => death.target_uid == context.source_uid,
        _ => false,
    };
    if !runs_immediately {
        invocation.start = SkillStart::AfterCurrentAction;
    }
    RuleOp::Skill(invocation)
}

pub(super) fn cast_direct_use_skill(
    context: &BehaviorOpContext<'_>,
    catalog: Option<&SkillEffectCatalog>,
    skill_id: i32,
    target: i64,
) -> RuleOp {
    let mut op = cast(context, catalog, skill_id, target);
    if let RuleOp::Skill(invocation) = &mut op {
        attach_direct_ultimate_payment(invocation, context, catalog, skill_id);
    }
    op
}
