use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::card::{CardAddEnchantedTemporary, CardCommand, EnchantedType},
    skill::{
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

use super::registry::BuffActKind;

pub fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [group, rank, 1, enchant_id, duration]
            if matches!(group, 1 | 2)
                && (1..=3).contains(rank)
                && EnchantedType::try_from(*enchant_id).is_ok()
                && *duration > 0
    )
}

pub fn rule_ops(
    pool: &TargetPool,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::AddTempEnchantCard)
        || !matches!(event, BattleEvent::Kind(EventKind::RoundStartCard))
        || !supports(&subscriber.args)
    {
        return None;
    }
    if !subscriber.owner_alive {
        return Some(Vec::new());
    }
    let [group, rank, 1, enchant_id, duration] = subscriber.args.as_slice() else {
        return None;
    };
    let enchant = EnchantedType::try_from(*enchant_id).ok()?;
    let owner = pool.entity(subscriber.owner_uid)?;
    let skills = if *group == 1 {
        &owner.skill_group1
    } else {
        &owner.skill_group2
    };
    let skill_id = skills
        .iter()
        .copied()
        .find(|skill_id| pool.catalog().skill_rank(*skill_id) == *rank)?;
    let origin = super::command_origin(subscriber)?;
    Some(vec![super::BuffActRuleOp::subscriber_from_owner(
        RuleOp::Command(BattleCommand::Card(CardCommand::AddEnchantedTemporary(
            CardAddEnchantedTemporary {
                origin,
                target_uid: subscriber.owner_uid,
                skill_id,
                hero_id: owner.model_id,
                reserve_id: i64::from(owner.model_id),
                enchant,
                duration: *duration,
                team_type: subscriber.team_type,
            },
        ))),
    )])
}

#[cfg(test)]
mod tests {
    use sonettobuf::{CardInfo, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent, subscription::SubscriptionKey},
        manager::{
            BattleManagers,
            card::{CardAddTemporary, CardCommand, CardSetup, EnchantedType, TemporaryCardKind},
        },
        packet::timeline::project_change_for_test,
        runtime::change::BattleChange,
        skill::{
            rule::{CommandOrigin, DefinitionKey, RuleDomain, output::BattleCommand},
            subscriber::BuffActSubscriber,
            target::TargetPool,
        },
    };

    use super::*;

    #[test]
    fn supports_validates_exact_add_temp_enchant_card_arguments() {
        assert!(supports(&[2, 3, 1, 10_011, 1]));
        assert!(!supports(&[3, 3, 1, 10_011, 1]));
        assert!(!supports(&[2, 4, 1, 10_011, 1]));
        assert!(!supports(&[2, 3, 2, 10_011, 1]));
        assert!(!supports(&[2, 3, 1, 99_999, 1]));
        assert!(!supports(&[2, 3, 1, 10_011, 0]));
    }

    #[test]
    fn round_start_card_generates_enchants_and_projects_spcard_temp_enchant_even_after_prior_add() {
        crate::test_support::init_config();
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3142),
                    team_type: Some(1),
                    current_hp: Some(100),
                    skill_group1: vec![31423111, 31423112, 31423113],
                    skill_group2: vec![31424121, 31424122, 31424123],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
        let mut managers = BattleManagers::seeded(&fight);
        managers
            .execute_card(CardCommand::Setup(CardSetup {
                hand: vec![CardInfo {
                    uid: Some(10),
                    skill_id: Some(31423111),
                    ..Default::default()
                }],
                draw_pile: Vec::new(),
                deck_num: 10,
            }))
            .unwrap();
        let pool = TargetPool::from_fight_with_catalog(catalog, &fight);
        let subscriber = BuffActSubscriber {
            key: SubscriptionKey::new(
                EventKind::RoundStartCard,
                DefinitionKey::new(1106, "AddTempEnchantCard"),
            ),
            owner_uid: 10,
            owner_alive: true,
            source_uid: 10,
            team_type: 1,
            buff_uid: 1236,
            buff_id: 31423004,
            amount: 1,
            act_type: "AddTempEnchantCard".to_owned(),
            args: vec![2, 3, 1, 10_011, 1],
            effect_time: 105,
            effect_condition: 0,
            raw: "1106#2#3#1#10011#1".to_owned(),
        };

        // Plan rule ops before another RoundStartCard buff act adds a card in the same batch.
        let ops = rule_ops(
            &pool,
            &subscriber,
            &BattleEvent::Kind(EventKind::RoundStartCard),
        )
        .unwrap();
        assert_eq!(ops.len(), 1);
        let RuleOp::Command(BattleCommand::Card(command)) = ops[0].op.clone() else {
            panic!("expected CardCommand");
        };

        // Simulate an earlier RoundStartCard buff act appending a card to hand first.
        managers
            .execute_card(CardCommand::AddTemporary(CardAddTemporary {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(739, "CreateHeroTempCards"),
                },
                target_uid: 10,
                skill_id: 31423111,
                hero_id: Some(3142),
                source_skill_id: None,
                reserve_id: 3142,
                team_type: 1,
                kind: TemporaryCardKind::HeroSkill,
            }))
            .unwrap();

        let changes = managers.execute_card(command).unwrap();
        assert_eq!(managers.card.hand().len(), 3);
        let appended = &managers.card.hand()[2];
        assert_eq!(appended.uid, Some(10));
        assert_eq!(appended.hero_id, Some(3142));
        assert_eq!(appended.skill_id, Some(31424123));
        assert_eq!(appended.temp_card, Some(true));
        assert_eq!(appended.enchants.len(), 1);
        assert_eq!(
            appended.enchants[0].enchant_id,
            Some(EnchantedType::Ramona.id())
        );
        assert_eq!(appended.enchants[0].duration, Some(1));

        let effects = project_change_for_test(&BattleChange::Card(Box::new(changes))).unwrap();
        assert_eq!(
            effects
                .iter()
                .map(|effect| effect.effect_type.unwrap_or_default())
                .collect::<Vec<_>>(),
            [
                EffectType::Spcardadd as i32,
                EffectType::Changetotempcard as i32,
                EffectType::Cardeffectchange as i32,
            ]
        );
        assert_eq!(effects[0].target_id, Some(10));
        assert_eq!(effects[0].effect_num, Some(31424123));
        assert_eq!(effects[0].reserve_id, Some(3142));
        assert_eq!(effects[0].team_type, Some(1));
        assert_eq!(effects[1].target_id, Some(10));
        assert_eq!(effects[1].reserve_str.as_deref(), Some("3"));
        assert_eq!(effects[1].team_type, Some(1));
        assert_eq!(effects[2].target_id, Some(0));
        assert_eq!(effects[2].reserve_str.as_deref(), Some("3"));
        assert_eq!(effects[2].team_type, Some(1));
        assert_eq!(effects[2].card_info_list.len(), 1);
        assert_eq!(effects[2].card_info_list[0].uid, Some(10));
        assert_eq!(effects[2].card_info_list[0].hero_id, Some(3142));
        assert_eq!(effects[2].card_info_list[0].skill_id, Some(31424123));
        assert_eq!(effects[2].card_info_list[0].temp_card, Some(true));
        assert_eq!(
            effects[2].card_info_list[0].enchants[0].enchant_id,
            Some(10_011)
        );
        assert_eq!(effects[2].card_info_list[0].enchants[0].duration, Some(1));
    }
}
