use super::*;
use crate::engine::skill::condition::extra::ExtraSkillKind;

#[test]
fn follow_up_uses_the_first_targets_shell_critical_damage_for_an_unmarked_hit() {
    crate::test_support::init_config();
    let entity = |uid, buffs| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(10, vec![])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![
                entity(
                    -1,
                    vec![BuffInfo {
                        uid: Some(1),
                        from_uid: Some(10),
                        buff_id: Some(31090112),
                        layer: Some(3),
                        ..Default::default()
                    }],
                ),
                entity(-2, vec![]),
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    let pool = TargetPool::from_fight(&fight);
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_damage_rate(100, 1_000);
    catalog.insert_logic_target(100, 202);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 100,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);

    for (kind, expected) in [
        (ExtraSkillKind::FollowUp, 1_650),
        (ExtraSkillKind::ExtraAction, 1_500),
    ] {
        let mut execution = SkillExecution::new(TargetContext {
            extra_skill_kind: kind.id(),
            ..Default::default()
        });
        execution.configured_targets = Some(vec![-1, -2]);
        let mut determinism = RoundDeterminism::default();
        determinism.enqueue_hidden_crits(100, 10, [false, true]);
        let damage = plan::damage_ops(
            &invocation,
            &managers,
            &pool,
            &catalog,
            100,
            &mut determinism,
            &mut execution,
        )
        .unwrap();
        let [HpCommand::Damage(first), HpCommand::Damage(second)] = damage.damage.as_slice() else {
            panic!("expected two direct hits");
        };
        assert_eq!((first.amount, second.amount), (1_150, expected));
    }
}
