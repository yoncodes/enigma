use sonettobuf::effect_type_enum::EffectType;

use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::BuffMarkerResult,
        hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
    },
    skill::{
        buff_act::{self, BuffActRuleOp, registry::BuffActKind},
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
    },
};

pub fn supports(args: &[i32]) -> bool {
    matches!(
        args,
        [1, raw_attr, rate, 0, cap_attr, cap_rate]
            if AttrId::from_raw(*raw_attr) == Some(AttrId::Hp)
                && AttrId::from_raw(*cap_attr) == Some(AttrId::Attack)
                && *rate > 0
                && *cap_rate > 0
    )
}

pub fn rule_ops(
    managers: &BattleManagers,
    subscriber: &BuffActSubscriber,
) -> Option<Vec<BuffActRuleOp>> {
    if !buff_act::subscriber_is_kind(subscriber, BuffActKind::DotStable)
        || !supports(&subscriber.args)
    {
        return None;
    }
    if !subscriber.owner_alive || managers.hp.current(subscriber.owner_uid) <= 0 {
        return Some(Vec::new());
    }
    let [1, _, rate, 0, _, cap_rate] = subscriber.args.as_slice() else {
        return None;
    };
    let max_hp = managers.hp.max(subscriber.owner_uid).max(0);
    let source_attack = managers
        .origin_attribute(subscriber.source_uid, AttrId::Attack)
        .max(0);
    let raw_amount = (i64::from(max_hp).saturating_mul(i64::from(*rate)) / 1_000)
        .clamp(0, i64::from(i32::MAX)) as i32;
    let cap_amount = (i64::from(source_attack).saturating_mul(i64::from(*cap_rate)) / 1_000)
        .clamp(0, i64::from(i32::MAX)) as i32;
    let amount = raw_amount.min(cap_amount);
    let marker =
        BuffActRuleOp::subscriber_from_applier(RuleOp::BuffFeatureMarker(BuffMarkerResult::new(
            subscriber.owner_uid,
            EffectType::Dot as i32,
            subscriber.buff_id,
            subscriber.key.definition.opcode,
        )));
    if amount <= 0 {
        return Some(vec![marker]);
    }
    let loss = BuffActRuleOp::subscriber_from_applier(RuleOp::Command(BattleCommand::Hp(
        HpCommand::Lose(HpLoss {
            origin: buff_act::command_origin(subscriber)?,
            source_uid: subscriber.source_uid,
            target_uid: subscriber.owner_uid,
            amount,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: subscriber.source_uid,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: subscriber.key.definition.opcode,
                buff_uid: subscriber.buff_uid,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: None,
            }),
        }),
    )));
    Some(vec![marker, loss])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{
        event::kind::EventKind,
        manager::buff::{BuffCommand, BuffGrant},
        skill::{
            buff_act::wire::{WirePhase, find as find_wire},
            rule::{CommandOrigin, DefinitionKey, RuleDomain},
            subscriber::active_buffs_for_owners,
        },
    };
    use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute};

    #[test]
    fn dot_stable_validates_exact_args_and_declares_dot_wire_marker() {
        assert!(supports(&[1, 101, 150, 0, 102, 70000]));
        assert!(!supports(&[0, 101, 150, 0, 102, 70000]));
        assert!(!supports(&[1, 102, 150, 0, 102, 70000]));
        assert!(!supports(&[1, 101, 0, 0, 102, 70000]));
        assert!(!supports(&[1, 101, 150]));

        let wire = find_wire(1132, "DotStable").unwrap();
        assert_eq!(wire.markers(WirePhase::Add), &[EffectType::Dot as i32]);
    }

    #[test]
    fn dot_stable_emits_dot_marker_and_capped_static_genesis_loss() {
        crate::test_support::init_config();
        let make_managers = |source_attack: i32, target_max_hp: i32| {
            let fight = Fight {
                version: Some(7),
                attacker: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(10),
                        team_type: Some(1),
                        current_hp: Some(10_000),
                        attr: Some(HeroAttribute {
                            hp: Some(10_000),
                            attack: Some(source_attack),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                defender: Some(FightTeam {
                    entitys: vec![FightEntityInfo {
                        uid: Some(-3),
                        team_type: Some(2),
                        current_hp: Some(target_max_hp),
                        attr: Some(HeroAttribute {
                            hp: Some(target_max_hp),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }),
                ..Default::default()
            };
            let mut managers = BattleManagers::seeded(&fight);
            let added = managers
                .execute_buff(BuffCommand::Grant(BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(1, "AddBuff"),
                    },
                    source_uid: 10,
                    target_uid: -3,
                    buff_id: 31540111,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                }))
                .unwrap()
                .change
                .added
                .unwrap();
            (managers, added.buff.uid.unwrap())
        };

        // Uncapped: floor(329719 * 150 / 1000) = 49457 (cap 2000 * 70 = 140000).
        let (managers, buff_uid) = make_managers(2_000, 329_719);
        let sub = active_buffs_for_owners(&managers, EventKind::RoundEnd, &[-3])
            .into_iter()
            .find(|s| s.buff_uid == buff_uid && s.key.definition.opcode == 1132)
            .expect("1132 DotStable should subscribe to RoundEnd");
        let ops = rule_ops(&managers, &sub).unwrap();
        assert_eq!(ops.len(), 2);
        assert!(matches!(
            &ops[0].op,
            RuleOp::BuffFeatureMarker(marker)
                if marker.target_uid == -3
                    && marker.effect_type == EffectType::Dot as i32
                    && marker.effect_num == 31540111
                    && marker.buff_act_id == 1132
        ));
        assert!(matches!(
            &ops[1].op,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))
                if loss.target_uid == -3 && loss.amount == 49_457
        ));

        // Capped by caster ATK * 7000%: 500 * 70 = 35000 < 49457.
        let (capped_managers, capped_uid) = make_managers(500, 329_719);
        let capped_sub = active_buffs_for_owners(&capped_managers, EventKind::RoundEnd, &[-3])
            .into_iter()
            .find(|s| s.buff_uid == capped_uid && s.key.definition.opcode == 1132)
            .unwrap();
        let capped_ops = rule_ops(&capped_managers, &capped_sub).unwrap();
        assert!(matches!(
            &capped_ops[1].op,
            RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))
                if loss.target_uid == -3 && loss.amount == 35_000
        ));
    }
}
