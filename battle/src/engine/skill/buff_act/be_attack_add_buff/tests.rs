use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    runtime::{determinism::RoundDeterminism, drain::run_command_group, executor::RuleOutcome},
    skill::{
        effect::catalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn welding_grants_configured_arc_to_its_applier_on_settled_typed_hits() {
    crate::test_support::init_config();
    assert_welding_grant(31320129, 31320111);
    assert_welding_grant(31320123, 31320120);
}

fn assert_welding_grant(welding_id: i32, arc_id: i32) {
    let entity = |uid| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(1000),
        ..Default::default()
    };
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![entity(1), entity(2)],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 1,
            target_uid: -1,
            buff_id: welding_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();

    let mut determinism = RoundDeterminism::default();
    let mut hit = |managers: &mut BattleManagers, typed_attack| {
        run_command_group(
            managers,
            &pool,
            catalog::global(),
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                HpDamage {
                    origin,
                    source_uid: 2,
                    target_uid: -1,
                    amount: 1,
                    config_effect: -1,
                    effect_kind: DamageEffectKind::Normal,
                    typed_attack,
                    assassinate: false,
                    ignore_riposte: false,
                    hurt: HurtInfoData {
                        from_uid: 2,
                        is_crit: false,
                        career_restraint: false,
                        reduce_hp: 0,
                        effect_id: 0,
                        skill_id: 0,
                        damage_from: HurtDamageFromType::Skill,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type: 0,
                        display_amount: None,
                    },
                    leech: None,
                },
            )))],
        )
        .unwrap()
    };
    let mental = hit(&mut managers, Some(DamageKind::Mental));
    assert_eq!(managers.buff.buff_id_amount(1, arc_id), 2);
    let acts = mental
        .outcomes
        .iter()
        .filter_map(|outcome| match outcome {
            RuleOutcome::Buff(changes) => Some(changes.origin.key.opcode),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(acts, [1037, 1038]);

    hit(&mut managers, Some(DamageKind::Reality));
    assert_eq!(managers.buff.buff_id_amount(1, arc_id), 3);
    hit(&mut managers, None);
    assert_eq!(managers.buff.buff_id_amount(1, arc_id), 3);
    assert_eq!(managers.buff.buff_id_amount(2, arc_id), 0);
}

#[test]
fn welding_grant_projects_both_untagged_none_markers_before_monster_label() {
    use crate::engine::{
        manager::{
            BattleManagers,
            buff::{BuffCommand, BuffGrant},
        },
        packet::timeline::project_test,
        runtime::{determinism::RoundDeterminism, drain::run_command_group},
        skill::{
            effect::catalog,
            rule::{
                CommandOrigin, DefinitionKey, RuleDomain,
                output::{BattleCommand, RuleOp},
            },
            target::{TargetContext, TargetPool},
        },
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                model_id: Some(3132),
                entity_type: Some(1),
                current_hp: Some(5000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(5000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let mut determinism = RoundDeterminism::default();
    let grant = BuffGrant {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "AddBuff"),
        },
        source_uid: 1,
        target_uid: -1,
        buff_id: 31320129,
        amount: None,
        occurrences: 1,
        child_uid_reservations: 0,
    };
    let result = run_command_group(
        &mut managers,
        &pool,
        catalog::global(),
        &mut determinism,
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
            grant,
        )))],
    )
    .unwrap();
    let steps = project_test(&result.frames).unwrap();
    let effects: Vec<_> = steps
        .iter()
        .flat_map(|step| step.act_effect.iter())
        .collect();
    let effect_types: Vec<_> = effects.iter().map(|effect| effect.effect_type).collect();
    assert_eq!(
        effect_types,
        vec![
            Some(EffectType::Buffadd as i32),
            Some(EffectType::None as i32),
            Some(EffectType::None as i32),
            Some(EffectType::Monsterlabelbuff as i32),
        ]
    );
    assert!(matches!(effects[1].buff_act_id, None | Some(0)));
    assert!(matches!(effects[2].buff_act_id, None | Some(0)));
}
