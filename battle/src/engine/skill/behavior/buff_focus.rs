use crate::engine::{
    manager::buff::{
        BuffCommand, BuffCopyGrant, BuffGrant, BuffRemove, BuffRemoveSelector, BuffStatus,
    },
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(crate) struct Handler;

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [status_id] if BuffStatus::from_id(*status_id) != BuffStatus::Unknown
    )
}

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        supports(behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let [status_id] = behavior.args.as_slice() else {
            return None;
        };
        let status = BuffStatus::from_id(*status_id);
        if status == BuffStatus::Unknown {
            return None;
        }
        if context.target_uid == 0 || context.managers.hp.current(context.target_uid) <= 0 {
            return Some(Vec::new());
        }
        let origin = super::command_origin(behavior)?;
        let mut ops = Vec::new();
        for donor in context.pool.enemies(context.source_uid, true) {
            if donor.uid == context.target_uid || context.managers.hp.current(donor.uid) <= 0 {
                continue;
            }
            for instance in context
                .managers
                .buff
                .status_category_instances(donor.uid, status)
            {
                ops.push(RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(
                    BuffRemove {
                        origin,
                        target_uid: donor.uid,
                        selector: BuffRemoveSelector::Uid(instance.buff_uid),
                    },
                ))));
                ops.push(RuleOp::Command(BattleCommand::Buff(
                    BuffCommand::CopyUsingChildUid(BuffCopyGrant {
                        grant: BuffGrant {
                            origin,
                            source_uid: instance.source_uid.unwrap_or(context.source_uid),
                            target_uid: context.target_uid,
                            buff_id: instance.buff_id,
                            amount: instance.amount,
                            occurrences: 1,
                            child_uid_reservations: 0,
                        },
                        duration: instance.duration,
                    }),
                )));
            }
        }
        Some(ops)
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::{
        manager::BattleManagers,
        runtime::determinism::RoundDeterminism,
        skill::{
            action::{SkillModifiers, SkillPhase},
            behavior::{classify::BehaviorKind, registry},
            target::{TargetContext, TargetPool},
        },
    };

    #[test]
    fn buff_focus_validates_exact_key_and_arguments() {
        crate::test_support::init_config();
        let def = registry::find_key(60157, "BuffFocus").unwrap();
        assert_eq!(def.kind, BehaviorKind::BuffFocus);
        assert_eq!(def.phase, SkillPhase::Immediate);

        assert!(Handler::supports(&ParsedBehavior::new(
            60157,
            "BuffFocus",
            vec![6],
        )));
        assert!(!Handler::supports(&ParsedBehavior::new(
            60157,
            "BuffFocus",
            vec![0],
        )));
        assert!(!Handler::supports(&ParsedBehavior::new(
            60157,
            "BuffFocus",
            vec![999_999],
        )));
        assert!(!Handler::supports(&ParsedBehavior::new(
            60157,
            "BuffFocus",
            vec![6, 1],
        )));
    }

    #[test]
    fn buff_focus_transfers_neg_status_from_other_alive_enemies_to_attack_target() {
        crate::test_support::init_config();
        let game = crate::catalog::BattleCatalog::global().game_data();
        let unremovable_neg_status_id = game
            .skill_buff
            .iter()
            .find_map(|buff| {
                let buff_type = game.skill_bufftype.get(buff.type_id)?;
                (buff_type.r#type == 6 && buff_type.cannot_remove).then_some(buff.id)
            })
            .expect("expected a cannotRemove Neg Status buff in config");

        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3111),
                    current_hp: Some(1000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(-1),
                        current_hp: Some(1000),
                        buffs: vec![BuffInfo {
                            buff_id: Some(4081),
                            uid: Some(101),
                            from_uid: Some(10),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-2),
                        current_hp: Some(1000),
                        buffs: vec![
                            BuffInfo {
                                buff_id: Some(31110141),
                                uid: Some(201),
                                from_uid: Some(10),
                                duration: Some(1),
                                ..Default::default()
                            },
                            BuffInfo {
                                buff_id: Some(4150001),
                                uid: Some(202),
                                from_uid: Some(10),
                                layer: Some(5),
                                ..Default::default()
                            },
                            BuffInfo {
                                buff_id: Some(31110143),
                                uid: Some(203),
                                from_uid: Some(10),
                                duration: Some(2),
                                ..Default::default()
                            },
                            // Control (type=4), not Neg Status: must not transfer.
                            BuffInfo {
                                buff_id: Some(4021),
                                uid: Some(204),
                                from_uid: Some(10),
                                duration: Some(1),
                                ..Default::default()
                            },
                            // Shield (type=7, includeTypes="6"): must not transfer despite includeTypes 6.
                            BuffInfo {
                                buff_id: Some(400931),
                                uid: Some(205),
                                from_uid: Some(-2),
                                duration: Some(2),
                                ..Default::default()
                            },
                            // Neg Status with cannotRemove=true: must not transfer.
                            BuffInfo {
                                buff_id: Some(unremovable_neg_status_id),
                                uid: Some(206),
                                from_uid: Some(10),
                                duration: Some(2),
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(-3),
                        current_hp: Some(0),
                        buffs: vec![BuffInfo {
                            buff_id: Some(31110143),
                            uid: Some(301),
                            from_uid: Some(10),
                            duration: Some(2),
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let behavior = ParsedBehavior::new(60157, "BuffFocus", vec![6]);
        let mut modifiers = SkillModifiers::default();
        let mut determinism = RoundDeterminism::default();
        let mut target_context = TargetContext::default();

        let ops = Handler::emit_ops(
            BehaviorOpContext {
                modifiers: &mut modifiers,
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31110111,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                target: &mut target_context,
                event: None,
                transfer_count: 0,
            },
            &behavior,
        )
        .unwrap();

        let removes: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(remove))) => Some(remove),
                _ => None,
            })
            .collect();
        let copies: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::CopyUsingChildUid(copy))) => {
                    Some(copy)
                }
                _ => None,
            })
            .collect();

        assert_eq!(removes.len(), 3);
        assert_eq!(copies.len(), 3);
        assert!(removes.iter().all(|r| r.target_uid == -2));
        assert_eq!(
            removes.iter().map(|r| r.selector).collect::<Vec<_>>(),
            vec![
                BuffRemoveSelector::Uid(201),
                BuffRemoveSelector::Uid(202),
                BuffRemoveSelector::Uid(203),
            ]
        );
        assert!(copies.iter().all(|c| c.grant.target_uid == -1));
        assert_eq!(copies[0].grant.buff_id, 31110141);
        assert_eq!(copies[0].duration, Some(1));
        assert_eq!(copies[1].grant.buff_id, 4150001);
        assert_eq!(copies[1].grant.amount, Some(5));
        assert_eq!(copies[2].grant.buff_id, 31110143);
        assert_eq!(copies[2].duration, Some(2));
    }
}
