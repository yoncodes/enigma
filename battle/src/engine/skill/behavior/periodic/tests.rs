use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        action::SkillModifiers,
        behavior::classify::BehaviorSpec,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn scheduled_poison_settles_hags_bane_in_buff_order_and_preserves_duration_lock() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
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
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let buff_uids =
        [(31420000, None), (31040001, Some(3)), (31040005, None)].map(|(buff_id, amount)| {
            managers
                .execute_buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: 10,
                    target_uid: -1,
                    buff_id,
                    amount,
                    occurrences: 1,
                    child_uid_reservations: 0,
                }))
                .unwrap()
                .change
                .added
                .unwrap()
                .buff
                .uid
                .unwrap()
        });
    let pool = TargetPool::from_fight(&fight);
    let behavior = ParsedBehavior::from_spec(
        BehaviorSpec::new(60083, "SettleDotAndCostDotDuration"),
        vec![2, 1, 4000],
        vec!["2".into(), "1".into(), "4000".into()],
    );
    let mut determinism = RoundDeterminism::default();
    let mut modifiers = SkillModifiers::default();
    let mut target = TargetContext::default();

    let ops = Handler::emit_ops(
        BehaviorOpContext {
            source_uid: 10,
            source_team: 1,
            target_uid: -1,
            active_skill_id: 1,
            transfer_count: 1,
            event: None,
            managers: &managers,
            pool: &pool,
            determinism: &mut determinism,
            modifiers: &mut modifiers,
            target: &mut target,
        },
        &behavior,
    )
    .unwrap();

    assert_eq!(ops.len(), 4);
    assert_eq!(
        ops.iter()
            .map(|op| match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) => damage.amount,
                _ => 0,
            })
            .collect::<Vec<_>>(),
        [1_600, 800, 1_600, 800]
    );
    assert!(ops.iter().all(|op| matches!(
        op,
        RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage)))
            if damage.config_effect == 60083
                && damage.hurt.display_amount.is_none()
    )));
    for buff_uid in buff_uids {
        assert_eq!(
            managers.buff.snapshot(-1, buff_uid).unwrap().duration,
            Some(2)
        );
    }
    let cast = 30980151;
    let effect = 22100003;
    let mut scheduled = ParsedBehavior::from_spec(
        BehaviorSpec::new(60073, "SettleDotAndCostDotDuration"),
        vec![1, 0, 1000],
        vec!["1".into(), "0".into(), "1000".into()],
    );
    scheduled.effect_id = effect;
    assert!(supports_scheduled(&scheduled));
    let mut ignored_duration = scheduled.clone();
    ignored_duration.args[1] = 1;
    assert!(!supports_scheduled(&ignored_duration));

    for locked in [false, true] {
        if locked {
            managers
                .execute_buff(BuffCommand::Grant(BuffGrant {
                    origin,
                    source_uid: 10,
                    target_uid: -1,
                    buff_id: 30980131,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                }))
                .unwrap();
        }
        let ops = ScheduledHandler::emit_ops(
            BehaviorOpContext {
                source_uid: -1,
                source_team: 2,
                target_uid: -1,
                active_skill_id: cast,
                transfer_count: 1,
                event: None,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                modifiers: &mut modifiers,
                target: &mut target,
            },
            &scheduled,
        )
        .unwrap();

        assert_eq!(ops.len(), 7);
        let hits = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss))) => Some((
                    loss.amount,
                    loss.source_uid,
                    loss.config_effect,
                    loss.hurt.unwrap(),
                )),
                RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(damage))) => Some((
                    damage.amount,
                    damage.source_uid,
                    damage.config_effect,
                    damage.hurt,
                )),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(
            hits.iter().map(|(amount, ..)| *amount).collect::<Vec<_>>(),
            [400, if locked { 840 } else { 600 }, 200]
        );
        assert!(hits.iter().all(|(_, source_uid, config_effect, hurt)| {
            *source_uid == 10
                && *config_effect == 60073
                && hurt.from_uid == 10
                && hurt.skill_id == cast
                && hurt.effect_id == effect
                && hurt.buff_act_id == 0
                && hurt.buff_uid == 0
                && hurt.damage_from == crate::engine::manager::hp::HurtDamageFromType::SkillEffect
        }));
        crate::engine::runtime::drain::run(
            &mut managers,
            &pool,
            &crate::engine::skill::effect::SkillEffectCatalog::default(),
            &mut determinism,
            TargetContext::default(),
            ops,
        )
        .unwrap();
        for buff_uid in buff_uids {
            assert_eq!(
                managers.buff.snapshot(-1, buff_uid).unwrap().duration,
                Some(1)
            );
        }
    }
}
