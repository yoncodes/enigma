use crate::engine::{
    manager::buff::{BuffCommand, BuffGrant},
    skill::{
        action::SkillRateModifier,
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub(crate) struct Handler;

struct Args {
    max_ranks: i32,
    rate_per_rank: i32,
    buff_id: i32,
    layers_per_rank: i32,
}

fn parse_args(behavior: &ParsedBehavior) -> Option<Args> {
    let [max_ranks, rate_per_rank, buff_id, layers_per_rank] = behavior.args.as_slice() else {
        return None;
    };
    if *max_ranks <= 0 || *rate_per_rank <= 0 || *buff_id <= 0 || *layers_per_rank <= 0 {
        return None;
    }
    Some(Args {
        max_ranks: *max_ranks,
        rate_per_rank: *rate_per_rank,
        buff_id: *buff_id,
        layers_per_rank: *layers_per_rank,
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
            refs.buffs.push(args.buff_id);
        }
        refs
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let args = parse_args(behavior)?;
        if context.active_skill_id == 0 || context.target_uid == 0 {
            return Some(Vec::new());
        }
        let total_ranks = context
            .managers
            .card
            .ap_area_ranks(&context.managers.buff)
            .fold(0_i32, i32::saturating_add)
            .clamp(0, args.max_ranks);
        if total_ranks <= 0 {
            return Some(Vec::new());
        }
        context.modifiers.rates.push(SkillRateModifier::fixed(
            0,
            behavior.spec.key.opcode,
            total_ranks.saturating_mul(args.rate_per_rank),
            true,
        ));
        Some(vec![RuleOp::Command(BattleCommand::Buff(
            BuffCommand::Grant(BuffGrant {
                origin: crate::engine::skill::behavior::command_origin(behavior)?,
                source_uid: context.source_uid,
                target_uid: context.target_uid,
                buff_id: args.buff_id,
                amount: Some(total_ranks.saturating_mul(args.layers_per_rank)),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        ))])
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
    fn validates_exact_four_positive_args_and_buff_reference() {
        let valid =
            ParsedBehavior::new(60235, "AddRateAndBuffByCardRank", vec![10, 500, 228101, 1]);
        assert!(supports(&valid));
        assert_eq!(Handler::references(&valid).buffs, vec![228101]);

        let zero_cap =
            ParsedBehavior::new(60235, "AddRateAndBuffByCardRank", vec![0, 500, 228101, 1]);
        assert!(!supports(&zero_cap));

        let short = ParsedBehavior::new(60235, "AddRateAndBuffByCardRank", vec![10, 500, 228101]);
        assert!(!supports(&short));

        let definition = registry::find_key(60235, "AddRateAndBuffByCardRank").unwrap();
        assert_eq!(definition.kind, BehaviorKind::AddRateAndBuffByCardRank);
    }

    #[test]
    fn sums_ap_area_ranks_with_cap_to_add_rate_and_grant_buff_layers() {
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
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers.card.reset(
            vec![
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
                CardInfo {
                    uid: Some(10),
                    skill_id: Some(30970113), // rank 3
                    ..Default::default()
                },
            ],
            Vec::new(),
            3,
        );
        while !managers.card.hand().is_empty() {
            managers.card.play_card(0, None, None, None, None).unwrap();
        }
        // Queued ADDUSECARD (rank 3) pushes total to 11 -> capped at 10.
        managers.card.queue_use_card(QueuedUseCard {
            card: CardInfo {
                uid: Some(-2),
                skill_id: Some(370001002),
                ..Default::default()
            },
            card_index: 4,
            team_type: 1,
            source_skill_id: 0,
            reserve_id: 0,
            action: None,
        });

        let behavior =
            ParsedBehavior::new(60235, "AddRateAndBuffByCardRank", vec![10, 500, 228101, 1]);
        let mut determinism = RoundDeterminism::default();
        let mut modifiers = SkillModifiers::default();
        let mut target = TargetContext::default();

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

        assert_eq!(modifiers.rates.len(), 1);
        assert_eq!(
            modifiers.rates[0],
            SkillRateModifier::fixed(0, 60235, 5_000, true)
        );
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
                BuffGrant {
                    source_uid: 10,
                    target_uid: 10,
                    buff_id: 228101,
                    amount: Some(10),
                    occurrences: 1,
                    child_uid_reservations: 0,
                    ..
                }
            )))]
        ));
    }
}
