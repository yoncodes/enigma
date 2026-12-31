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
        source_uid: 20,
        buff_uid: 30,
        buff_id: 4040,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            crate::engine::event::kind::EventKind::TargetAttacked,
            DefinitionKey::new(404, "Frozen"),
        ),
        act_type: "Frozen".into(),
        effect_time: 0,
        effect_condition: 0,
        args: Vec::new(),
        raw: "404".into(),
    }
}

fn hit(skill_id: i32, target_uid: i64) -> BattleEvent {
    BattleEvent::Hit(HitEvent {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(404, "Frozen"),
        },
        source_uid: 20,
        target_uid,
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
fn only_mental_damage_to_the_owner_removes_frozen() {
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert_effect_tag(1, SkillEffectTag::RealityDamage as i32);
    catalog.insert_effect_tag(2, SkillEffectTag::MentalDamage as i32);

    assert!(
        rule_ops(&catalog, &subscriber(), &hit(1, 10))
            .unwrap()
            .is_empty()
    );
    assert!(
        rule_ops(&catalog, &subscriber(), &hit(2, 11))
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        rule_ops(&catalog, &subscriber(), &hit(2, 10))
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
