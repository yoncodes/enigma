use crate::engine::{
    manager::buff::{BuffCommand, BuffConsume, BuffSelector, DepletedBuff},
    skill::{
        behavior::{BehaviorOpContext, command_origin, registry::BehaviorHandler},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

use super::direct;

pub(crate) struct Handler;

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [
            buff_id,
            per_stack_chance,
            bonus_threshold,
            bonus_chance,
            consume_stacks,
            recast_skill_id
        ] if *buff_id > 0
            && *per_stack_chance > 0
            && *bonus_threshold >= 0
            && *bonus_chance >= 0
            && *consume_stacks > 0
            && *recast_skill_id > 0
    )
}

fn build_ops(
    context: &mut BehaviorOpContext<'_>,
    catalog: Option<&SkillEffectCatalog>,
    behavior: &ParsedBehavior,
    target_uid: i64,
) -> Option<Vec<RuleOp>> {
    let [
        buff_id,
        per_stack_chance,
        bonus_threshold,
        bonus_chance,
        consume_stacks,
        recast_skill_id,
    ] = behavior.args.as_slice()
    else {
        return None;
    };
    if !supports(behavior) {
        return None;
    }
    let origin = command_origin(behavior)?;
    let mut remaining = context
        .managers
        .buff
        .buff_id_or_type_amount(context.source_uid, *buff_id);
    let mut ops = Vec::new();
    while remaining >= *consume_stacks {
        let bonus = if remaining >= *bonus_threshold {
            *bonus_chance
        } else {
            0
        };
        let chance = remaining
            .saturating_mul(*per_stack_chance)
            .saturating_add(bonus);
        if chance <= 0 {
            break;
        }
        let triggers = chance >= 1000
            || context
                .determinism
                .lua_random_index(1000)
                .is_some_and(|roll| i32::try_from(roll).unwrap_or(1000) < chance);
        if !triggers {
            break;
        }
        ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(
            BuffConsume {
                origin,
                target_uid: context.source_uid,
                selector: BuffSelector::IdOrType(*buff_id),
                amount: *consume_stacks,
                depleted: DepletedBuff::Remove,
            },
        ))));
        ops.push(direct::cast(context, catalog, *recast_skill_id, target_uid));
        remaining -= *consume_stacks;
    }
    Some(ops)
}

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        supports(behavior)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        let mut refs = RuleReferences::default();
        if let [buff_id, _, _, _, _, recast_skill_id] = behavior.args.as_slice() {
            if *buff_id > 0 {
                refs.buffs.push(*buff_id);
            }
            if *recast_skill_id > 0 {
                refs.skills.push(*recast_skill_id);
            }
        }
        refs
    }

    fn emit_ops(
        mut context: BehaviorOpContext<'_>,
        behavior: &ParsedBehavior,
    ) -> Option<Vec<RuleOp>> {
        let target_uid = context.target_uid;
        build_ops(&mut context, None, behavior, target_uid)
    }

    fn emit_runtime_ops(
        mut context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        let target_uid = context.target_uid;
        build_ops(&mut context, Some(catalog), &slot.behavior, target_uid)
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillModifiers,
            target::{TargetContext, TargetPool},
        },
    };

    #[test]
    fn validates_and_extracts_references_for_60156() {
        let valid = ParsedBehavior::new(
            60156,
            "DirectUseSkillByBuff",
            vec![31110161, 100, 8, 400, 4, 31110192],
        );
        assert!(supports(&valid));
        let refs = Handler::references(&valid);
        assert_eq!(refs.buffs, vec![31110161]);
        assert_eq!(refs.skills, vec![31110192]);

        assert!(!supports(&ParsedBehavior::new(
            60156,
            "DirectUseSkillByBuff",
            vec![31110161, 100, 8, 400, 4],
        )));
        assert!(!supports(&ParsedBehavior::new(
            60156,
            "DirectUseSkillByBuff",
            vec![31110161, 0, 8, 400, 4, 31110192],
        )));
    }

    #[test]
    fn noire_p5_at_12_stacks_of_genius_idea_guarantees_at_least_two_recasts() {
        crate::test_support::init_config();
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(1001),
                        buff_id: Some(31110161),
                        from_uid: Some(10),
                        layer: Some(12),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(1000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let behavior = ParsedBehavior::new(
            60156,
            "DirectUseSkillByBuff",
            vec![31110161, 100, 8, 400, 4, 31110192],
        );
        let mut determinism = RoundDeterminism::with_seed(42);
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();

        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31110191,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();

        // At 12 stacks (1600 permille >= 1000) -> 8 stacks (1200 permille >= 1000) -> 4 stacks (400 permille),
        // at least 2 (Consume 4 + Skill 31110192) pairs must be emitted (and at most 3), each queued AfterCurrentAction.
        let definition =
            crate::engine::skill::behavior::registry::find_key(60156, "DirectUseSkillByBuff")
                .unwrap();
        assert_eq!(
            definition.phase,
            crate::engine::skill::action::SkillPhase::AfterDamage
        );
        let casts: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::Skill(invocation) => Some((invocation.plan.skill_id, invocation.start)),
                _ => None,
            })
            .collect();
        let consumes: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(consume))) => {
                    Some((consume.selector, consume.amount))
                }
                _ => None,
            })
            .collect();
        assert!(
            (2..=3).contains(&casts.len()),
            "expected 2..=3 recasts, got {casts:?}"
        );
        assert!(casts.iter().all(|&(skill_id, start)| {
            skill_id == 31110192
                && start == crate::engine::skill::action::SkillStart::AfterCurrentAction
        }));
        assert_eq!(consumes.len(), casts.len());
        assert!(consumes.iter().all(|&(selector, amount)| selector
            == BuffSelector::IdOrType(31110161)
            && amount == 4));
    }

    #[test]
    fn enforces_consume_stacks_minimum_for_noire_and_isolde_81800092() {
        crate::test_support::init_config();
        let run = |buff_id: i32, layers: i32, args: Vec<i32>| {
            let fight = Fight {
                attacker: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(10),
                        current_hp: Some(100),
                        buffs: if layers > 0 {
                            vec![BuffInfo {
                                uid: Some(1001),
                                buff_id: Some(buff_id),
                                from_uid: Some(10),
                                layer: Some(layers),
                                ..Default::default()
                            }]
                        } else {
                            Vec::new()
                        },
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let managers = BattleManagers::seeded(&fight);
            let pool = TargetPool::from_fight(&fight);
            let behavior = ParsedBehavior::new(60156, "DirectUseSkillByBuff", args);
            let mut determinism = RoundDeterminism::with_seed(7);
            let mut modifiers = SkillModifiers::default();
            let mut target = TargetContext::default();
            crate::engine::skill::behavior::rule_ops(
                BehaviorOpContext {
                    source_uid: 10,
                    source_team: 1,
                    target_uid: -1,
                    active_skill_id: 31110191,
                    transfer_count: 1,
                    event: None,
                    managers: &managers,
                    pool: &pool,
                    determinism: &mut determinism,
                    modifiers: &mut modifiers,
                    target: &mut target,
                },
                &behavior,
            )
            .unwrap()
        };

        // Noire P5 (consume=4): 3 stacks < 4 must not recast; 8 stacks guarantees at least 1 recast (1200 permille).
        assert!(run(31110161, 3, vec![31110161, 100, 8, 400, 4, 31110192]).is_empty());
        let at_threshold = run(31110161, 8, vec![31110161, 100, 8, 400, 4, 31110192]);
        assert!(
            at_threshold
                .iter()
                .filter(|op| matches!(op, RuleOp::Skill(_)))
                .count()
                >= 1
        );

        // Isolde 81800092 (60156#81800091#1000#1#0#2#30810174): "for every 2 excess stacks"
        assert!(run(81800091, 1, vec![81800091, 1000, 1, 0, 2, 30810174]).is_empty());
        let three_stacks = run(81800091, 3, vec![81800091, 1000, 1, 0, 2, 30810174]);
        assert_eq!(
            three_stacks
                .iter()
                .filter(|op| matches!(op, RuleOp::Skill(_)))
                .count(),
            1
        );
        let four_stacks = run(81800091, 4, vec![81800091, 1000, 1, 0, 2, 30810174]);
        assert_eq!(
            four_stacks
                .iter()
                .filter(|op| matches!(op, RuleOp::Skill(_)))
                .count(),
            2
        );
    }

    #[test]
    fn emits_no_recast_when_buff_is_absent() {
        crate::test_support::init_config();
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let behavior = ParsedBehavior::new(
            60156,
            "DirectUseSkillByBuff",
            vec![31110161, 100, 8, 400, 4, 31110192],
        );
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();

        let ops = crate::engine::skill::behavior::rule_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31110191,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior,
        )
        .unwrap();
        assert!(ops.is_empty());
    }
}
