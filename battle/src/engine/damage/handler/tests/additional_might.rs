use super::*;
use crate::engine::{
    fight::versions::FightVersion,
    manager::buff::{BuffAccumulateActValue, BuffCommand},
    skill::{
        buff_act::{additional_damage, feature_command_origin},
        rule::{DefinitionKey, RuleDomain},
    },
};

#[test]
fn attribute_replacement_hit_reads_credited_injury_history() {
    init_config();
    let credited_uid = 10;
    let action_owner_uid = 11;
    let target_uid = -1;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(credited_uid, 1, 1, 1000, 0),
                entity(action_owner_uid, 1, 1, 1000, 0),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(target_uid, 2, 1, 1000, 0)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    for (uid, injuries) in [(credited_uid, 12), (action_owner_uid, 2)] {
        let tracker = managers
            .buff
            .add(&managers.hp, uid, uid, 433011, 0)
            .unwrap();
        managers
            .buff
            .add(&managers.hp, uid, uid, 433031, 1)
            .unwrap();
        managers
            .buff
            .execute(
                &managers.hp,
                BuffCommand::AccumulateActValue(BuffAccumulateActValue {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key: DefinitionKey::new(800, "TeammateInjuryCount"),
                    },
                    target_uid: uid,
                    buff_uid: tracker.buff.uid.unwrap(),
                    act_id: 800,
                    delta: injuries,
                }),
            )
            .unwrap();
        managers.attribute.override_sp(
            uid,
            &HeroSpAttribute {
                normal_skill_rate: Some(180),
                ..Default::default()
            },
        );
    }
    managers
        .buff
        .add(&managers.hp, credited_uid, credited_uid, 308801711, 0)
        .unwrap();
    let (feature, spec) = additional_damage::active_features(&managers, credited_uid)
        .into_iter()
        .find(|(feature, _)| feature.buff_id == 308801711)
        .unwrap();
    let (command, records) = crate::engine::damage::export::collect(|| {
        resolve_additional_damage_command(
            DamageRequest {
                source_uid: spec.credited_source_uid,
                action_owner_uid,
                target_uid,
                skill_id: 308801711,
                rate: spec.rate,
                rate_terms: &[],
                attack_bonus: 0,
                attack_attributes: &[],
                career_ratio_bonus: 0,
                attack_career: None,
                additional_attack_career: None,
                force_career_restraint: false,
                critical_multiplier_remainder: 0,
                is_conduit: false,
                is_crit: false,
                extra_skill_kind: 0,
                performs_extra_action: false,
            },
            DamageRuntime {
                fight_version: FightVersion::V7,
                pool: &pool,
                attributes: &managers.attribute,
                buffs: &managers.buff,
                target_buffs: &managers.buff,
                hp: &managers.hp,
                fields: None,
                emitter: None,
                team_inspiration: 0,
            },
            spec.formula,
            spec.attack_replacement(&managers),
            spec.credited_source_uid,
            false,
            feature_command_origin(&feature).unwrap(),
        )
    })
    .unwrap();
    let [record] = records.as_slice() else {
        panic!("expected one linked damage calculation");
    };
    let record: serde_json::Value = serde_json::from_str(record).unwrap();
    let hit = &record["data"];
    assert_eq!(hit["formula"], "AttributeReplacementAdditional");
    assert_eq!(hit["source_uid"], credited_uid);
    assert_eq!(
        hit["trace"]["combined_multipliers"]["multipliers"]["might"],
        1270
    );
    let Some(HpCommand::Damage(linked)) = command else {
        panic!("expected linked damage");
    };
    assert_eq!(linked.amount, 381);
}
