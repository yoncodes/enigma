use crate::engine::{
    damage::{DamageFormulaInput, calculate_genesis, scale_permille},
    fight::versions::FightVersion,
    manager::hp::{
        DamageEffectKind, HpCommand, HpDamage, HpLoss, HurtDamageFromType, HurtInfoData,
    },
    skill::{
        behavior::{BehaviorOpContext, command_origin, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
        target::{TargetContext, TargetRequest, TargetResolver, is_mapped_target_code},
    },
};
use sonettobuf::effect_type_enum::EffectType;

use super::origin::{OriginRuntime, genesis_multiplier};

pub(crate) struct Handler;

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 5
        && matches!(
            behavior.args.as_slice(),
            [
                min_hp_permille,
                lose_rate_permille,
                ally_target_code,
                genesis_rate_permille,
                damage_target_code
            ] if (0..=1_000).contains(min_hp_permille)
                && *lose_rate_permille > 0
                && *genesis_rate_permille >= 0
                && is_mapped_target_code(*ally_target_code)
                && is_mapped_target_code(*damage_target_code)
        )
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let [
            min_hp_permille,
            lose_rate_permille,
            ally_target_code,
            genesis_rate_permille,
            damage_target_code,
        ] = behavior.args.as_slice()
        else {
            return None;
        };
        let origin = command_origin(behavior)?;
        let source_uid = context.source_uid;
        let managers = context.managers;
        let pool = context.pool;
        let resolved_context = TargetContext {
            logic_target: 0,
            ..*context.target
        };

        let ally_targets = TargetResolver::resolve(
            &TargetRequest {
                code: *ally_target_code,
                raw: Vec::new(),
            },
            context.active_skill_id,
            source_uid,
            pool,
            context.determinism,
            Some(managers),
            resolved_context,
        );

        let mut ops = Vec::new();
        let mut combined_max_hp: i128 = 0;

        for ally_uid in ally_targets {
            let hp = managers.hp.get(ally_uid);
            if hp.current <= 0 || hp.max <= 0 {
                continue;
            }
            combined_max_hp += i128::from(hp.max);
            if i64::from(hp.current) * 1_000 < i64::from(hp.max) * i64::from(*min_hp_permille) {
                continue;
            }
            let floor = scale_permille(hp.max, managers.buff.lost_life_floor_permille(ally_uid));
            let requested = scale_permille(hp.max, *lose_rate_permille);
            let amount = requested.min((hp.current - floor).max(0));
            if amount <= 0 {
                continue;
            }
            ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(
                HpLoss {
                    origin,
                    source_uid,
                    target_uid: ally_uid,
                    amount,
                    config_effect: behavior.config_effect,
                    hurt: Some(HurtInfoData {
                        from_uid: source_uid,
                        is_crit: false,
                        career_restraint: false,
                        reduce_hp: 0,
                        effect_id: context.active_skill_id,
                        skill_id: context.target.active_skill_id,
                        damage_from: HurtDamageFromType::SkillEffect,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type: 0,
                        display_amount: None,
                    }),
                },
            ))));
        }

        if combined_max_hp <= 0 || *genesis_rate_permille <= 0 {
            return Some(ops);
        }

        let damage_targets = TargetResolver::resolve(
            &TargetRequest {
                code: *damage_target_code,
                raw: Vec::new(),
            },
            context.active_skill_id,
            source_uid,
            pool,
            context.determinism,
            Some(managers),
            resolved_context,
        );

        let basis = combined_max_hp.clamp(0, i128::from(i32::MAX)) as i32;
        let (input_basis, input_rate) = if managers.fight_version() == FightVersion::V7 {
            (scale_permille(basis, *genesis_rate_permille), 1_000)
        } else {
            (basis, *genesis_rate_permille)
        };
        let performs_extra_action = crate::engine::skill::action::performs_extra_action(
            context.target.active_card_index,
            context.target.active_skill_mode,
            context.target.extra_skill_kind,
        );

        for damage_target_uid in damage_targets {
            if managers.hp.current(damage_target_uid) <= 0 {
                continue;
            }
            let multiplier = genesis_multiplier(
                managers,
                source_uid,
                damage_target_uid,
                OriginRuntime {
                    managers,
                    pool,
                    performs_extra_action,
                    origin_damage_rate_bonus: context.modifiers.origin_damage_rate_bonus,
                },
            );
            let amount = calculate_genesis(DamageFormulaInput::genesis(
                input_basis,
                input_rate,
                multiplier,
            ))
            .amount;
            if amount <= 0 {
                continue;
            }
            ops.push(RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                HpDamage {
                    origin,
                    source_uid,
                    target_uid: damage_target_uid,
                    amount,
                    config_effect: behavior.config_effect,
                    effect_kind: DamageEffectKind::Genesis,
                    typed_attack: None,
                    assassinate: false,
                    ignore_riposte: false,
                    hurt: HurtInfoData {
                        from_uid: source_uid,
                        is_crit: false,
                        career_restraint: false,
                        reduce_hp: 0,
                        effect_id: context.active_skill_id,
                        skill_id: context.target.active_skill_id,
                        damage_from: HurtDamageFromType::SkillEffect,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type: EffectType::Origindamage as i32,
                        display_amount: None,
                    },
                    leech: None,
                },
            ))));
        }

        Some(ops)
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
            behavior::classify::BehaviorSpec,
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

    fn behavior(args: Vec<i32>) -> ParsedBehavior {
        let raw_args = args.iter().map(i32::to_string).collect();
        let mut parsed = ParsedBehavior::from_spec(
            BehaviorSpec::new(60119, "ConsumeHpOriginDamage"),
            args.clone(),
            raw_args,
        );
        parsed.raw_arity = args.len();
        parsed
    }

    fn entity(uid: i64, team_type: i32, max_hp: i32, current_hp: i32) -> FightEntityInfo {
        FightEntityInfo {
            uid: Some(uid),
            team_type: Some(team_type),
            current_hp: Some(current_hp),
            attr: Some(HeroAttribute {
                hp: Some(max_hp),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn supports_validates_exact_five_argument_contract() {
        assert!(supports(&behavior(vec![500, 100, 101, 70, 0])));
        assert!(supports(&behavior(vec![150, 50, 101, 50, 0])));
        assert!(supports(&behavior(vec![500, 100, 101, 500, 202])));
        assert!(!supports(&behavior(vec![500, 100, 101, 70])));
        assert!(!supports(&behavior(vec![1001, 100, 101, 70, 0])));
        assert!(!supports(&behavior(vec![500, 0, 101, 70, 0])));
        assert!(!supports(&behavior(vec![500, 100, 999_999, 70, 0])));
    }

    #[test]
    fn drains_eligible_allies_and_deals_combined_max_hp_genesis_damage() {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    entity(1, 1, 15_474, 12_000),
                    entity(2, 1, 17_016, 12_000),
                    entity(3, 1, 13_120, 10_000),
                    entity(4, 1, 12_865, 10_000),
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-2, 2, 100_000, 100_000)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers {
            origin_damage_rate_bonus: 100,
            ..Default::default()
        };
        let mut target = TargetContext {
            active_skill_id: 30510114,
            runtime_target_uid: -2,
            ..Default::default()
        };
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 4,
                source_team: 1,
                target_uid: 4,
                active_skill_id: 30510144,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior(vec![500, 100, 101, 70, 0]),
        )
        .unwrap();

        assert_eq!(ops.len(), 5);
        let losses: Vec<(i64, i32)> = ops[..4]
            .iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))) => {
                    Some((loss.target_uid, loss.amount))
                }
                _ => None,
            })
            .collect();
        assert_eq!(losses, vec![(1, 1_547), (2, 1_701), (3, 1_312), (4, 1_286)]);
        assert!(matches!(
            &ops[4],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))
                if damage.target_uid == -2
                    && damage.amount == 4_502
                    && damage.config_effect == 60119
                    && damage.effect_kind == DamageEffectKind::Genesis
        ));
    }

    #[test]
    fn skips_hp_loss_below_threshold_while_keeping_combined_max_hp_for_genesis() {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![
                    entity(1, 1, 15_474, 7_000),
                    entity(2, 1, 17_016, 8_000),
                    entity(3, 1, 13_120, 6_000),
                    entity(4, 1, 12_865, 6_000),
                ],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-2, 2, 100_000, 100_000)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers {
            origin_damage_rate_bonus: 100,
            ..Default::default()
        };
        let mut target = TargetContext {
            active_skill_id: 30510124,
            runtime_target_uid: -2,
            logic_target: 202,
            ..Default::default()
        };
        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 4,
                source_team: 1,
                target_uid: 4,
                active_skill_id: 30510144,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &behavior(vec![500, 100, 101, 70, 0]),
        )
        .unwrap();

        assert_eq!(ops.len(), 1);
        assert!(matches!(
            &ops[0],
            RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))
                if damage.target_uid == -2
                    && damage.amount == 4_502
                    && damage.config_effect == 60119
                    && damage.effect_kind == DamageEffectKind::Genesis
        ));
    }
}
