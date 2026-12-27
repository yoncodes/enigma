use sonettobuf::{AssistBossInfo, BuffInfo, CardInfo, Fight, FightEntityInfo, FightTeam};

use crate::engine::{
    event::kind::EventKind,
    fight::versions::FightVersion,
    manager::BattleManagers,
    runtime::determinism::RoundDeterminism,
    skill::{
        action::{SkillActionEvent, SkillExecutionMode, SkillPhase},
        effect::SkillEffectCatalog,
        subscriber::for_active_buffs,
        target::TargetPool,
    },
};

use super::*;

#[test]
fn reduces_cooldown_after_the_assist_and_its_chain_admits_extra_actions() {
    crate::test_support::init_config();
    let assist = -2;
    let ally = 10;
    for buff_id in [4_700_209, 127_200_321] {
        let fight = Fight {
            version: Some(FightVersion::V7.as_i32()),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(ally),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    ..Default::default()
                }],
                assist_boss: Some(FightEntityInfo {
                    uid: Some(assist),
                    team_type: Some(1),
                    current_hp: Some(1000),
                    buffs: vec![BuffInfo {
                        uid: Some(1),
                        buff_id: Some(buff_id),
                        from_uid: Some(assist),
                        duration: Some(1),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                assist_boss_info: Some(AssistBossInfo {
                    cd_cfg: Some(3),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let pool = TargetPool::from_fight(&fight);
        let mut managers = BattleManagers::seeded(&fight);
        let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
        let subscribers = for_active_buffs(&managers, EventKind::SkillAction);
        let subscriber = subscribers
            .iter()
            .find(|subscriber| subscriber.key.definition.opcode == 867)
            .expect("registered cooldown subscriber");
        assert_eq!(subscriber.key.phase, Some(SkillPhase::AfterHit));
        let event = phase(ally, 0);
        assert_eq!(
            rule_ops(&mut RuntimeContext {
                managers: &BattleManagers::default(),
                pool: &pool,
                catalog: &catalog,
                determinism: &mut RoundDeterminism::default(),
                subscriber,
                event: Some(&event),
                paid_assist_grants: &[],
            }),
            Err(BuffActRuleError::MissingAssistCooldown(assist))
        );
        let paid = managers.card.queue_assist_action(CardInfo {
            uid: Some(assist),
            skill_id: Some(12_310_012),
            ..Default::default()
        });
        assert_eq!(
            managers
                .assist_cooldown
                .execute(AssistCooldownCommand::Start { source_uid: assist }),
            Some(crate::engine::manager::assist_cooldown::AssistCooldownOutcome::Cooldown(3))
        );

        let grants = [subscriber.buff_uid];
        let causal_grants: &[i64] = if buff_id == 127_200_321 { &grants } else { &[] };
        for (actor, index, paid_assist_grants, reduction) in [
            (
                assist,
                paid.card_index,
                causal_grants,
                Some(crate::engine::manager::assist_cooldown::AssistCooldownOutcome::Cooldown(2)),
            ),
            (ally, paid.card_index + 1, causal_grants, None),
            (ally, 0, &[] as &[i64], None),
            (
                ally,
                0,
                causal_grants,
                (buff_id == 127_200_321).then_some(
                    crate::engine::manager::assist_cooldown::AssistCooldownOutcome::Cooldown(1),
                ),
            ),
        ] {
            let event = phase(actor, index);
            let output = rule_ops(&mut RuntimeContext {
                managers: &managers,
                pool: &pool,
                catalog: &catalog,
                determinism: &mut RoundDeterminism::default(),
                subscriber,
                event: Some(&event),
                paid_assist_grants,
            })
            .unwrap();
            let change = match output.as_slice() {
                [
                    BuffActRuleOp {
                        op: RuleOp::Command(BattleCommand::AssistCooldown(command)),
                        ..
                    },
                ] => managers.assist_cooldown.execute(command.clone()),
                [] => None,
                _ => panic!("unexpected cooldown output"),
            };
            assert_eq!(change, reduction);
        }

        assert_eq!(
            managers
                .assist_cooldown
                .execute(AssistCooldownCommand::Tick),
            Some(
                crate::engine::manager::assist_cooldown::AssistCooldownOutcome::Cooldown(
                    if buff_id == 127_200_321 { 0 } else { 1 }
                )
            )
        );
    }
}

fn phase(source_uid: i64, card_index: i32) -> BattleEvent {
    BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid,
        card_index,
        skill_id: 12_310_012,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::AfterHit,
        skill_slot: 0,
        is_attack: true,
        rank: 1,
        skill_type: 0,
        effect_tag: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 100,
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
fn change_assist_boss_skill_cd_emits_none_marker_only_on_add() {
    use crate::engine::skill::buff_act::wire::{WirePhase, find as find_wire};

    let wire = find_wire(867, "ChangeAssistBossSkillCd")
        .expect("registered wire definition for ChangeAssistBossSkillCd");
    assert_eq!(
        wire.markers(WirePhase::Add),
        &[sonettobuf::effect_type_enum::EffectType::None as i32]
    );
    assert!(wire.markers(WirePhase::Static).is_empty());
    assert!(wire.markers(WirePhase::Refresh).is_empty());
}
