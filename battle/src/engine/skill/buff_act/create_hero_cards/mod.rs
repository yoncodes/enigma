use sonettobuf::CardInfo;

use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::card::CardCommand,
    skill::{
        buff_act::registry::RuntimeContext,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [3, 0, count] if *count > 0)
}

pub fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let event = context.event?;
    if !matches!(event, BattleEvent::Kind(EventKind::RoundStartCard)) {
        return None;
    }
    let [3, 0, count] = context.subscriber.args.as_slice() else {
        return None;
    };
    if *count <= 0 {
        return None;
    }
    let entity = context.pool.entity(context.subscriber.owner_uid)?;
    if entity.ex_skill <= 0 {
        return None;
    }
    let origin = super::command_origin(context.subscriber)?;
    let ops = (0..*count)
        .map(|_| {
            RuleOp::Command(BattleCommand::Card(CardCommand::AppendHeroCard {
                origin,
                card: CardInfo {
                    uid: Some(entity.uid),
                    skill_id: Some(entity.ex_skill),
                    hero_id: Some(entity.model_id),
                    temp_card: Some(false),
                    card_type: Some(0),
                    status: Some(0),
                    target_uid: Some(0),
                    energy: Some(0),
                    area_red_or_blue: Some(0),
                    heat_id: Some(0),
                    ..Default::default()
                },
            }))
        })
        .collect();
    Some(ops)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{
            effect::SkillEffectCatalog,
            rule::{CommandOrigin, DefinitionKey, RuleDomain},
            subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

    #[test]
    fn supports_only_exact_ex_skill_card_creation_args() {
        assert!(supports(&[3, 0, 1]));
        assert!(supports(&[3, 0, 2]));
        assert!(!supports(&[3, 0, 0]));
        assert!(!supports(&[2, 0, 1]));
        assert!(!supports(&[3, 1, 1]));
        assert!(!supports(&[3, 0]));
    }

    #[test]
    fn round_start_card_emits_append_hero_card_ops_for_ex_skill() {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3095),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(1_000),
                    ex_skill: Some(30950131),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::default();
        let mut determinism = RoundDeterminism::default();
        let subscriber = BuffActSubscriber {
            owner_uid: 10,
            team_type: 1,
            owner_alive: true,
            source_uid: 10,
            buff_uid: 100,
            buff_id: 999,
            amount: 1,
            key: crate::engine::event::subscription::SubscriptionKey::new(
                EventKind::RoundStartCard,
                DefinitionKey::new(738, "CreateHeroCards"),
            ),
            act_type: "CreateHeroCards".to_owned(),
            args: vec![3, 0, 2],
            effect_time: 106,
            effect_condition: 0,
            raw: "738#3#0#2".to_owned(),
        };
        let ops = rule_ops(&mut RuntimeContext {
            managers: &managers,
            pool: &pool,
            catalog: &catalog,
            determinism: &mut determinism,
            subscriber: &subscriber,
            event: Some(&BattleEvent::Kind(EventKind::RoundStartCard)),
            paid_assist_grants: &[],
        })
        .expect("rule ops");
        assert_eq!(ops.len(), 2);
        for op in ops {
            let RuleOp::Command(BattleCommand::Card(CardCommand::AppendHeroCard { origin, card })) =
                op
            else {
                panic!("expected AppendHeroCard, got {op:?}");
            };
            assert_eq!(
                origin,
                CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(738, "CreateHeroCards"),
                }
            );
            assert_eq!(card.uid, Some(10));
            assert_eq!(card.skill_id, Some(30950131));
            assert_eq!(card.hero_id, Some(3095));
        }
    }
}
