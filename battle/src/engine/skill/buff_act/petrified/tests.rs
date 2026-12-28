use super::*;
use crate::engine::{
    event::{payload::HitEvent, subscription::SubscriptionKey},
    manager::hp::HurtDamageFromType,
    skill::{
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        subscriber::BuffActSubscriber,
    },
};

fn subscriber() -> BuffActSubscriber {
    BuffActSubscriber {
        owner_uid: 10,
        source_uid: 40,
        buff_uid: 30,
        buff_id: 4020,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            crate::engine::event::kind::EventKind::TargetAttacked,
            DefinitionKey::new(402, "Petrified"),
        ),
        act_type: "Petrified".into(),
        effect_time: 0,
        effect_condition: 0,
        args: Vec::new(),
        raw: "402".into(),
    }
}

fn hit(skill_id: i32) -> BattleEvent {
    BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(402, "Petrified"),
        },
        source_uid: 20,
        target_uid: 10,
        skill_id,
        amount: 1,
        resolved_damage: 1,
        shield_absorbed: 0,
        is_crit: false,
        career_restraint: false,
        damage_from: HurtDamageFromType::Skill,
        typed_attack: None,
        share_count: 0,
        received_share_count: 0,
        action_receipts: Vec::new(),
        defeat: None,
        assassinate: false,
        ignore_riposte: false,
    })
}

#[test]
fn only_reality_damage_removes_petrification() {
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_effect_tag(1, SkillEffectTag::RealityDamage as i32);
    catalog.insert_effect_tag(2, SkillEffectTag::MentalDamage as i32);

    let managers = BattleManagers::default();
    assert!(
        rule_ops(&managers, &catalog, &subscriber(), &hit(2))
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        rule_ops(&managers, &catalog, &subscriber(), &hit(1))
            .unwrap()
            .as_slice(),
        [RuleOp::Command(BattleCommand::Buff(BuffCommand::Remove(
            BuffRemove {
                target_uid: 10,
                selector: BuffRemoveSelector::Uid(30),
                ..
            }
        )))]
    ));
}

#[test]
fn retention_belongs_to_the_reality_attack_source() {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_effect_tag(1, SkillEffectTag::RealityDamage as i32);

    for (holder, keeps_petrify) in [(20, true), (10, false), (40, false)] {
        let actor = |uid| FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(100),
            buffs: (holder == uid)
                .then_some(BuffInfo {
                    buff_id: Some(30560112),
                    uid: Some(31),
                    from_uid: Some(uid),
                    ..Default::default()
                })
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![actor(20), actor(40)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![actor(10)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let result = rule_ops(&managers, &catalog, &subscriber(), &hit(1)).unwrap();
        assert_eq!(result.is_empty(), keeps_petrify, "carrier holder {holder}");
    }
}

#[test]
fn retention_marker_requires_the_supported_feature_route() {
    use crate::engine::skill::buff_act::{effect_time::ROUND_START_DURATION, registry};

    crate::test_support::init_config();
    let malformed = registry::resolve_feature(None, "855#1").unwrap();
    assert!(!malformed.arguments_supported);
    assert!(registry::destination_for_feature(None, &malformed).is_none());
    assert!(malformed.wire().is_none());

    for (time, condition) in [(ROUND_START_DURATION, 0), (0, 1)] {
        let mut feature = registry::resolve_feature(None, "855").unwrap();
        feature.effect_time = time;
        feature.effect_condition = condition;
        assert!(registry::destination_for_feature(None, &feature).is_none());
        assert!(feature.wire().is_none());
    }
}
