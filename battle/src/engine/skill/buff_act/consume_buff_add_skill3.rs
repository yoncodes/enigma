use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffConsume, BuffSelector, DepletedBuff},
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
    buff_id: i32,
    consume_count: i32,
    skill_id: i32,
}

fn parse(args: &[i32]) -> Option<Spec> {
    let [buff_id, consume_count, skill_id] = *args else {
        return None;
    };
    (buff_id > 0 && consume_count > 0 && skill_id > 0).then_some(Spec {
        buff_id,
        consume_count,
        skill_id,
    })
}

pub fn supports(args: &[i32]) -> bool {
    parse(args).is_some()
}

pub fn referenced_buff(args: &[i32]) -> Option<i32> {
    parse(args).map(|spec| spec.buff_id)
}

pub fn referenced_skill(args: &[i32]) -> Option<i32> {
    parse(args).map(|spec| spec.skill_id)
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<RuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::ConsumeBuffAddSelfSkill3Card)
        || !matches!(event, BattleEvent::Kind(EventKind::RoundStartCard))
    {
        return None;
    }
    let spec = parse(&subscriber.args)?;
    let available = managers
        .buff
        .buff_type_amount(subscriber.owner_uid, spec.buff_id);
    if available < spec.consume_count {
        return Some(Vec::new());
    }
    let origin = super::command_origin(subscriber)?;
    let hero_id = managers.entity.model_id(subscriber.owner_uid)?;
    Some(vec![
        RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(BuffConsume {
            origin,
            target_uid: subscriber.owner_uid,
            selector: BuffSelector::TypeId(spec.buff_id),
            amount: spec.consume_count,
            depleted: DepletedBuff::RemoveWithZeroLayer,
        }))),
        RuleOp::Command(BattleCommand::Card(CardCommand::AddSkill3(CardAddSkill3 {
            origin,
            target_uid: subscriber.owner_uid,
            skill_id: spec.skill_id,
            hero_id,
            team_type: subscriber.team_type,
        }))),
        RuleOp::Command(BattleCommand::Card(CardCommand::ComposeAdjacent { origin })),
    ])
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    use super::*;
    use crate::engine::{
        event::subscription::SubscriptionKey,
        fight::versions::FightVersion,
        manager::{
            BattleManagers,
            card::{CardChange, CardChangeKind, CardManager},
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    fn subscriber(args: Vec<i32>) -> BuffActSubscriber {
        BuffActSubscriber {
            owner_uid: 1,
            source_uid: 1,
            buff_uid: 1020,
            buff_id: 31160141,
            team_type: 1,
            owner_alive: true,
            amount: 1,
            key: SubscriptionKey::new(
                EventKind::RoundStartCard,
                DefinitionKey::new(950, "ConsumeBuffAddSelfSkill3Card"),
            ),
            act_type: "ConsumeBuffAddSelfSkill3Card".to_owned(),
            effect_time: 105,
            effect_condition: 0,
            args,
            raw: "950#31160099#1#31160101".to_owned(),
        }
    }

    fn managers_with_den(layers: i32) -> BattleManagers {
        let mut buffs = Vec::new();
        if layers > 0 {
            buffs.push(BuffInfo {
                uid: Some(1069),
                buff_id: Some(31160099),
                from_uid: Some(1),
                layer: Some(layers),
                ..Default::default()
            });
        }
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
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        BattleManagers::seeded(&fight)
    }

    #[test]
    fn validator_accepts_three_positive_args_and_rejects_malformed_shapes() {
        assert!(supports(&[31160099, 1, 31160101]));
        assert!(!supports(&[31160099, 1]));
        assert!(!supports(&[31160099, 0, 31160101]));
        assert_eq!(referenced_buff(&[31160099, 1, 31160101]), Some(31160099));
        assert_eq!(referenced_skill(&[31160099, 1, 31160101]), Some(31160101));
    }

    #[test]
    fn consumes_buff_and_adds_permanent_skill3_card_when_stacks_available() {
        let managers = managers_with_den(8);
        let ops = rule_ops(
            &managers,
            &subscriber(vec![31160099, 1, 31160101]),
            &BattleEvent::Kind(EventKind::RoundStartCard),
        )
        .unwrap();
        assert_eq!(ops.len(), 3);
        assert!(matches!(
            &ops[0],
            RuleOp::Command(BattleCommand::Buff(BuffCommand::Consume(consume)))
                if consume.target_uid == 1
                    && consume.selector == BuffSelector::TypeId(31160099)
                    && consume.amount == 1
                    && consume.depleted == DepletedBuff::RemoveWithZeroLayer
        ));
        assert!(matches!(
            &ops[1],
            RuleOp::Command(BattleCommand::Card(CardCommand::AddSkill3(add)))
                if add.target_uid == 1
                    && add.skill_id == 31160101
                    && add.hero_id == 3116
                    && add.team_type == 1
        ));
        assert!(matches!(
            &ops[2],
            RuleOp::Command(BattleCommand::Card(CardCommand::ComposeAdjacent { .. }))
        ));

        let empty = managers_with_den(0);
        assert!(
            rule_ops(
                &empty,
                &subscriber(vec![31160099, 1, 31160101]),
                &BattleEvent::Kind(EventKind::RoundStartCard),
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn add_skill3_command_creates_permanent_skill3_card_outside_v7_opening_deal() {
        let mut cards = CardManager::default();
        cards.begin_opening_deal(FightVersion::V7);
        let origin = CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(950, "ConsumeBuffAddSelfSkill3Card"),
        };
        let changes = cards
            .execute_command(CardCommand::AddSkill3(CardAddSkill3 {
                origin,
                target_uid: 1,
                skill_id: 31160101,
                hero_id: 3116,
                team_type: 1,
            }))
            .unwrap();
        assert_eq!(changes.kind, CardChangeKind::Skill3Added);
        let added = changes.added.expect("added card");
        assert_eq!(added.uid, Some(1));
        assert_eq!(added.hero_id, Some(3116));
        assert_eq!(added.skill_id, Some(31160101));
        assert_eq!(
            added.card_type,
            Some(sonettobuf::card_info::CardType::Skill3 as i32)
        );
        assert_eq!(added.temp_card, Some(false));
        assert!(matches!(
            changes.operation,
            Some(CardChange::OwnedAddHand { team_type: 1, .. })
        ));
        assert!(cards.opening_deal().unwrap().is_empty());
    }
}
