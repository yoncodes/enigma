use super::*;

#[test]
fn transfer_at_max_level_rewards_only_the_allied_subscriber() {
    use crate::engine::{
        manager::{
            buff::BuffSelector,
            field::{FieldCommand, FieldOperation},
        },
        mechanic::field_transfer::FieldTransferCommand,
    };

    crate::test_support::init_config();
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60195, "ElectricTransform"),
    };
    for (team, level, expected) in [(1, 3, 20), (1, 1, 0), (2, 3, 0)] {
        let donor = if team == 1 { 11 } else { -1 };
        let donor_entity = FightEntityInfo {
            uid: Some(donor),
            team_type: Some(team),
            current_hp: Some(100),
            buffs: vec![BuffInfo {
                uid: Some(4),
                buff_id: Some(90071),
                layer: Some(20),
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(3),
                        buff_id: Some(31280118),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        if team == 1 {
            fight.attacker.as_mut().unwrap().entitys.push(donor_entity);
        } else {
            fight.defender = Some(FightTeam {
                entitys: vec![donor_entity],
                ..Default::default()
            });
        }
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let thresholds = managers.catalog().magic_circle_thresholds();
        let field = thresholds
            .iter()
            .find(|entry| entry.level == level)
            .unwrap()
            .definition;
        managers
            .execute_field(FieldCommand {
                origin,
                team,
                operation: FieldOperation::DeployIfAbsent {
                    definition: field,
                    create_uid: donor,
                    initial_level: level,
                    thresholds,
                },
            })
            .unwrap();
        run(
            &mut managers,
            &pool,
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::FieldTransfer(
                FieldTransferCommand {
                    origin,
                    target_uid: donor,
                    buff: BuffSelector::IdOrType(90071),
                    limit: 20,
                    team,
                },
            ))],
        )
        .unwrap();
        assert_eq!(managers.field.get(team).unwrap().progress, 20);
        assert_eq!(managers.buff.buff_id_or_type_amount(10, 31280113), expected);
    }
}

#[test]
fn field_transfer_reaction_uses_the_published_owner() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(110),
                    buff_id: Some(31350211),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let event = BattleEvent::FieldTransferred {
        team: 1,
        amount: 25,
        at_max_level: false,
    };
    let cast = [0, 1, 0];
    let settlement = [0, 1];
    for owner in [None, Some(settlement.as_slice())] {
        let reactions = dispatch_event_groups(
            ReactionAccess {
                pool: &pool,
                managers: &managers,
                catalog: &SkillEffectCatalog::default(),
                determinism: &mut RoundDeterminism::default(),
            },
            &mut DrainState::default(),
            &[vec![event.clone()]],
            EventFrame {
                parent_path: &cast,
                reuse_path: &cast,
                action_path: None,
                entry_halo_scope: Some(&cast),
                current_skill: None,
                ancestor_reactive_skills: &[],
            },
            ReactionSelection {
                include_attack_consumption: false,
                execute_unscoped_after_action: true,
                publication_phase:
                    crate::engine::event::subscription::PublicationPhase::AfterPublish,
                owner_uids: None,
                lane: None,
            },
            None,
            owner,
        )
        .unwrap();
        let destinations = reactions
            .into_ordered()
            .into_iter()
            .filter_map(|reaction| {
                matches!(
                    reaction.frame_owner,
                    Some(FrameOwner::BuffAct { key, .. })
                        if key == DefinitionKey::new(1076, "PerElectricAddBuff")
                )
                .then_some(reaction.frame_path)
            })
            .collect::<Vec<_>>();
        let expected = owner.unwrap_or(&cast).to_vec();
        assert_eq!(destinations, [Some(expected.clone()), Some(expected)]);
    }
}

#[test]
fn round_end_decryption_key_emits_fake_timeline_cue_in_drain() {
    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent},
        packet::timeline::project_test,
        runtime::record::RoundCue,
    };

    crate::test_support::init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31070143], []);
    for has_marker in [false, true] {
        let mut buffs = vec![BuffInfo {
            uid: Some(1),
            from_uid: Some(10),
            buff_id: Some(90071),
            layer: Some(5),
            ..Default::default()
        }];
        if has_marker {
            buffs.push(BuffInfo {
                uid: Some(2),
                from_uid: Some(10),
                buff_id: Some(31070111),
                layer: Some(1),
                act_common_params: Some("1003#1".into()),
                ..Default::default()
            });
        }
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![31070143],
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        managers.field.record_transfer(1);

        let result = run_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::Kind(EventKind::RoundEnd),
        )
        .unwrap();
        let frame = result
            .frames
            .iter()
            .find(|frame| {
                matches!(
                    frame.owner,
                    FrameOwner::Skill {
                        skill_id: 31070143,
                        ..
                    }
                )
            })
            .expect("missing 31070143 skill frame");
        assert_eq!(
            frame
                .items
                .iter()
                .any(|item| matches!(item, FrameItem::Cue(RoundCue::FakeTimeline))),
            has_marker
        );
        let projected = project_test(&result.frames).unwrap();
        let step = projected
            .iter()
            .find(|step| step.act_id == Some(31070143))
            .expect("missing projected 31070143 step");
        assert_eq!(step.fake_timeline, Some(has_marker));
    }
}
