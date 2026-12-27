use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
        hp::HpCommand,
    },
    runtime::determinism::RoundDeterminism,
    skill::{
        buff_act::{self, BuffActFrameSource},
        effect::SkillEffectCatalog,
        rule::{
            CommandOrigin, DefinitionKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
        subscriber::active_buffs_for_owners,
        target::TargetPool,
    },
};
use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

#[test]
fn repeats_each_poison_per_layer_without_spending_duration_or_changing_credit() {
    crate::test_support::init_config();
    let entity = |uid, hp, attack| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(10, 1_000, 1_000), entity(11, 1_000, 2_000)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 10_000, 1_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let mut grant = |source_uid, buff_id, occurrences| {
        managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid,
                target_uid: -1,
                buff_id,
                amount: None,
                occurrences,
                child_uid_reservations: 0,
            }))
            .unwrap()
            .change
            .added
            .unwrap()
            .buff
            .uid
            .unwrap()
    };
    let poison_uids = [grant(10, 31420000, 1), grant(11, 31420000, 1)];
    let repeat_uid = grant(11, 31420002, 2);
    let subscribers = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-1]);
    let carrier = subscribers
        .iter()
        .find(|entry| entry.buff_uid == repeat_uid)
        .expect("Spirit Repellent should subscribe at round end");
    let ops = buff_act::rule_ops(
        &managers,
        &TargetPool::from_fight(&fight),
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        carrier,
        Some(&BattleEvent::Kind(EventKind::RoundEnd)),
    )
    .unwrap();
    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].source, BuffActFrameSource::Applier);
    let RuleOp::RepeatPoison(scheduled) = &ops[0].op else {
        panic!("expected RuleOp::RepeatPoison");
    };
    let expanded = super::expand_ops(
        &managers,
        &TargetPool::from_fight(&fight),
        &SkillEffectCatalog::default(),
        &mut RoundDeterminism::default(),
        scheduled,
    );

    let mut hits = Vec::new();
    let mut merge_flags = Vec::new();
    for op in expanded {
        let RuleOp::Command(BattleCommand::Hp(HpCommand::MergedDotDamage {
            damage,
            merge_group,
        })) = op
        else {
            panic!("expected merged Poison HP settlement");
        };
        assert_eq!(damage.hurt.from_uid, damage.source_uid);
        assert_eq!(
            (damage.hurt.buff_act_id, damage.hurt.buff_uid),
            (1110, repeat_uid)
        );
        hits.push((damage.source_uid, damage.amount));
        let changes = managers
            .hp
            .execute_command(HpCommand::MergedDotDamage {
                damage,
                merge_group,
            })
            .unwrap();
        merge_flags.push(changes.hp.unwrap().hurt_merge_flag);
    }

    assert_eq!(merge_flags, [1, 1, 2, 2]);
    hits.sort_unstable();
    assert_eq!(hits, [(10, 400), (10, 400), (11, 800), (11, 800)]);
    assert_eq!(managers.hp.current(-1), 7_600);
    for uid in poison_uids {
        assert_eq!(managers.buff.snapshot(-1, uid).unwrap().duration, Some(2));
    }
}

#[test]
fn repeat_poison_1110_emits_untagged_none_marker_on_grant_and_refresh() {
    use crate::engine::skill::buff_act::wire::{WirePhase, find};
    use sonettobuf::effect_type_enum::EffectType;

    let wire = find(1110, "SettleDotAndCostDotDuration").unwrap();
    assert_eq!(wire.markers(WirePhase::Add), &[EffectType::None as i32]);
    assert_eq!(wire.markers(WirePhase::Refresh), &[EffectType::None as i32]);
    assert!(wire.markers(WirePhase::Static).is_empty());
}
