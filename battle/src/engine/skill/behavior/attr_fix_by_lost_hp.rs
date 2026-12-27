#[cfg(test)]
use crate::engine::manager::BattleManagers;

use crate::engine::{
    entity::attr::AttrId,
    event::payload::BattleEvent,
    skill::{
        action::{SkillPhase, SkillRequest},
        behavior::{
            AttackModifierContext, BehaviorOpContext, classify::BehaviorKind,
            registry::BehaviorHandler,
        },
        effect::ParsedBehavior,
        rule::output::RuleOp,
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        matches!(
            behavior.args.as_slice(),
            [bucket_size, raw_attr, _per_bucket, max_buckets]
                if *bucket_size > 0
                    && AttrId::from_raw(*raw_attr).is_some()
                    && *max_buckets >= 0
        )
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        if let Some(BattleEvent::SkillAction(action)) = context.event
            && action.phase == SkillPhase::Immediate
            && action.source_uid == context.source_uid
            && context.active_skill_id != 0
        {
            let args: [i32; 4] = behavior.args.as_slice().try_into().ok()?;
            let (attribute, delta) = resolve_live_for_context(&context, behavior)?;
            return Some(vec![RuleOp::ApplyActionStartAttackAttribute {
                owner_skill_id: context.active_skill_id,
                args,
                action: SkillRequest {
                    source_uid: action.source_uid,
                    skill_id: action.skill_id,
                },
                attribute,
                delta,
            }]);
        }
        let (attr_id, delta) = resolve_for_context(&context, behavior)?;
        if context.active_skill_id != 0 && delta != 0 {
            context.modifiers.attack_attributes.push((attr_id, delta));
        }
        Some(Vec::new())
    }

    fn collect_attack_modifier(
        context: AttackModifierContext<'_>,
        behavior: &ParsedBehavior,
    ) -> bool {
        if let Ok(args) = <[i32; 4]>::try_from(behavior.args.as_slice())
            && context
                .operation
                .modifiers
                .applied_action_start_missing_hp
                .contains(&(context.owner_skill_id, args))
        {
            return true;
        }
        Self::emit_ops(context.operation, behavior).is_some()
    }
}

#[cfg(test)]
pub fn resolve(
    source_uid: i64,
    managers: &BattleManagers,
    behavior: &ParsedBehavior,
) -> Option<(AttrId, i32)> {
    let hp = managers.hp.get(source_uid);
    resolve_at(hp.current, hp.max, behavior)
}

fn resolve_live_for_context(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<(AttrId, i32)> {
    let hp = context.managers.hp.get(context.source_uid);
    let resolved = resolve_at(hp.current, hp.max, behavior)?;
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
        eprintln!(
            "missing-hp modifier skill={} source={} snapshot={}/{} origin=current attr={:?} delta={}",
            context.active_skill_id, context.source_uid, hp.current, hp.max, resolved.0, resolved.1,
        );
    }
    Some(resolved)
}

