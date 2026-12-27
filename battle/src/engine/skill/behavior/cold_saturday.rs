use crate::engine::{
    manager::buff::{BuffCommand, BuffConsume, BuffGrant, BuffSelector, DepletedBuff},
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) struct Handler;

pub(super) fn supports(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 6
        && matches!(
            behavior.args.as_slice(),
            [total, den, scales, rank1, rank2, rank3]
                if *total > 0
                    && *den > 0
                    && *scales > 0
                    && *rank1 > 0
                    && *rank2 > 0
                    && *rank3 > 0
        )
}

impl BehaviorHandler for Handler {
    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let [
            total,
            den_buff_id,
            scales_buff_id,
            rank1_skill_id,
            rank2_skill_id,
            rank3_skill_id,
        ] = behavior.args.as_slice()
        else {
            return None;
        };
        if !supports(behavior) {
            return None;
        }
        let origin = super::command_origin(behavior)?;

        let scales_on_field: i32 = context
            .pool
            .active_entities()
            .filter(|entity| context.managers.hp.current(entity.uid) > 0)
            .map(|entity| {
                context
                    .managers
                    .buff
                    .buff_type_amount(entity.uid, *scales_buff_id)
            })
            .sum();

        let hand_cards_weight: i32 = context
            .managers
            .card
            .hand()
            .iter()
            .filter(|card| card.uid == Some(context.target_uid))
            .map(|card| match card.skill_id {
                Some(skill_id) if skill_id == *rank1_skill_id => 1,
                Some(skill_id) if skill_id == *rank2_skill_id => 2,
                Some(skill_id) if skill_id == *rank3_skill_id => 4,
                _ => 0,
            })
            .sum();

        let desired_den = (*total - scales_on_field - hand_cards_weight).max(0);
        let current_den = context
            .managers
            .buff
            .buff_type_amount(context.target_uid, *den_buff_id);

        if desired_den > current_den {
            Some(vec![RuleOp::Command(BattleCommand::Buff(
                BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: context.source_uid,
                    target_uid: context.target_uid,
                    buff_id: *den_buff_id,
                    amount: Some(desired_den - current_den),
                    occurrences: 1,
                    child_uid_reservations: 0,
                }),
            ))])
        } else if desired_den < current_den {
            Some(vec![RuleOp::Command(BattleCommand::Buff(
                BuffCommand::Consume(BuffConsume {
                    origin,
                    target_uid: context.target_uid,
                    selector: BuffSelector::TypeId(*den_buff_id),
                    amount: current_den - desired_den,
                    depleted: DepletedBuff::Remove,
                }),
            ))])
        } else {
            Some(Vec::new())
        }
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, CardInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use super::*;
    use crate::engine::{
        manager::{BattleManagers, card::CardManager},
        runtime::determinism::RoundDeterminism,
        skill::target::{TargetContext, TargetPool},
    };

    fn behavior() -> ParsedBehavior {
        ParsedBehavior::new(
            60194,
            "ColdSaturdayFIxBuff",
            vec![8, 31160099, 31160100, 31160101, 31160102, 31160103],
        )
    }

    fn fight_with(den_layers: i32, enemy_scales: i32) -> Fight {
        let mut owner_buffs = Vec::new();
        if den_layers > 0 {
            owner_buffs.push(BuffInfo {
                uid: Some(10),
                buff_id: Some(31160099),
                from_uid: Some(1),
                layer: Some(den_layers),
                ..Default::default()
            });
        }
        let mut enemy_buffs = Vec::new();
        if enemy_scales > 0 {
            enemy_buffs.push(BuffInfo {
                uid: Some(20),
                buff_id: Some(31160100),
                from_uid: Some(1),
                layer: Some(enemy_scales),
                ..Default::default()
            });
        }
        Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(1),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: owner_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    team_type: Some(2),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs: enemy_buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn emit(den_layers: i32, enemy_scales: i32, hand_skills: &[i32]) -> Vec<RuleOp> {
        let fight = fight_with(den_layers, enemy_scales);
        let mut managers = BattleManagers::seeded(&fight);
        managers.card = CardManager::new(
            hand_skills
                .iter()
                .map(|skill_id| CardInfo {
                    uid: Some(1),
                    hero_id: Some(3116),
                    skill_id: Some(*skill_id),
                    ..Default::default()
                })
                .collect(),
        );
        let pool = TargetPool::from_fight(&fight);
        Handler::emit_ops(
            BehaviorOpContext {
                source_uid: 1,
                source_team: 1,
                target_uid: 1,
                active_skill_id: 31160141,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut RoundDeterminism::default(),
                modifiers: &mut Default::default(),
                target: &mut TargetContext::default(),
            },
            &behavior(),
        )
        .unwrap()
    }

    #[test]
    fn validator_accepts_six_positive_args_and_rejects_malformed_shapes() {
        assert!(supports(&behavior()));
        assert_eq!(
            crate::engine::skill::behavior::registry::find(&behavior())
                .expect("60194 registered")
                .output_owner,
            crate::engine::skill::behavior::registry::OutputOwner::SetupParent
        );
        assert!(!supports(&ParsedBehavior::new(
            60194,
            "ColdSaturdayFIxBuff",
            vec![8, 31160099, 31160100, 31160101, 31160102],
        )));
        assert!(!supports(&ParsedBehavior::new(
            60194,
            "ColdSaturdayFIxBuff",
            vec![0, 31160099, 31160100, 31160101, 31160102, 31160103],
        )));
    }

    #[test]
    fn reconciles_snakes_den_against_field_scales_and_weighted_hiss_cards() {
        // Opening: 0 den, 0 scales, 0 cards -> grants 8 stacks.
        let ops = emit(0, 0, &[]);
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))]
                if grant.buff_id == 31160099 && grant.amount == Some(8)
        ));

        // 1 den + 2 scales + (r1=1 + r2=2) = 6 < 8 -> grant 2.
        let ops = emit(1, 2, &[31160101, 31160102]);
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant)))]
                if grant.buff_id == 31160099 && grant.amount == Some(2)
        ));

        // Exact balance: 1 den + 3 scales + r3(4) = 8 -> no-op.
        assert!(emit(1, 3, &[31160103]).is_empty());

        // Surplus: 5 den + 2 scales + r2(2) = 9 -> consume 1.
        let ops = emit(5, 2, &[31160102]);
        assert!(matches!(
            ops.as_slice(),
            [RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(consume)))]
                if consume.selector == BuffSelector::TypeId(31160099) && consume.amount == 1
        ));
    }
}
