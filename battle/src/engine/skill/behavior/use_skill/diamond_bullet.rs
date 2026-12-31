use crate::engine::{
    manager::buff::BuffCommand,
    skill::{
        action::{SkillInvocation, SkillRequest, SkillTarget},
        behavior::{BehaviorOpContext, command_origin, registry::BehaviorHandler},
        effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(crate) struct Handler;

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [group, star, threshold] if *group > 0 && *star > 0 && *threshold > 0
    )
}

fn build_ops(
    context: &BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
    target_uid: i64,
) -> Option<Vec<RuleOp>> {
    let [group, star, threshold] = behavior.args.as_slice() else {
        return None;
    };
    if !supports(behavior) {
        return None;
    }
    if context
        .managers
        .buff
        .diamond_bullet_casts_this_round(context.source_uid)
        > 0
        || context
            .managers
            .buff
            .diamond_bullet_triggers(context.source_uid)
            < *threshold
    {
        return Some(Vec::new());
    }
    let Some(skill_id) =
        super::skill_from_group_and_star(context.pool, context.source_uid, *group, *star)
    else {
        return Some(Vec::new());
    };
    let origin = command_origin(behavior)?;
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: context.source_uid,
        skill_id,
    }
    .into();
    invocation.target = SkillTarget::Explicit(target_uid);
    Some(vec![
        RuleOp::Command(BattleCommand::Buff(
            BuffCommand::ConsumeDiamondBulletTrigger {
                origin,
                owner_uid: context.source_uid,
                amount: *threshold,
            },
        )),
        RuleOp::Skill(invocation),
    ])
}

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        supports(behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let target_uid = context.target_uid;
        build_ops(&context, behavior, target_uid)
    }

    fn emit_runtime_ops(
        context: BehaviorOpContext<'_>,
        slot: &SkillEffectSlot,
        _catalog: &SkillEffectCatalog,
    ) -> Option<Vec<RuleOp>> {
        let target_uid = context.target_uid;
        build_ops(&context, &slot.behavior, target_uid)
    }

    fn references(_behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences::default()
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::{
        manager::{
            BattleManagers,
            buff::{BuffCommand, BuffConsume, BuffSelector, DepletedBuff},
        },
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillModifiers,
            behavior::rule_ops,
            rule::{
                CommandOrigin, DefinitionKey, RuleDomain,
                output::{BattleCommand, RuleOp},
            },
            target::{TargetContext, TargetPool},
        },
    };

    #[test]
    fn diamond_bullet_use_skill_tracks_triggers_and_enforces_once_per_round_cap() {
        crate::test_support::init_config();
        let valid = ParsedBehavior::new(60136, "ConsumeDiamondBuffUseSkill", vec![2, 1, 2]);
        assert!(supports(&valid));
        assert!(!supports(&ParsedBehavior::new(
            60136,
            "ConsumeDiamondBuffUseSkill",
            vec![2, 1],
        )));
        assert!(!supports(&ParsedBehavior::new(
            60136,
            "ConsumeDiamondBuffUseSkill",
            vec![2, 1, 0],
        )));

        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3043),
                    current_hp: Some(1000),
                    skill_group2: vec![30430121, 30430122, 30430123],
                    buffs: vec![BuffInfo {
                        uid: Some(1001),
                        buff_id: Some(722501),
                        count: Some(5),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let origin = CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(827, "Bullet"),
        };

        let trigger_once = |managers: &mut BattleManagers| {
            managers
                .buff
                .execute(
                    &managers.hp,
                    BuffCommand::ConsumeAttackCharge(BuffConsume {
                        origin,
                        target_uid: 10,
                        selector: BuffSelector::Uid(1001),
                        amount: 1,
                        depleted: DepletedBuff::Remove,
                    }),
                )
                .unwrap();
        };

        let emit = |managers: &BattleManagers| {
            let mut determinism = RoundDeterminism::with_seed(1);
            let mut modifiers = SkillModifiers::default();
            let mut target = TargetContext::default();
            rule_ops(
                BehaviorOpContext {
                    source_uid: 10,
                    source_team: 1,
                    target_uid: 10,
                    active_skill_id: 30430145,
                    transfer_count: 1,
                    event: None,
                    managers,
                    pool: &pool,
                    determinism: &mut determinism,
                    modifiers: &mut modifiers,
                    target: &mut target,
                },
                &valid,
            )
            .unwrap()
        };

        // 1 trigger is below threshold 2 -> no ops.
        trigger_once(&mut managers);
        assert_eq!(managers.buff.diamond_bullet_triggers(10), 1);
        assert!(emit(&managers).is_empty());

        // 4 total triggers -> emits ConsumeDiamondBulletTrigger(2) + rank 1 A Bouquet of Galaxy (30430121).
        trigger_once(&mut managers);
        trigger_once(&mut managers);
        trigger_once(&mut managers);
        assert_eq!(managers.buff.diamond_bullet_triggers(10), 4);
        let ops = emit(&managers);
        assert_eq!(ops.len(), 2);
        let consume_cmd = match &ops[0] {
            RuleOp::Command(BattleCommand::Buff(cmd)) => cmd.clone(),
            other => panic!("expected BuffCommand, got {other:?}"),
        };
        match &ops[1] {
            RuleOp::Skill(inv) => {
                assert_eq!(inv.plan.source_uid, 10);
                assert_eq!(inv.plan.skill_id, 30430121);
            }
            other => panic!("expected Skill invocation, got {other:?}"),
        }

        // Commit consumption -> 2 triggers remain, but once-per-round cap blocks a second cast in the same round.
        managers.buff.execute(&managers.hp, consume_cmd).unwrap();
        assert_eq!(managers.buff.diamond_bullet_triggers(10), 2);
        assert_eq!(managers.buff.diamond_bullet_casts_this_round(10), 1);
        assert!(emit(&managers).is_empty());

        // Next round clears the per-round cap and consumes the remaining 2 banked triggers.
        managers.begin_reaction_round();
        assert_eq!(managers.buff.diamond_bullet_casts_this_round(10), 0);
        assert_eq!(emit(&managers).len(), 2);
    }
}
