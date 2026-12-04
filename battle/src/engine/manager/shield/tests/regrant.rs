use crate::engine::skill::{
    behavior::{BehaviorOpContext, rule_ops},
    effect::ParsedBehavior,
    rule::output::{BattleCommand, RuleOp},
    target::TargetPool,
};

use super::*;

#[test]
fn authored_grant_replaces_its_own_permanent_carrier() {
    crate::test_support::init_config();
    const SCULPTURE_SHIELD: i32 = 11710021;
    let unit = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(16_897),
        attr: Some(HeroAttribute {
            hp: Some(16_897),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![unit(-3), unit(-4)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let grant = |managers: &mut BattleManagers, source_uid| {
        let ops = rule_ops(
            BehaviorOpContext {
                source_uid,
                source_team: 2,
                target_uid: -3,
                active_skill_id: 1171002,
                transfer_count: 1,
                event: None,
                managers,
                pool: &pool,
                determinism: &mut Default::default(),
                modifiers: &mut Default::default(),
                target: &mut Default::default(),
            },
            &ParsedBehavior::new(1, "AddBuff", vec![SCULPTURE_SHIELD]),
        );
        let Some([RuleOp::Command(BattleCommand::Shield(command))]) = ops.as_deref() else {
            panic!("expected a configured shield grant");
        };
        execute(managers, *command).unwrap()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let first = grant(&mut managers, -3);
    assert_eq!(first.hp.unwrap().shield_granted.unwrap().after, 1_689);
    let first_uid = managers.buff.shield_carrier_uid(-3).unwrap();
    let other_source = grant(&mut managers, -4);
    assert!(other_source.retired.is_none());
    assert_eq!(managers.buff.shield_carrier_uid(-3), Some(first_uid));

    let renewal = grant(&mut managers, -3);
    let retired = renewal.retired.unwrap();
    assert_eq!(
        (retired.target_uid, retired.buff_uid, retired.value),
        (-3, first_uid, 1_689)
    );
    assert!(managers.buff.snapshot(-3, first_uid).is_none());
    let new_uid = managers.buff.shield_carrier_uid(-3).unwrap();
    assert_ne!(new_uid, first_uid);
    assert_eq!(managers.hp.original_shield_cap(-3, new_uid), Some(1_689));
    let replacement = renewal.buff.unwrap();
    assert_eq!(replacement.change.removed[0].buff.uid, Some(first_uid));
    assert_eq!(replacement.change.added.unwrap().buff.uid, Some(new_uid));
    assert_eq!(managers.hp.shield(-3), 1_689);
}
