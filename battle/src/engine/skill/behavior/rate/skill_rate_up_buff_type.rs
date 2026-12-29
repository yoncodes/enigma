use crate::engine::{
    manager::buff::BuffStatus,
    skill::{
        action::SkillRateModifier,
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::RuleOp,
    },
};

pub(crate) struct Handler;

struct Args {
    rate: i32,
    max_count: i32,
    statuses: Vec<BuffStatus>,
}

fn parse_args(behavior: &ParsedBehavior) -> Option<Args> {
    if (!behavior.raw_args.is_empty() && behavior.raw_args.len() != behavior.args.len())
        || behavior.args.len() < 3
    {
        return None;
    }
    let rate = behavior.args[0];
    let max_count = behavior.args[1];
    if rate <= 0 || max_count <= 0 {
        return None;
    }
    let mut statuses = Vec::with_capacity(behavior.args.len() - 2);
    for &raw_status in &behavior.args[2..] {
        let status = BuffStatus::from_id(raw_status);
        if status == BuffStatus::Unknown {
            return None;
        }
        statuses.push(status);
    }
    Some(Args {
        rate,
        max_count,
        statuses,
    })
}

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    parse_args(behavior).is_some()
}

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        supports(behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let args = parse_args(behavior)?;
        let target_uid = if context.target_uid != 0 && context.target_uid != context.source_uid {
            context.target_uid
        } else if context.target.hit_target_uid != 0 {
            context.target.hit_target_uid
        } else {
            context.target.runtime_target_uid
        };
        if context.active_skill_id == 0 || target_uid == 0 {
            return Some(Vec::new());
        }
        let distinct_types = context
            .managers
            .buff
            .status_category_type_count(&[target_uid], &args.statuses);
        let repeats = distinct_types.clamp(0, args.max_count);
        if repeats > 0 {
            context.modifiers.rates.push(SkillRateModifier::fixed(
                target_uid,
                behavior.spec.key.opcode,
                args.rate.saturating_mul(repeats),
                true,
            ));
        }
        Some(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillModifiers,
            behavior::registry::{BehaviorPhase, find_key},
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    fn init_config() {
        crate::test_support::init_config();
    }

    fn behavior(args: Vec<i32>, raw_args: Vec<&str>) -> ParsedBehavior {
        let mut parsed = ParsedBehavior::new(10012, "SkillRateUpBuffType", args);
        parsed.raw_args = raw_args.into_iter().map(str::to_owned).collect();
        parsed
    }

    #[test]
    fn registry_and_argument_validation_keep_exact_10012_grammar() {
        let definition =
            find_key(10012, "SkillRateUpBuffType").expect("10012 SkillRateUpBuffType registered");
        assert_eq!(definition.phase, BehaviorPhase::Immediate);
        assert!(definition.attack_modifier_only);
        assert!(definition.collect_attack_modifier.is_some());
        assert!(find_key(10012, "SkillRateUp").is_none());

        assert!(supports(&behavior(
            vec![750, 4, 2, 4, 6],
            vec!["750", "4", "2", "4", "6"],
        )));
        assert!(supports(&behavior(
            vec![10000, 6, 2, 4, 6],
            vec!["10000", "6", "2", "4", "6"],
        )));

        for invalid in [
            behavior(vec![], vec![]),
            behavior(vec![750, 4], vec!["750", "4"]),
            behavior(vec![0, 4, 2], vec!["0", "4", "2"]),
            behavior(vec![750, 0, 2], vec!["750", "0", "2"]),
            behavior(vec![750, 4, 99], vec!["750", "4", "99"]),
            behavior(vec![750, 4], vec!["750", "4", "2,4,6"]),
        ] {
            assert!(!supports(&invalid));
        }
    }

    #[test]
    fn scales_rate_by_distinct_target_buff_types_and_clamps_to_max_count() {
        init_config();
        let buff_info = |uid: i64, buff_id: i32| BuffInfo {
            uid: Some(uid),
            buff_id: Some(buff_id),
            duration: Some(2),
            ..Default::default()
        };
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    buffs: vec![
                        // Two buffs of the same type_id (2001: ATK Down, StatsDown=2)
                        buff_info(1, 710801),
                        buff_info(2, 710802),
                        // Distinct StatsDown type_id (2002: Reality DEF Down, StatsDown=2)
                        buff_info(3, 300401),
                        // Control (4): Daze (4010, typeId=4001)
                        buff_info(4, 4010),
                        // NegStatus (6): Spotlight (31110141)
                        buff_info(5, 31110141),
                        // Shield (7): excluded from #2#4#6
                        buff_info(6, 400931),
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut determinism = RoundDeterminism::default();

        // Cap at 4 -> 4 distinct types (710801+710802 deduplicate to 1, plus 300401, 4010, 31110141 = 4)
        let mut modifiers = SkillModifiers::default();
        let mut target_context = TargetContext::default();
        let parsed = behavior(vec![750, 4, 2, 4, 6], vec!["750", "4", "2", "4", "6"]);
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 30790131,
                target: &mut target_context,
                managers: &managers,
                pool: &pool,
                modifiers: &mut modifiers,
                determinism: &mut determinism,
                event: None,
                transfer_count: 0,
            },
            &parsed,
        )
        .expect("valid 10012 args");
        assert!(ops.is_empty());
        assert_eq!(modifiers.rates.len(), 1);
        assert_eq!(modifiers.rates[0].target_uid, -1);
        assert_eq!(modifiers.rates[0].opcode, 10012);
        assert_eq!(
            modifiers.rates[0].amount.resolve_for_damage(&managers),
            750 * 4
        );

        // Cap at 2 -> clamped to 2 * 1000 = 2000
        let mut capped_modifiers = SkillModifiers::default();
        let mut target_context = TargetContext::default();
        let capped = behavior(vec![1000, 2, 2, 4, 6], vec!["1000", "2", "2", "4", "6"]);
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 30790132,
                target: &mut target_context,
                managers: &managers,
                pool: &pool,
                modifiers: &mut capped_modifiers,
                determinism: &mut determinism,
                event: None,
                transfer_count: 0,
            },
            &capped,
        )
        .expect("valid 10012 capped args");
        assert_eq!(capped_modifiers.rates.len(), 1);
        assert_eq!(
            capped_modifiers.rates[0]
                .amount
                .resolve_for_damage(&managers),
            2000
        );

        // No matching statuses on clean defender -> no rate modifier pushed
        let mut empty_modifiers = SkillModifiers::default();
        let mut target_context = TargetContext::default();
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 30790131,
                target: &mut target_context,
                managers: &managers,
                pool: &pool,
                modifiers: &mut empty_modifiers,
                determinism: &mut determinism,
                event: None,
                transfer_count: 0,
            },
            &parsed,
        )
        .expect("valid 10012 zero-match");
        assert!(empty_modifiers.rates.is_empty());
    }

    #[test]
    fn active_target_attack_collection_applies_configured_30790131_and_116331260() {
        init_config();
        let catalog =
            crate::engine::skill::effect::SkillEffectCatalog::from_game_db(config::configs::get());
        let buff_info = |uid: i64, buff_id: i32| BuffInfo {
            uid: Some(uid),
            buff_id: Some(buff_id),
            duration: Some(2),
            ..Default::default()
        };
        let make_fight = |eureka: i32| Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1000),
                    power_infos: vec![sonettobuf::PowerInfo {
                        power_id: Some(1),
                        num: Some(eureka),
                        max: Some(6),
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
                    buffs: vec![
                        buff_info(1, 710801),
                        buff_info(2, 710802),
                        buff_info(3, 300401),
                        buff_info(4, 4010),
                        buff_info(5, 31110141),
                        buff_info(6, 400931),
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };

        let context = TargetContext {
            active_skill_id: 30790131,
            active_skill_source_uid: 10,
            hit_target_uid: -1,
            runtime_target_uid: -1,
            ..Default::default()
        };

        // 30790131 with Eureka 5 (< 6): condition1=180201#1#1#6 fails, no rate modifier
        let fight_low = make_fight(5);
        let managers_low = BattleManagers::seeded(&fight_low);
        let pool_low = TargetPool::from_fight(&fight_low);
        let mut modifiers_low = SkillModifiers::default();
        let mut determinism = RoundDeterminism::default();
        super::super::emit_active_target_attack_attributes(
            &mut modifiers_low,
            10,
            30790131,
            30790131,
            super::super::RateRuntime {
                effects: &catalog,
                managers: &managers_low,
                pool: &pool_low,
                context,
            },
            &mut determinism,
        );
        assert!(modifiers_low.rates.is_empty());

        // 30790131 with Eureka 6 (>= 6): 4 distinct debuff types -> +3000 targeting -1
        let fight_ready = make_fight(6);
        let managers_ready = BattleManagers::seeded(&fight_ready);
        let pool_ready = TargetPool::from_fight(&fight_ready);
        let mut modifiers_ready = SkillModifiers::default();
        super::super::emit_active_target_attack_attributes(
            &mut modifiers_ready,
            10,
            30790131,
            30790131,
            super::super::RateRuntime {
                effects: &catalog,
                managers: &managers_ready,
                pool: &pool_ready,
                context,
            },
            &mut determinism,
        );
        assert_eq!(modifiers_ready.rates.len(), 1);
        assert_eq!(modifiers_ready.rates[0].target_uid, -1);
        assert_eq!(modifiers_ready.rates[0].opcode, 10012);
        assert_eq!(
            modifiers_ready.rates[0]
                .amount
                .resolve_for_damage(&managers_ready),
            3000
        );

        // 116331260 (condition1=201, behavior1=10012#10000#6#2#4#6): 4 distinct types -> +40000 targeting -1
        let mut modifiers_boss = SkillModifiers::default();
        let boss_context = TargetContext {
            active_skill_id: 116331260,
            active_skill_source_uid: 10,
            hit_target_uid: -1,
            runtime_target_uid: -1,
            ..Default::default()
        };
        super::super::emit_active_target_attack_attributes(
            &mut modifiers_boss,
            10,
            116331260,
            116331260,
            super::super::RateRuntime {
                effects: &catalog,
                managers: &managers_ready,
                pool: &pool_ready,
                context: boss_context,
            },
            &mut determinism,
        );
        assert_eq!(modifiers_boss.rates.len(), 1);
        assert_eq!(modifiers_boss.rates[0].target_uid, -1);
        assert_eq!(modifiers_boss.rates[0].opcode, 10012);
        assert_eq!(
            modifiers_boss.rates[0]
                .amount
                .resolve_for_damage(&managers_ready),
            40000
        );
    }
}
