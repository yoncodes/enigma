use sonettobuf::{CustomData, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

#[test]
fn relic_might_uses_the_careers_recommended_stats() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        custom_data: vec![CustomData {
            r#type: Some(sonettobuf::custom_data::CustomDataType::Rouge2 as i32),
            data: Some(
                r#"{"career":4,"attrFinalVal":{"101":5,"102":8,"103":3,"104":2,"105":4,"106":9}}"#
                    .to_owned(),
            ),
        }],
        ..Default::default()
    };
    for (buff_id, incantation, ultimate, effect) in [
        (103337030, 264, 0, EffectType::None),
        (103337050, 0, 264, EffectType::None),
        (103335120, -1000, 0, EffectType::Attr),
    ] {
        let mut managers = BattleManagers::seeded(&fight);
        let grant = managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap()
            .change
            .added
            .unwrap();
        let [marker] = grant.markers.as_slice() else {
            panic!("unexpected grant markers: {:?}", grant.markers);
        };
        assert_eq!(marker.effect_type, effect as i32);
        assert_eq!(marker.target_uid, 10);
        assert_eq!(
            managers.buff.attribute_delta(10, AttrId::IncantationMight),
            incantation
        );
        assert_eq!(
            managers.buff.attribute_delta(10, AttrId::UltimateMight),
            ultimate
        );
    }
}
