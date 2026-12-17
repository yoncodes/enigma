use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffConsume, BuffGrant, BuffSelector, DepletedBuff},
    },
    skill::{
        action::SkillPhase,
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

use super::{BuffActRuleOp, registry::BuffActKind};

pub(crate) fn scoped_rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    if !super::subscriber_is_kind(subscriber, BuffActKind::AddToBuffEntity2) {
        return None;
    }
    let BattleEvent::SkillAction(action) = event else {
        return None;
    };
    if !subscriber.owner_alive
        || action.phase != SkillPhase::Immediate
        || action.source_uid != subscriber.owner_uid
        || !action.is_attack
    {
        return Some(Vec::new());
    }
    let [buff_id, layer] = subscriber.args.as_slice() else {
        return None;
    };
    if *buff_id <= 0 || *layer <= 0 {
        return None;
    }
    let origin = super::command_origin(subscriber)?;
    let source_uid = if subscriber.source_uid != 0 {
        subscriber.source_uid
    } else {
        subscriber.owner_uid
    };
    let mut ops = Vec::with_capacity(*layer as usize + 1);
    for _ in 0..*layer {
        ops.push(BuffActRuleOp::subscriber_from_owner(RuleOp::Command(
            BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid,
                target_uid: subscriber.owner_uid,
                buff_id: *buff_id,
                amount: Some(1),
                occurrences: 1,
                child_uid_reservations: 0,
            })),
        )));
    }
    if managers.catalog().buff_has_effect_count(subscriber.buff_id)
        && managers.buff.buff_has_act(
            subscriber.owner_uid,
            subscriber.buff_uid,
            BuffActKind::Bullet,
        )
    {
        let consume = RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(
            BuffConsume {
                origin,
                target_uid: subscriber.owner_uid,
                selector: BuffSelector::Uid(subscriber.buff_uid),
                amount: 1,
                depleted: DepletedBuff::Remove,
            },
        )));
        let depletes = managers
            .buff
            .snapshot(subscriber.owner_uid, subscriber.buff_uid)
            .is_some_and(|buff| buff.count.is_some_and(|count| count <= 1))
            && !super::bullet::retains_final_charge(
                &managers.buff,
                subscriber.owner_uid,
                subscriber.buff_uid,
            );
        ops.push(if depletes {
            BuffActRuleOp::separate_subscriber_from_owner(consume)
        } else {
            BuffActRuleOp::subscriber_from_owner(consume)
        });
    }
    Some(ops)
}

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [buff_id, layer] if *buff_id > 0 && *layer > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        event::kind::EventKind,
        skill::{
            action::{SkillActionEvent, SkillExecutionMode},
            buff_act::{BuffActFrameScope, BuffActFrameSource},
        },
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    fn lucy_fight(count: i32, lock_bullet_count_decr: bool) -> Fight {
        let mut buffs = vec![BuffInfo {
            uid: Some(40),
            buff_id: Some(30860122),
            from_uid: Some(10),
            count: Some(count),
            ..Default::default()
        }];
        if lock_bullet_count_decr {
            buffs.push(BuffInfo {
                uid: Some(41),
                buff_id: Some(31020117),
                from_uid: Some(10),
                duration: Some(2),
                ..Default::default()
            });
        }
        Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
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
        }
    }

    fn attack_event(is_attack: bool) -> BattleEvent {
        BattleEvent::SkillAction(SkillActionEvent {
            attack_afflatus: Default::default(),
            trigger: Default::default(),
            source_uid: 10,
            card_index: 0,
            target_uid: -1,
            skill_id: 30865127,
            is_attack,
            target_uids: vec![-1],
            attacked_target_uids: vec![-1],
            phase: SkillPhase::Immediate,
            skill_slot: 0,
            rank: 1,
            skill_type: 0,
            effect_tag: 1,
            assassinate: false,
            ignore_riposte: false,
            damage_amount: 0,
            kill_count: 0,
            crit_count: 0,
            guard_break_count: 0,
            additional_moxie: 0,
            extra_skill_kind: 0,
            mode: SkillExecutionMode::Active,
            teammate_injury_count: 0,
            teammate_injury_count_not_reset: 0,
            team_injury_count_round: 0,
            card_enchants: Vec::new(),
            buff_additions: Default::default(),
        })
    }

    #[test]
    fn charged_ammunition_shape_is_an_owned_buff_grant() {
        assert!(supports(&[90071, 5]));
        assert!(!supports(&[90071]));
    }

    #[test]
    fn add_to_buff_entity_two_skips_non_attack_actions() {
        crate::test_support::init_config();
        let managers = BattleManagers::seeded(&lucy_fight(2, false));
        let feature = managers
            .buff
            .active_features(&managers.hp)
            .into_iter()
            .find(|feature| feature.buff_id == 30860122 && feature.act_id() == Some(766))
            .unwrap();
        let subscriber =
            super::super::subscriber_from_feature(feature, EventKind::SkillAction).unwrap();
        assert_eq!(
            scoped_rule_ops(&managers, &subscriber, &attack_event(false)),
            Some(Vec::new())
        );
    }

    #[test]
    fn add_to_buff_entity_two_emits_per_stack_owner_grants_and_bullet_charge_split() {
        crate::test_support::init_config();
        for (count, locked, expect_separate_charge) in
            [(2, false, false), (1, false, true), (1, true, false)]
        {
            let managers = BattleManagers::seeded(&lucy_fight(count, locked));
            let feature = managers
                .buff
                .active_features(&managers.hp)
                .into_iter()
                .find(|feature| feature.buff_id == 30860122 && feature.act_id() == Some(766))
                .unwrap();
            let subscriber =
                super::super::subscriber_from_feature(feature, EventKind::SkillAction).unwrap();
            let ops = scoped_rule_ops(&managers, &subscriber, &attack_event(true)).unwrap();
            assert_eq!(ops.len(), 11);
            for grant in &ops[..10] {
                assert_eq!(grant.scope, BuffActFrameScope::SubscriberFrame);
                assert_eq!(grant.source, BuffActFrameSource::Owner);
                assert!(grant.group_with_siblings);
                assert!(matches!(
                    &grant.op,
                    RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(BuffGrant {
                        target_uid: 10,
                        buff_id: 90071,
                        amount: Some(1),
                        occurrences: 1,
                        ..
                    })))
                ));
            }
            let charge = &ops[10];
            assert_eq!(charge.scope, BuffActFrameScope::SubscriberFrame);
            assert_eq!(charge.source, BuffActFrameSource::Owner);
            assert_eq!(charge.group_with_siblings, !expect_separate_charge);
            assert!(matches!(
                &charge.op,
                RuleOp::Command(BattleCommand::Buff(BuffCommand::ConsumeAttackCharge(
                    BuffConsume {
                        target_uid: 10,
                        selector: BuffSelector::Uid(40),
                        amount: 1,
                        depleted: DepletedBuff::Remove,
                        ..
                    }
                )))
            ));
        }
    }
}