fn resolve_for_context(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<(AttrId, i32)> {
    let hp = context.managers.hp.get(context.source_uid);
    let action_start = (context.active_skill_id != 0)
        .then(|| {
            context
                .managers
                .hp
                .action_start(context.source_uid, context.active_skill_id)
        })
        .flatten();
    let snapshot = action_start.unwrap_or(hp);
    let resolved = resolve_at(snapshot.current, snapshot.max, behavior)?;
    if crate::engine::diagnostics::enabled(crate::engine::diagnostics::TraceArea::Damage) {
        eprintln!(
            "missing-hp modifier skill={} source={} snapshot={}/{} origin={} attr={:?} delta={}",
            context.active_skill_id,
            context.source_uid,
            snapshot.current,
            snapshot.max,
            if action_start.is_some() {
                "action-start"
            } else {
                "current"
            },
            resolved.0,
            resolved.1,
        );
    }
    Some(resolved)
}

fn resolve_at(current_hp: i32, max_hp: i32, behavior: &ParsedBehavior) -> Option<(AttrId, i32)> {
    if behavior.spec.kind != BehaviorKind::AttrFixByLoseHp {
        return None;
    }
    let [bucket_size, attr_id, per_bucket, max_buckets] = behavior.args.as_slice() else {
        return None;
    };
    if max_hp <= 0 || *bucket_size <= 0 {
        return None;
    }
    let missing = (max_hp - current_hp).max(0) * 1000 / max_hp;
    let buckets = (missing / *bucket_size).min((*max_buckets).max(0));
    Some((AttrId::from_raw(*attr_id)?, per_bucket * buckets))
}

#[cfg(test)]
mod tests {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use super::*;
    use crate::engine::{
        runtime::determinism::RoundDeterminism,
        skill::{
            action::{SkillActionEvent, SkillExecutionMode, SkillModifiers},
            target::{TargetContext, TargetPool},
        },
    };

    #[test]
    fn scales_by_missing_hp_buckets_and_caps() {
        let managers = BattleManagers::seeded(&Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });
        let behavior = ParsedBehavior::new(
            60033,
            "AttrFixByLoseHp",
            vec![100, AttrId::DmgBonus as i32, 75, 8],
        );

        assert_eq!(
            resolve(10, &managers, &behavior),
            Some((AttrId::DmgBonus, 600))
        );
    }

    #[test]
    fn skill_action_immediate_emits_live_hp_modifier_and_collect_skips_re_eval() {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(5_180),
                    attr: Some(HeroAttribute {
                        hp: Some(25_712),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        managers.hp.capture_action_start(10, 31200192);
        // Same-reaction HP loss pushes missing HP across 80% (4_921 / 25_712 = 80.86% missing).
        managers.hp.lose(10, 259, 30006, None).unwrap();

        let pool = TargetPool::from_fight(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();
        let behavior = ParsedBehavior::new(
            60033,
            "AttrFixByLoseHp",
            vec![100, AttrId::DmgBonus as i32, 75, 8],
        );
        let event = BattleEvent::SkillAction(SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: Default::default(),
            source_uid: 10,
            card_index: 0,
            skill_id: 31200192,
            target_uid: -1,
            target_uids: vec![-1],
            attacked_target_uids: Vec::new(),
            phase: SkillPhase::Immediate,
            skill_slot: 1,
            is_attack: true,
            rank: 1,
            skill_type: 1,
            effect_tag: 1,
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 0,
            kill_count: 0,
            crit_count: 0,
            guard_break_count: 0,
            additional_moxie: 0,
            extra_skill_kind: 0,
            mode: SkillExecutionMode::Active,
            teammate_injury_count: 0,
            teammate_injury_count_not_reset: 0,
            team_injury_count_round: 0,
            card_enchants: Vec::new(),
            buff_additions: Default::default(),
        });

        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 308801821,
                transfer_count: 0,
                event: Some(&event),
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();

        assert_eq!(
            ops,
            vec![RuleOp::ApplyActionStartAttackAttribute {
                owner_skill_id: 308801821,
                args: [100, 205, 75, 8],
                action: SkillRequest {
                    source_uid: 10,
                    skill_id: 31200192,
                },
                attribute: AttrId::DmgBonus,
                delta: 600,
            }]
        );

        // Subsequent SkillActionStart reaction loses more HP, but collect_attack_modifier must not
        // re-evaluate 308801821 once already recorded on the enclosing SkillModifiers.
        managers.hp.lose(10, 492, 30006, None).unwrap();
        modifiers
            .applied_action_start_missing_hp
            .push((308801821, [100, 205, 75, 8]));
        modifiers.attack_attributes.push((AttrId::DmgBonus, 600));

        assert!(Handler::collect_attack_modifier(
            AttackModifierContext {
                operation: BehaviorOpContext {
                    source_uid: 10,
                    source_team: 1,
                    target_uid: -1,
                    active_skill_id: 31200192,
                    transfer_count: 0,
                    event: None,
                    managers: &managers,
                    pool: &pool,
                    determinism: &mut determinism,
                    modifiers: &mut modifiers,
                    target: &mut target,
                },
                owner_skill_id: 308801821,
                targets_caster: false,
                conditions: &[],
            },
            &behavior,
        ));
        assert_eq!(modifiers.attack_attributes, vec![(AttrId::DmgBonus, 600)]);

        // Without prior SkillAction(Immediate) application, collect_attack_modifier falls back to
        // HpManager::action_start (5_180 / 25_712 = 79.85% missing -> 7 buckets = 525).
        let mut fallback_modifiers = SkillModifiers::default();
        assert!(Handler::collect_attack_modifier(
            AttackModifierContext {
                operation: BehaviorOpContext {
                    source_uid: 10,
                    source_team: 1,
                    target_uid: -1,
                    active_skill_id: 31200192,
                    transfer_count: 0,
                    event: None,
                    managers: &managers,
                    pool: &pool,
                    determinism: &mut determinism,
                    modifiers: &mut fallback_modifiers,
                    target: &mut target,
                },
                owner_skill_id: 30880181,
                targets_caster: false,
                conditions: &[],
            },
            &behavior,
        ));
        assert_eq!(
            fallback_modifiers.attack_attributes,
            vec![(AttrId::DmgBonus, 525)]
        );
    }
}
