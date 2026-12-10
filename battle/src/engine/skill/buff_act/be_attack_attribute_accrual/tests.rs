use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        buff::BuffGrant,
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
    },
    runtime::{
        determinism::RoundDeterminism,
        drain::{run_command_group, run_skill},
        executor::RuleOutcome,
    },
    skill::{
        action::{SkillInvocation, SkillRequest, SkillTarget},
        effect::catalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn welding_accrues_after_settled_mental_hits_and_stops_at_the_cap() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(1),
                model_id: Some(3132),
                entity_type: Some(1),
                current_hp: Some(5000),
                attr: Some(HeroAttribute {
                    hp: Some(5000),
                    attack: Some(100),
                    ..Default::default()
                }),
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
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    let added = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 1,
            target_uid: -1,
            buff_id: 31320129,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap()
        .change
        .added
        .unwrap();
    assert_eq!(added.buff.act_info[0].str_param.as_deref(), Some("0"));

    let mut invocation = SkillInvocation::from(SkillRequest {
        source_uid: 1,
        skill_id: 31320111,
    });
    invocation.target = SkillTarget::Explicit(-1);
    let cast = run_skill(
        &mut managers,
        &pool,
        catalog::global(),
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        invocation,
        Default::default(),
    )
    .unwrap();
    let hit = cast
        .outcomes
        .iter()
        .position(|outcome| matches!(outcome, RuleOutcome::Hp(_) | RuleOutcome::HpBatch(_)))
        .unwrap();
    let updates = cast
        .outcomes
        .iter()
        .enumerate()
        .filter_map(|(index, outcome)| match outcome {
            RuleOutcome::Buff(changes) => Some((index, changes)),
            _ => None,
        })
        .flat_map(|(index, changes)| {
            changes
                .act_info_markers
                .iter()
                .map(move |marker| (index, marker))
        })
        .filter(|(_, marker)| marker.act_id == 1037)
        .collect::<Vec<_>>();
    let [(update, marker)] = updates.as_slice() else {
        panic!("one Welding update must commit for the active hit");
    };
    assert!(hit < *update);
    assert_eq!(Some(marker.buff_uid), added.buff.uid);
    assert_eq!(marker.str_param.as_deref(), Some("-20"));

    let mut hit = HpDamage {
        origin,
        source_uid: 1,
        target_uid: -1,
        amount: 1,
        config_effect: -1,
        effect_kind: DamageEffectKind::Normal,
        typed_attack: Some(DamageKind::Reality),
        assassinate: false,
        ignore_riposte: false,
        hurt: HurtInfoData {
            from_uid: 1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 31320111,
            skill_id: 31320111,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: 0,
            display_amount: None,
        },
        leech: None,
    };
    let mut determinism = RoundDeterminism::default();
    let mut apply_hit = |managers: &mut BattleManagers, hit: HpDamage| {
        run_command_group(
            managers,
            &pool,
            catalog::global(),
            &mut determinism,
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(hit)))],
        )
        .unwrap();
    };

    apply_hit(&mut managers, hit);
    assert_eq!(managers.buff.attribute_delta(-1, AttrId::MentalDef), -20);
    hit.effect_kind = DamageEffectKind::Genesis;
    hit.typed_attack = None;
    apply_hit(&mut managers, hit);
    assert_eq!(managers.buff.attribute_delta(-1, AttrId::MentalDef), -20);
    hit.effect_kind = DamageEffectKind::Critical;
    hit.typed_attack = Some(DamageKind::Mental);
    for count in 2..=50 {
        apply_hit(&mut managers, hit);
        assert_eq!(
            managers.buff.attribute_delta(-1, AttrId::MentalDef),
            -20 * count
        );
    }
    apply_hit(&mut managers, hit);
    assert_eq!(managers.buff.attribute_delta(-1, AttrId::MentalDef), -1000);
}
