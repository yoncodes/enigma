use crate::engine::{
    entity::attr::AttrId,
    manager::buff::BuffStatus,
    skill::{
        action::SkillRateModifier,
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::{RuleReferences, output::RuleOp},
    },
};

pub(crate) struct Handler;

struct Args {
    self_buff_id: i32,
    self_buff_threshold: i32,
    target_status: BuffStatus,
    divisor: i32,
    max_count: i32,
    rate_delta: i32,
    attr: AttrId,
    attr_delta: i32,
}

fn parse_args(behavior: &ParsedBehavior) -> Option<Args> {
    let [
        self_buff_id,
        self_buff_threshold,
        target_status_id,
        divisor,
        max_count,
        rate_delta,
        attr_id,
        attr_delta,
    ] = behavior.args.as_slice()
    else {
        return None;
    };
    let target_status = BuffStatus::from_id(*target_status_id);
    let attr = AttrId::from_raw(*attr_id)?;
    if *self_buff_id <= 0
        || *self_buff_threshold <= 0
        || target_status == BuffStatus::Unknown
        || *divisor <= 0
        || *max_count <= 0
    {
        return None;
    }
    Some(Args {
        self_buff_id: *self_buff_id,
        self_buff_threshold: *self_buff_threshold,
        target_status,
        divisor: *divisor,
        max_count: *max_count,
        rate_delta: *rate_delta,
        attr,
        attr_delta: *attr_delta,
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

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        let mut refs = RuleReferences::default();
        if let Some(args) = parse_args(behavior) {
            refs.buffs.push(args.self_buff_id);
        }
        refs
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let args = parse_args(behavior)?;
        if context.active_skill_id == 0 || context.target_uid == 0 {
            return Some(Vec::new());
        }
        let self_amount = context
            .managers
            .buff
            .buff_id_or_type_amount(context.source_uid, args.self_buff_id);
        if self_amount < args.self_buff_threshold {
            return Some(Vec::new());
        }
        let distinct_types = context
            .managers
            .buff
            .status_category_type_count(&[context.target_uid], &[args.target_status]);
        let repeats = (distinct_types / args.divisor).clamp(0, args.max_count);
        if repeats <= 0 {
            return Some(Vec::new());
        }
        if args.rate_delta != 0 {
            context.modifiers.rates.push(SkillRateModifier::fixed(
                context.target_uid,
                behavior.spec.key.opcode,
                args.rate_delta.saturating_mul(repeats),
                true,
            ));
        }
        if args.attr_delta != 0 {
            context
                .modifiers
                .target_attack_attributes
                .entry(context.target_uid)
                .or_default()
                .push((args.attr, args.attr_delta.saturating_mul(repeats)));
        }
        Some(Vec::new())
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
            action::{SkillModifiers, SkillPhase},
            behavior::{classify::BehaviorKind, registry},
            target::{TargetContext, TargetPool},
        },
    };

    #[test]
    fn skill_rate_attr_by_target_buff_type_validates_key_args_and_refs() {
        crate::test_support::init_config();
        let def = registry::find_key(60337, "SkillRateAttrByTargetBuffType").unwrap();
        assert_eq!(def.kind, BehaviorKind::SkillRateAttrByTargetBuffType);
        assert_eq!(def.phase, SkillPhase::Immediate);

        let valid = ParsedBehavior::new(
            60337,
            "SkillRateAttrByTargetBuffType",
            vec![31110204, 2, 6, 1, 10, 600, 213, 20],
        );
        assert!(Handler::supports(&valid));
        assert_eq!(Handler::references(&valid).buffs, vec![31110204]);

        // Reject unknown status ID, unknown attr ID, non-positive threshold, wrong arity.
        assert!(!Handler::supports(&ParsedBehavior::new(
            60337,
            "SkillRateAttrByTargetBuffType",
            vec![31110204, 2, 999_999, 1, 10, 600, 213, 20],
        )));
        assert!(!Handler::supports(&ParsedBehavior::new(
            60337,
            "SkillRateAttrByTargetBuffType",
            vec![31110204, 2, 6, 1, 10, 600, 999_999, 20],
        )));
        assert!(!Handler::supports(&ParsedBehavior::new(
            60337,
            "SkillRateAttrByTargetBuffType",
            vec![31110204, 0, 6, 1, 10, 600, 213, 20],
        )));
        assert!(!Handler::supports(&ParsedBehavior::new(
            60337,
            "SkillRateAttrByTargetBuffType",
            vec![31110204, 2, 6, 1, 10, 600, 213],
        )));
    }

    #[test]
    fn skill_rate_attr_by_target_buff_type_scales_by_target_neg_status_types_when_threshold_met() {
        crate::test_support::init_config();
        let make_fight = |recast_stacks: i32| Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3111),
                    current_hp: Some(1000),
                    buffs: if recast_stacks > 0 {
                        vec![BuffInfo {
                            buff_id: Some(31110204),
                            uid: Some(100),
                            from_uid: Some(10),
                            layer: Some(recast_stacks),
                            ..Default::default()
                        }]
                    } else {
                        Vec::new()
                    },
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(1000),
                    buffs: vec![
                        // 3 distinct Neg Status types: Spotlight (31110141), Burn (4150001), Poison (31110143)
                        BuffInfo {
                            buff_id: Some(31110141),
                            uid: Some(201),
                            from_uid: Some(10),
                            duration: Some(1),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(4150001),
                            uid: Some(202),
                            from_uid: Some(10),
                            layer: Some(5),
                            ..Default::default()
                        },
                        BuffInfo {
                            buff_id: Some(31110143),
                            uid: Some(203),
                            from_uid: Some(10),
                            duration: Some(2),
                            ..Default::default()
                        },
                        // Duplicate Poison type should not double-count.
                        BuffInfo {
                            buff_id: Some(31110143),
                            uid: Some(204),
                            from_uid: Some(10),
                            duration: Some(2),
                            ..Default::default()
                        },
                        // Shield (type=7, includeTypes="6") must not count as Neg Status.
                        BuffInfo {
                            buff_id: Some(400931),
                            uid: Some(205),
                            from_uid: Some(-1),
                            duration: Some(2),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };

        let behavior = ParsedBehavior::new(
            60337,
            "SkillRateAttrByTargetBuffType",
            vec![31110204, 2, 6, 1, 2, 600, 213, 20],
        );

        // Below threshold (1 < 2): no modifiers emitted.
        let fight_below = make_fight(1);
        let managers_below = BattleManagers::seeded(&fight_below);
        let pool_below = TargetPool::from_fight(&fight_below);
        let mut modifiers = SkillModifiers::default();
        let mut determinism = RoundDeterminism::default();
        let mut target_context = TargetContext::default();
        Handler::emit_ops(
            BehaviorOpContext {
                modifiers: &mut modifiers,
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 311101914,
                managers: &managers_below,
                pool: &pool_below,
                determinism: &mut determinism,
                target: &mut target_context,
                event: None,
                transfer_count: 0,
            },
            &behavior,
        )
        .unwrap();
        assert!(modifiers.rates.is_empty());
        assert!(modifiers.target_attack_attributes.is_empty());

        // At threshold (2 >= 2): 3 distinct Neg Status types clamped to max_count=2 -> +1200 rate, +40 Penetration.
        let fight_met = make_fight(2);
        let managers_met = BattleManagers::seeded(&fight_met);
        let pool_met = TargetPool::from_fight(&fight_met);
        let mut modifiers = SkillModifiers::default();
        let mut determinism = RoundDeterminism::default();
        let mut target_context = TargetContext::default();
        Handler::emit_ops(
            BehaviorOpContext {
                modifiers: &mut modifiers,
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 311101914,
                managers: &managers_met,
                pool: &pool_met,
                determinism: &mut determinism,
                target: &mut target_context,
                event: None,
                transfer_count: 0,
            },
            &behavior,
        )
        .unwrap();
        assert_eq!(modifiers.rates.len(), 1);
        assert_eq!(modifiers.rates[0].target_uid, -1);
        assert_eq!(
            modifiers.rates[0].amount.resolve_for_damage(&managers_met),
            1200
        );
        assert_eq!(
            modifiers.target_attack_attributes.get(&-1),
            Some(&vec![(AttrId::Penetration, 40)])
        );
    }
}
