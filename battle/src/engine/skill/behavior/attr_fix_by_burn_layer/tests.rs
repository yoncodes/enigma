use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    manager::{BattleManagers, hp::HpCommand},
    runtime::determinism::RoundDeterminism,
    skill::{
        action::{SkillActionEvent, SkillPhase},
        behavior::BehaviorOpContext,
        target::{TargetContext, TargetPool},
    },
};

fn fight() -> Fight {
    Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_644),
                    ..Default::default()
                }),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(4150001),
                        count: Some(1),
                        layer: Some(6),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(30940151),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

#[test]
fn current_attack_scales_with_burn_and_resolves_it_without_consuming_stacks() {
    crate::test_support::init_config();
    let fight = fight();
    let managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::new(
        60065,
        "AttrFixByBurnLayerAndExtraBurnHurt",
        vec![1, AttrId::Attack.id(), 5, -1],
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = crate::engine::skill::action::SkillModifiers::default();
    let mut target = TargetContext::default();

    assert!(Handler::collect_attack_modifier(
        AttackModifierContext {
            operation: BehaviorOpContext {
                source_uid: 10,
                source_team: 1,
                target_uid: 0,
                active_skill_id: 30940111,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            owner_skill_id: 0,
            targets_caster: false,
            conditions: &[],
        },
        &behavior,
    ));
    assert!(modifiers.attack_attributes.is_empty());
    assert_eq!(modifiers.caster_attack_bonus, 49);

    let event = BattleEvent::SkillAction(SkillActionEvent {
        attack_afflatus: Default::default(),
        trigger: Default::default(),
        source_uid: 10,
        card_index: 0,
        skill_id: 30940111,
        target_uid: -1,
        target_uids: vec![-1],
        attacked_target_uids: vec![-1],
        phase: SkillPhase::Immediate,
        skill_slot: 1,
        is_attack: true,
        rank: 1,
        skill_type: 1,
        effect_tag: 0,
        assassinate: false,
        ignore_riposte: false,
        damage_amount: 0,
        kill_count: 0,
        crit_count: 0,
        guard_break_count: 0,
        additional_moxie: 0,
        extra_skill_kind: 0,
        mode: crate::engine::skill::action::SkillExecutionMode::Active,
        teammate_injury_count: 0,
        teammate_injury_count_not_reset: 0,
        team_injury_count_round: 0,
        card_enchants: Vec::new(),
        buff_additions: Default::default(),
    });
    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: 10,
            active_skill_id: 30940111,
            transfer_count: 1,
            event: Some(&event),
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert!(ops.iter().any(|op| matches!(
        op,
        RuleOp::Command(crate::engine::skill::rule::output::BattleCommand::Hp(
            HpCommand::Damage(damage)
        )) if damage.target_uid == 10 && damage.amount == 197
    )));
    assert_eq!(managers.buff.buff_id_amount(10, 4150001), 6);
}
