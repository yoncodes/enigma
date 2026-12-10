use super::*;

#[test]
fn passive_keeps_its_configured_recipient_on_the_normal_uid_lane() {
    crate::test_support::init_config();
    let entity = |uid, position| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut caster = entity(10, 2);
    caster.passive_skill = vec![30630161];
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![entity(11, 1), caster],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 1), entity(-2, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut invocation: SkillInvocation = SkillRequest {
        source_uid: 10,
        skill_id: 30630122,
    }
    .into();
    invocation.target = SkillTarget::Explicit(-1);
    let earlier_grant = crate::engine::manager::buff::BuffGrant {
        origin: crate::engine::skill::rule::CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Behavior,
            key: crate::engine::skill::behavior::registry::ADD_BUFF_KEY,
        },
        source_uid: 10,
        target_uid: -2,
        buff_id: 31090131,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    };
    run(
        &mut managers,
        &pool,
        crate::engine::skill::effect::catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [
            RuleOp::Command(BattleCommand::Buff(
                crate::engine::manager::buff::BuffCommand::Grant(earlier_grant),
            )),
            RuleOp::Skill(invocation),
        ],
    )
    .unwrap();
    assert!(managers.buff.has_buff_id(11, 301));
    let earlier = managers
        .buff
        .buff_id_uid(-2, 31090131)
        .expect("earlier grant applied");
    assert_eq!(managers.buff.buff_id_uid(11, 301), Some(earlier + 2));
    for uid in [10, -1, -2] {
        assert!(!managers.buff.has_buff_id(uid, 301));
    }
}
