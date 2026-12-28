use crate::engine::skill::{
    action::{SkillExecutionMode, SkillInvocation, SkillRequest, SkillStart, SkillTarget},
    behavior::{BehaviorOpContext, registry::BehaviorHandler},
    effect::ParsedBehavior,
    rule::{RuleReferences, output::RuleOp},
};

pub(crate) struct Handler;

struct Args {
    max_ranks: i32,
    skill_id: i32,
    per_rank_chance: i32,
}

fn parse_args(behavior: &ParsedBehavior) -> Option<Args> {
    let [max_ranks, skill_id, per_rank_chance, trailing] = behavior.args.as_slice() else {
        return None;
    };
    if *max_ranks <= 0 || *skill_id <= 0 || *per_rank_chance <= 0 || *trailing != 0 {
        return None;
    }
    Some(Args {
        max_ranks: *max_ranks,
        skill_id: *skill_id,
        per_rank_chance: *per_rank_chance,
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
            refs.skills.push(args.skill_id);
        }
        refs
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let args = parse_args(behavior)?;
        let total_ranks = context
            .managers
            .card
            .ap_area_ranks(&context.managers.buff)
            .fold(0_i32, i32::saturating_add)
            .clamp(0, args.max_ranks);
        let chance = total_ranks.saturating_mul(args.per_rank_chance);
        if chance <= 0 {
            return Some(Vec::new());
        }
        let triggers = chance >= 1000
            || context
                .determinism
                .lua_random_index(1000)
                .is_some_and(|roll| i32::try_from(roll).unwrap_or(1000) < chance);
        if !triggers {
            return Some(Vec::new());
        }
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid: context.source_uid,
            skill_id: args.skill_id,
        }
        .into();
        if let Some(primary_target) = context.target.active_skill_primary_target {
            invocation.target = SkillTarget::Explicit(primary_target);
        }
        invocation.extra_skill_kind = super::skill_kind_from_is_extra(
            crate::engine::skill::effect::catalog::configured_extra_kind(args.skill_id),
        );
        invocation.start = SkillStart::AfterCurrentAction;
        if invocation
            .extra_skill_kind
            .is_some_and(|kind| kind.is_extra_action())
        {
            invocation.mode = SkillExecutionMode::Active;
        }
        Some(vec![RuleOp::Skill(invocation)])
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{CardInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::{
        manager::{BattleManagers, card::QueuedUseCard},
        runtime::determinism::RoundDeterminism,
        skill::{
            action::SkillModifiers,
            behavior::{classify::BehaviorKind, registry},
            target::{TargetContext, TargetPool},
        },
    };

    #[test]
    fn validates_exact_four_args_and_skill_reference() {
        let valid = ParsedBehavior::new(
            60236,
            "DirectUseSkillByCardRank",
            vec![10, 30970262, 100, 0],
        );
        assert!(supports(&valid));
        assert_eq!(Handler::references(&valid).skills, vec![30970262]);

        let nonzero_trailing = ParsedBehavior::new(
            60236,
            "DirectUseSkillByCardRank",
            vec![10, 30970262, 100, 1],
        );
        assert!(!supports(&nonzero_trailing));

        let short = ParsedBehavior::new(60236, "DirectUseSkillByCardRank", vec![10, 30970262, 100]);
        assert!(!supports(&short));

        let definition = registry::find_key(60236, "DirectUseSkillByCardRank").unwrap();
        assert_eq!(definition.kind, BehaviorKind::DirectUseSkillByCardRank);
    }

    #[test]
    fn casts_after_current_action_when_ap_area_rank_chance_hits_cap() {
        crate::test_support::init_config();
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(1_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    position: Some(1),
                    current_hp: Some(1_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);

        let behavior = ParsedBehavior::new(
            60236,
            "DirectUseSkillByCardRank",
            vec![10, 30970262, 100, 0],
        );
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext {
            active_skill_primary_target: Some(-1),
            ..Default::default()
        };

        // Empty AP area -> no cast.
        assert!(
            Handler::emit_ops(
                BehaviorOpContext {
                    source_uid: 10,
                    source_team: 1,
                    target_uid: 10,
                    active_skill_id: 30970252,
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
            .is_empty()
        );

        // Populate 10+ total AP-area ranks -> 1000 permille guaranteed trigger.
        managers.card.reset(
            vec![
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(30970113), // rank 3
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(30970113), // rank 3
                    ..Default::default()
                },
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(30650222), // rank 2
                    ..Default::default()
                },
            ],
            Vec::new(),
            3,
        );
        while !managers.card.hand().is_empty() {
            managers.card.play_card(0, None, None, None, None).unwrap();
        }
        managers.card.queue_use_card(QueuedUseCard {
            card: CardInfo {
                uid: Some(-2),
                skill_id: Some(370001002), // rank 3
                ..Default::default()
            },
            card_index: 4,
            team_type: 1,
            source_skill_id: 0,
            reserve_id: 0,
            action: None,
        });

        let ops = Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 10,
                active_skill_id: 30970252,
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

        assert_eq!(ops.len(), 1);
        let RuleOp::Skill(invocation) = &ops[0] else {
            panic!("expected RuleOp::Skill");
        };
        assert_eq!(invocation.plan.source_uid, 10);
        assert_eq!(invocation.plan.skill_id, 30970262);
        assert_eq!(invocation.target, SkillTarget::Explicit(-1));
        assert_eq!(invocation.start, SkillStart::AfterCurrentAction);
        assert_eq!(invocation.mode, SkillExecutionMode::Active);
    }
}
