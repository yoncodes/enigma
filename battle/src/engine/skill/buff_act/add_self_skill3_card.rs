use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        card::{CardAddSkill3, CardCommand},
    },
    skill::{
        buff_act::registry::BuffActKind,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Spec {
    skill_id: i32,
    count: usize,
}

fn parse(args: &[i32]) -> Option<Spec> {
    let [skill_id, count] = *args else {
        return None;
    };
    let count = usize::try_from(count).ok()?;
    (skill_id > 0 && count > 0).then_some(Spec { skill_id, count })
}

pub fn supports(args: &[i32]) -> bool {
    parse(args).is_some()
}

pub fn referenced_skill(args: &[i32]) -> Option<i32> {
    parse(args).map(|spec| spec.skill_id)
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::AddSelfSkill3Card)
        || !matches!(event, BattleEvent::Kind(EventKind::RoundEndAfterDeal))
    {
        return None;
    }
    let spec = parse(&subscriber.args)?;
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    let hero_id = managers.entity.model_id(subscriber.owner_uid)?;
    let mut ops = Vec::with_capacity(spec.count * 2);
    for _ in 0..spec.count {
        ops.push(RuleOp::Command(BattleCommand::Card(
            CardCommand::AddSkill3(CardAddSkill3 {
                origin,
                target_uid: subscriber.owner_uid,
                skill_id: spec.skill_id,
                hero_id,
                team_type: subscriber.team_type,
            }),
        )));
        ops.push(RuleOp::Command(BattleCommand::Card(
            CardCommand::ComposeAdjacent { origin },
        )));
    }
    Some(ops)
}

#[cfg(test)]
mod tests {
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use super::*;
    use crate::{
        catalog::BattleCatalog,
        engine::{
            event::subscription::SubscriptionKey,
            manager::{
                BattleManagers,
                card::{CardChangeKind, CardManager},
            },
            skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
        },
    };

    fn subscriber(args: Vec<i32>, owner_alive: bool) -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid: 1,
            source_uid: 1,
            buff_uid: 1109,
            buff_id: 31160121,
            team_type: 1,
            owner_alive,
            amount: 1,
            key: SubscriptionKey::new(
                EventKind::RoundEndAfterDeal,
                DefinitionKey::new(947, "AddSelfSkill3Card"),
            ),
            act_type: "AddSelfSkill3Card".to_owned(),
            effect_time: 306,
            effect_condition: 0,
            args,
            raw: "947#31160101#2".to_owned(),
        }
    }

    fn managers() -> BattleManagers {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(1),
                    model_id: Some(3116),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        BattleManagers::seeded(&fight)
    }

    #[test]
    fn validator_accepts_two_positive_args_and_rejects_malformed_shapes() {
        assert!(supports(&[31160101, 2]));
        assert!(!supports(&[31160101]));
        assert!(!supports(&[31160101, 0]));
        assert!(!supports(&[0, 2]));
        assert_eq!(referenced_skill(&[31160101, 2]), Some(31160101));
    }

    #[test]
    fn emits_add_skill3_and_compose_pairs_at_round_end_after_deal() {
        let managers = managers();
        let ops = rule_ops(
            &managers,
            &subscriber(vec![31160101, 2], true),
            &BattleEvent::Kind(EventKind::RoundEndAfterDeal),
        )
        .unwrap();
        assert_eq!(ops.len(), 4);
        for pair in ops.chunks_exact(2) {
            assert!(matches!(
                &pair[0],
                RuleOp::Command(BattleCommand::Card(CardCommand::AddSkill3(add)))
                    if add.target_uid == 1
                        && add.skill_id == 31160101
                        && add.hero_id == 3116
                        && add.team_type == 1
            ));
            assert!(matches!(
                &pair[1],
                RuleOp::Command(BattleCommand::Card(CardCommand::ComposeAdjacent { .. }))
            ));
        }

        assert!(
            rule_ops(
                &managers,
                &subscriber(vec![31160101, 2], false),
                &BattleEvent::Kind(EventKind::RoundEndAfterDeal),
            )
            .unwrap()
            .is_empty()
        );
        assert!(
            rule_ops(
                &managers,
                &subscriber(vec![31160101, 2], true),
                &BattleEvent::Kind(EventKind::RoundStartCard),
            )
            .is_none()
        );
    }

    #[test]
    fn skill_next_composes_added_hiss_cards_up_to_rank_3() {
        crate::test_support::init_config();
        let mut cards = CardManager::default();
        cards.set_catalog(BattleCatalog::try_global().unwrap());
        let origin = CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(947, "AddSelfSkill3Card"),
        };

        let add = |cards: &mut CardManager| {
            cards
                .execute_command(CardCommand::AddSkill3(CardAddSkill3 {
                    origin,
                    target_uid: 1,
                    skill_id: 31160101,
                    hero_id: 3116,
                    team_type: 1,
                }))
                .unwrap();
            cards
                .execute_command(CardCommand::ComposeAdjacent { origin })
                .unwrap()
        };

        // 1st Hiss!: no compose
        assert!(add(&mut cards).composed_owners.is_empty());
        // 2nd Hiss!: composes into rank 2 (31160102)
        let second = add(&mut cards);
        assert_eq!(second.kind, CardChangeKind::Composed);
        assert_eq!(second.composed_owners, vec![1]);
        assert_eq!(cards.hand().len(), 1);
        assert_eq!(cards.hand()[0].skill_id, Some(31160102));

        // 3rd + 4th Hiss!: composes into rank 2, then rank 3 (31160103)
        assert!(add(&mut cards).composed_owners.is_empty());
        let fourth = add(&mut cards);
        assert_eq!(fourth.composed_owners, vec![1, 1]);
        assert_eq!(cards.hand().len(), 1);
        assert_eq!(cards.hand()[0].skill_id, Some(31160103));
    }
}
